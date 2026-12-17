use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(5);
const WATCHDOG_TIMEOUT_SECONDS: &str = "75";

pub struct CrashWatchdog {
    stop: Arc<AtomicBool>,
    shutdown_path: PathBuf,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl CrashWatchdog {
    pub fn start(
        resource_dir: Option<&Path>,
        config_dir: &Path,
        log_path: Option<&Path>,
    ) -> Result<Self, String> {
        let executable = resolve_watchdog(resource_dir)
            .ok_or_else(|| "SiR.Watchdog.exe was not found".to_string())?;
        let recovery_dir = config_dir.join("Recovery");
        fs::create_dir_all(&recovery_dir).map_err(|error| error.to_string())?;

        let pid = std::process::id();
        let heartbeat_path = recovery_dir.join(format!("heartbeat-{pid}.txt"));
        let shutdown_path = recovery_dir.join(format!("shutdown-{pid}.signal"));
        let recovery_state_path = recovery_dir.join("recovery-history.txt");
        let _ = fs::remove_file(&shutdown_path);
        write_heartbeat(&heartbeat_path)?;

        let app_executable = std::env::current_exe().map_err(|error| error.to_string())?;
        let working_directory = app_executable
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let arguments = vec![
            "--parent".to_string(),
            pid.to_string(),
            "--executable".to_string(),
            app_executable.display().to_string(),
            "--working-directory".to_string(),
            working_directory.display().to_string(),
            "--heartbeat".to_string(),
            heartbeat_path.display().to_string(),
            "--shutdown".to_string(),
            shutdown_path.display().to_string(),
            "--state".to_string(),
            recovery_state_path.display().to_string(),
            "--timeout".to_string(),
            WATCHDOG_TIMEOUT_SECONDS.to_string(),
            "--log".to_string(),
            log_path
                .map(|path| path.display().to_string())
                .unwrap_or_default(),
        ];
        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop);
        let executable_for_thread = executable.clone();
        let heartbeat_for_thread = heartbeat_path.clone();
        let thread = thread::Builder::new()
            .name("sir-rust-crash-watchdog".into())
            .spawn(move || {
                let mut child = spawn_watchdog(&executable_for_thread, &arguments).ok();
                let mut last_heartbeat = Instant::now();
                while !stop_for_thread.load(Ordering::Acquire) {
                    thread::sleep(Duration::from_millis(500));
                    if last_heartbeat.elapsed() >= HEARTBEAT_INTERVAL {
                        let _ = write_heartbeat(&heartbeat_for_thread);
                        last_heartbeat = Instant::now();
                    }
                    if child_exited(&mut child) && !stop_for_thread.load(Ordering::Acquire) {
                        thread::sleep(Duration::from_secs(5));
                        if !stop_for_thread.load(Ordering::Acquire) {
                            child = spawn_watchdog(&executable_for_thread, &arguments).ok();
                        }
                    }
                }
            })
            .map_err(|error| error.to_string())?;

        Ok(Self {
            stop,
            shutdown_path,
            thread: Mutex::new(Some(thread)),
        })
    }

    pub fn stop(&self) {
        if self.stop.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Some(parent) = self.shutdown_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&self.shutdown_path, timestamp_millis().to_string());
        if let Ok(mut thread) = self.thread.lock()
            && let Some(thread) = thread.take()
        {
            let _ = thread.join();
        }
    }
}

impl Drop for CrashWatchdog {
    fn drop(&mut self) {
        self.stop();
    }
}

fn spawn_watchdog(executable: &Path, arguments: &[String]) -> Result<Child, String> {
    let mut command = Command::new(executable);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    command.spawn().map_err(|error| error.to_string())
}

fn child_exited(child: &mut Option<Child>) -> bool {
    match child {
        Some(process) => process.try_wait().ok().flatten().is_some(),
        None => true,
    }
}

fn write_heartbeat(path: &Path) -> Result<(), String> {
    fs::write(path, format!("{}\n", timestamp_millis())).map_err(|error| error.to_string())
}

fn timestamp_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn resolve_watchdog(resource_dir: Option<&Path>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(resources) = resource_dir {
        candidates.push(resources.join("resources/sensor-host/SiR.Watchdog.exe"));
        candidates.push(resources.join("sensor-host/SiR.Watchdog.exe"));
    }
    if let Ok(current_executable) = std::env::current_exe()
        && let Some(directory) = current_executable.parent()
    {
        candidates.push(directory.join("resources/sensor-host/SiR.Watchdog.exe"));
        candidates.push(directory.join("sensor-host/SiR.Watchdog.exe"));
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sensor-host/bin/SiR.Watchdog.exe"),
    );
    candidates.into_iter().find(|candidate| candidate.is_file())
}
