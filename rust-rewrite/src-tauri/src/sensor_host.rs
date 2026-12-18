use std::{
    env,
    io::{BufRead, BufReader, BufWriter, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::Duration,
};

use serde_json::{Value, json};
use thiserror::Error;

use crate::models::HostResponse;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const START_TIMEOUT: Duration = Duration::from_secs(15);
const SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(35);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Error)]
pub enum SensorHostError {
    #[error("sensor host was not found; expected {0}")]
    MissingExecutable(String),
    #[error("unable to start the sensor host: {0}")]
    Start(#[source] std::io::Error),
    #[error("sensor host input failed: {0}")]
    Input(#[source] std::io::Error),
    #[error("sensor host output closed unexpectedly")]
    OutputClosed,
    #[error("sensor host did not respond within {0} seconds")]
    Timeout(u64),
    #[error("sensor host returned invalid JSON: {0}")]
    InvalidJson(#[source] serde_json::Error),
    #[error("sensor host rejected the request: {0}")]
    Rejected(String),
    #[error("sensor host returned no snapshot")]
    MissingSnapshot,
}

struct HostProcess {
    child: Child,
    stdin: BufWriter<ChildStdin>,
    lines: Receiver<String>,
    enhanced: bool,
}

pub struct SensorHostManager {
    executable: PathBuf,
    process: Option<HostProcess>,
    next_request_id: u64,
}

impl SensorHostManager {
    pub fn new(resource_dir: Option<&Path>) -> Self {
        Self {
            executable: resolve_executable(resource_dir),
            process: None,
            next_request_id: 1,
        }
    }

    pub fn snapshot(
        &mut self,
        enhanced: bool,
        fan_control: Option<Value>,
    ) -> Result<Value, SensorHostError> {
        self.snapshot_for(enhanced, fan_control, None)
    }

    /// Like [`Self::snapshot`], but tells the host which sensor ids are in use so it can
    /// skip refreshing hardware that has none of them (it still refreshes that hardware
    /// now and then). `None` means every sensor is in use.
    pub fn snapshot_for(
        &mut self,
        enhanced: bool,
        fan_control: Option<Value>,
        active_sensor_ids: Option<&[String]>,
    ) -> Result<Value, SensorHostError> {
        self.ensure_started(enhanced)?;
        let id = self.next_id();
        let fan_control = fan_control.filter(Value::is_object).unwrap_or_else(|| {
            json!({
                "enabled": false,
                "lowRpmSafetyEnabled": true,
                "channels": []
            })
        });
        let request = json!({
            "id": id,
            "command": "snapshot",
            "fanControl": fan_control,
            "activeSensorIds": active_sensor_ids
        });
        let response = self.request(id, request, SNAPSHOT_TIMEOUT)?;
        if response.ok != Some(true) {
            return Err(SensorHostError::Rejected(
                response
                    .error
                    .unwrap_or_else(|| "unknown collector error".into()),
            ));
        }
        response.snapshot.ok_or(SensorHostError::MissingSnapshot)
    }

    pub fn shutdown(&mut self) {
        let Some(mut process) = self.process.take() else {
            return;
        };

        let id = self.next_id();
        let line = json!({ "id": id, "command": "shutdown" }).to_string();
        let _ = writeln!(process.stdin, "{line}");
        let _ = process.stdin.flush();
        let _ = wait_for_response(&process.lines, id, SHUTDOWN_TIMEOUT);
        let _ = process.child.try_wait();
        let _ = process.child.kill();
        let _ = process.child.wait();
    }

    fn ensure_started(&mut self, enhanced: bool) -> Result<(), SensorHostError> {
        let reusable = self
            .process
            .as_mut()
            .and_then(|process| {
                process
                    .child
                    .try_wait()
                    .ok()
                    .map(|status| (process.enhanced, status))
            })
            .is_some_and(|(active_enhanced, status)| {
                active_enhanced == enhanced && status.is_none()
            });
        if reusable {
            return Ok(());
        }

        self.shutdown();
        if !self.executable.is_file() {
            return Err(SensorHostError::MissingExecutable(
                self.executable.display().to_string(),
            ));
        }

        let mut command = Command::new(&self.executable);
        if enhanced {
            command.arg("--enhanced");
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);

        let mut child = command.spawn().map_err(SensorHostError::Start)?;
        let stdin = child.stdin.take().ok_or_else(|| {
            SensorHostError::Start(std::io::Error::other("sensor host stdin was unavailable"))
        })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            SensorHostError::Start(std::io::Error::other("sensor host stdout was unavailable"))
        })?;
        let (sender, receiver) = mpsc::channel();
        if let Err(error) = thread::Builder::new()
            .name("sir-sensor-host-output".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if sender.send(line).is_err() {
                        break;
                    }
                }
            })
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(SensorHostError::Start(error));
        }

        let ready_result = receiver
            .recv_timeout(START_TIMEOUT)
            .map_err(|_| SensorHostError::Timeout(START_TIMEOUT.as_secs()))
            .and_then(|line| serde_json::from_str(&line).map_err(SensorHostError::InvalidJson));
        let ready: HostResponse = match ready_result {
            Ok(ready) => ready,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        if ready.message_type.as_deref() != Some("ready") {
            let _ = child.kill();
            let _ = child.wait();
            return Err(SensorHostError::Rejected(
                "collector did not publish its ready handshake".into(),
            ));
        }

        self.process = Some(HostProcess {
            child,
            stdin: BufWriter::new(stdin),
            lines: receiver,
            enhanced,
        });
        Ok(())
    }

    fn request(
        &mut self,
        id: u64,
        request: Value,
        timeout: Duration,
    ) -> Result<HostResponse, SensorHostError> {
        let process = self.process.as_mut().ok_or(SensorHostError::OutputClosed)?;
        writeln!(process.stdin, "{}", request).map_err(SensorHostError::Input)?;
        process.stdin.flush().map_err(SensorHostError::Input)?;
        match wait_for_response(&process.lines, id, timeout) {
            Ok(response) => Ok(response),
            Err(error) => {
                let _ = process.child.kill();
                let _ = process.child.wait();
                self.process = None;
                Err(error)
            }
        }
    }

    fn next_id(&mut self) -> u64 {
        let id = self.next_request_id;
        self.next_request_id = self.next_request_id.saturating_add(1);
        id
    }
}

