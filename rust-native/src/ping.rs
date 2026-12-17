//! ICMP latency sampler behind the PING card (current / average / min / max / loss).
//!
//! Uses `IcmpSendEcho` directly instead of spawning `ping.exe`, so sampling costs
//! no extra processes and only a few kilobytes of memory.

use std::{
    collections::VecDeque,
    net::{IpAddr, Ipv4Addr, ToSocketAddrs},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const WINDOW: usize = 60;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PingStats {
    pub host: String,
    pub current: Option<f64>,
    pub average: Option<f64>,
    pub minimum: Option<f64>,
    pub maximum: Option<f64>,
    pub loss_percent: Option<f64>,
    pub error: Option<String>,
}

impl PingStats {
    fn from_samples(host: &str, samples: &VecDeque<Option<f64>>, error: Option<String>) -> Self {
        let received = samples.iter().flatten().copied().collect::<Vec<_>>();
        let lost = samples.len() - received.len();
        Self {
            host: host.to_owned(),
            current: samples.iter().rev().flatten().next().copied(),
            average: (!received.is_empty())
                .then(|| received.iter().sum::<f64>() / received.len() as f64),
            minimum: received.iter().copied().reduce(f64::min),
            maximum: received.iter().copied().reduce(f64::max),
            loss_percent: (!samples.is_empty()).then(|| lost as f64 * 100.0 / samples.len() as f64),
            error,
        }
    }
}

struct Shared {
    host: String,
    interval: Duration,
    stats: PingStats,
}

pub struct Pinger {
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Pinger {
    pub fn start(host: &str, interval: Duration, wake: impl Fn() + Send + 'static) -> Self {
        let shared = Arc::new(Mutex::new(Shared {
            host: host.trim().to_owned(),
            interval,
            stats: PingStats {
                host: host.trim().to_owned(),
                ..PingStats::default()
            },
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let shared = Arc::clone(&shared);
            let stop = Arc::clone(&stop);
            thread::Builder::new()
                .name("sir-ping".into())
                .spawn(move || run(shared, stop, wake))
                .ok()
        };
        Self {
            shared,
            stop,
            thread,
        }
    }

    pub fn set_host(&self, host: &str) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.host = host.trim().to_owned();
        }
    }

    pub fn set_interval(&self, interval: Duration) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.interval = interval;
        }
    }

    pub fn stats(&self) -> PingStats {
        self.shared
            .lock()
            .map(|shared| shared.stats.clone())
            .unwrap_or_default()
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Pinger {
    fn drop(&mut self) {
        self.stop();
    }
}

fn run(shared: Arc<Mutex<Shared>>, stop: Arc<AtomicBool>, wake: impl Fn()) {
    let mut samples = VecDeque::<Option<f64>>::with_capacity(WINDOW);
    let mut current_host = String::new();
    let mut resolved: Option<Ipv4Addr> = None;
    let mut resolve_at = Instant::now();
    while !stop.load(Ordering::SeqCst) {
        let started = Instant::now();
        let (host, interval) = match shared.lock() {
            Ok(shared) => (
                shared.host.clone(),
                shared.interval.max(Duration::from_secs(1)),
            ),
            Err(_) => return,
        };
        if host != current_host {
            current_host = host.clone();
            samples.clear();
            resolved = None;
            resolve_at = Instant::now();
        }
        let mut error = None;
        if host.is_empty() {
            error = Some("No ping host configured.".to_owned());
        } else {
            if resolved.is_none() && Instant::now() >= resolve_at {
                resolved = resolve(&host);
                if resolved.is_none() {
                    resolve_at = Instant::now() + Duration::from_secs(15);
                }
            }
            match resolved {
                Some(address) => {
                    let result = echo(address, 1_000);
                    if let Err(message) = &result {
                        error = Some(message.clone());
                    }
                    samples.push_back(result.ok());
                    while samples.len() > WINDOW {
                        samples.pop_front();
                    }
                }
                None => error = Some(format!("Could not resolve {host}.")),
            }
        }
        if let Ok(mut shared) = shared.lock() {
            shared.stats = PingStats::from_samples(&host, &samples, error);
        }
        wake();
        let deadline = started + interval;
        while !stop.load(Ordering::SeqCst) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(100));
        }
    }
}

fn resolve(host: &str) -> Option<Ipv4Addr> {
    if let Ok(IpAddr::V4(address)) = host.parse::<IpAddr>() {
        return Some(address);
    }
    (host, 0)
        .to_socket_addrs()
        .ok()?
        .find_map(|address| match address.ip() {
            IpAddr::V4(address) => Some(address),
            IpAddr::V6(_) => None,
        })
}

#[cfg(windows)]
fn echo(address: Ipv4Addr, timeout_ms: u32) -> Result<f64, String> {
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        NetworkManagement::IpHelper::{
            ICMP_ECHO_REPLY, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho,
        },
    };
    let payload = [0x53u8; 32];
    // u64 storage keeps the reply structure (which contains a pointer) aligned.
    let mut reply =
        vec![0u64; (std::mem::size_of::<ICMP_ECHO_REPLY>() + payload.len() + 8 + 64) / 8 + 1];
    unsafe {
        let handle = IcmpCreateFile();
        if handle == INVALID_HANDLE_VALUE {
            return Err("ICMP is unavailable.".into());
        }
        let count = IcmpSendEcho(
            handle,
            u32::from_ne_bytes(address.octets()),
            payload.as_ptr().cast(),
            payload.len() as u16,
            std::ptr::null(),
            reply.as_mut_ptr().cast(),
            (reply.len() * 8) as u32,
            timeout_ms,
        );
        let result = if count > 0 {
            let first = std::ptr::read(reply.as_ptr().cast::<ICMP_ECHO_REPLY>());
            if first.Status == 0 {
                Ok(first.RoundTripTime as f64)
            } else {
                Err(format!("Echo failed (status {}).", first.Status))
            }
        } else {
            Err("Request timed out.".into())
        };
        IcmpCloseHandle(handle);
        result
    }
}

#[cfg(not(windows))]
fn echo(_address: Ipv4Addr, _timeout_ms: u32) -> Result<f64, String> {
    Err("Ping is available only on Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_track_loss_and_range() {
        let samples = VecDeque::from(vec![Some(10.0), None, Some(14.0), Some(12.0)]);
        let stats = PingStats::from_samples("8.8.8.8", &samples, None);
        assert_eq!(stats.current, Some(12.0));
        assert_eq!(stats.minimum, Some(10.0));
        assert_eq!(stats.maximum, Some(14.0));
        assert_eq!(stats.average, Some(12.0));
        assert_eq!(stats.loss_percent, Some(25.0));
    }

    #[test]
    fn literal_addresses_resolve_without_dns() {
        assert_eq!(resolve("8.8.8.8"), Some(Ipv4Addr::new(8, 8, 8, 8)));
    }
}
