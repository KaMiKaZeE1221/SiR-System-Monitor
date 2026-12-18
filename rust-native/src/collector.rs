//! Background sensor collection. One thread owns the sensor host so snapshots,
//! fan-control leases and diagnostics never race each other.

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::{diagnostics, sensor_host::SensorHostManager};

#[derive(Clone, Debug)]
pub struct CollectorConfig {
    pub enhanced: bool,
    pub interval: Duration,
    pub fan_control: Value,
    /// Sensor ids the app is using; `None` while every sensor should stay live
    /// (for example while Settings or Fan Control is open).
    pub active_sensor_ids: Option<Arc<Vec<String>>>,
}

pub enum CollectorJob {
    RunDiagnostic(String),
    SupportBundle {
        payload: Value,
        output_directory: PathBuf,
    },
}

pub enum CollectorMessage {
    Snapshot(Value, Duration),
    Error(String),
    JobResult {
        title: String,
        result: Result<Value, String>,
    },
}

pub struct Collector {
    pub config: Arc<Mutex<CollectorConfig>>,
    jobs: Sender<CollectorJob>,
    pub receiver: Receiver<CollectorMessage>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Collector {
    pub fn start(
        sensor_host_directory: Option<PathBuf>,
        config: CollectorConfig,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let config = Arc::new(Mutex::new(config));
        let (sender, receiver) = mpsc::channel();
        let (jobs, job_receiver) = mpsc::channel::<CollectorJob>();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_config = Arc::clone(&config);
        let thread_stop = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("sir-native-sensor-collector".into())
            .spawn(move || {
                let mut host = SensorHostManager::new(sensor_host_directory.as_deref());
                while !thread_stop.load(Ordering::Acquire) {
                    let current = thread_config
                        .lock()
                        .map(|value| value.clone())
                        .unwrap_or_else(|poisoned| poisoned.into_inner().clone());
                    let started = Instant::now();
                    let message =
                        match host.snapshot_for(
                            current.enhanced,
                            Some(current.fan_control.clone()),
                            current.active_sensor_ids.as_deref().map(Vec::as_slice),
                        ) {
                            Ok(snapshot) => CollectorMessage::Snapshot(snapshot, started.elapsed()),
                            Err(error) => CollectorMessage::Error(error.to_string()),
                        };
                    if sender.send(message).is_err() {
                        break;
                    }
                    wake();

                    let deadline = started + current.interval;
                    loop {
                        if thread_stop.load(Ordering::Acquire) {
                            break;
                        }
                        while let Ok(job) = job_receiver.try_recv() {
                            let (title, result) = match job {
                                CollectorJob::RunDiagnostic(id) => (
                                    format!("Diagnostic: {id}"),
                                    diagnostics::run(&id, &mut host),
                                ),
                                CollectorJob::SupportBundle {
                                    payload,
                                    output_directory,
                                } => (
                                    "Support bundle".to_owned(),
                                    diagnostics::create_support_bundle(
                                        &mut host,
                                        &payload,
                                        &output_directory,
                                    ),
                                ),
                            };
                            if sender
                                .send(CollectorMessage::JobResult { title, result })
                                .is_err()
                            {
                                return;
                            }
                            wake();
                        }
                        let now = Instant::now();
                        if now >= deadline {
                            break;
                        }
                        thread::sleep((deadline - now).min(Duration::from_millis(50)));
                    }
                }
                // Returns every claimed fan channel to firmware control before exit.
                host.shutdown();
            })
            .expect("failed to start the sensor collector thread");

        Self {
            config,
            jobs,
            receiver,
            stop,
            thread: Some(thread),
        }
    }

    pub fn update(&self, change: impl FnOnce(&mut CollectorConfig)) {
        if let Ok(mut config) = self.config.lock() {
            change(&mut config);
        }
    }

    pub fn submit(&self, job: CollectorJob) {
        let _ = self.jobs.send(job);
    }

    /// Stops collection and waits for the sensor host to release hardware.
    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Collector {
    fn drop(&mut self) {
        self.shutdown();
    }
}