impl Drop for SensorHostManager {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn wait_for_response(
    lines: &Receiver<String>,
    request_id: u64,
    timeout: Duration,
) -> Result<HostResponse, SensorHostError> {
    let deadline = std::time::Instant::now() + timeout;
    loop {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            return Err(SensorHostError::Timeout(timeout.as_secs()));
        }
        let line = lines.recv_timeout(remaining).map_err(|error| match error {
            mpsc::RecvTimeoutError::Timeout => SensorHostError::Timeout(timeout.as_secs()),
            mpsc::RecvTimeoutError::Disconnected => SensorHostError::OutputClosed,
        })?;
        let response: HostResponse =
            serde_json::from_str(&line).map_err(SensorHostError::InvalidJson)?;
        if response.id == Some(request_id) {
            return Ok(response);
        }
    }
}

fn resolve_executable(resource_dir: Option<&Path>) -> PathBuf {
    if let Some(explicit) = env::var_os("SIR_SENSOR_HOST_PATH") {
        return PathBuf::from(explicit);
    }

    if let Some(resources) = resource_dir {
        let direct = resources.join("SiR.SensorHost.exe");
        if direct.is_file() {
            return direct;
        }
        let bundled = resources.join("resources/sensor-host/SiR.SensorHost.exe");
        if bundled.is_file() {
            return bundled;
        }
        let flat_bundled = resources.join("sensor-host/SiR.SensorHost.exe");
        if flat_bundled.is_file() {
            return flat_bundled;
        }
    }

    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sensor-host/bin/SiR.SensorHost.exe")
}
