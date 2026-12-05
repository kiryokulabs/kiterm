//! System counters are collected off the UI thread. Missing values are never zero-filled.
use std::{
    collections::VecDeque,
    sync::{mpsc, Arc, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[cfg(target_os = "macos")]
mod host;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos::Sampler;
#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(target_os = "linux")]
use linux::Sampler;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
struct Sampler;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
impl Sampler {
    fn new() -> Self {
        Self
    }
    fn sample(&mut self) -> SystemSample {
        SystemSample::default()
    }
}

pub const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
pub const HISTORY_LENGTH: usize = 60;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    pub used: u64,
    pub total: u64,
}
impl Usage {
    pub fn percent(self) -> Option<f32> {
        (self.total > 0)
            .then(|| (self.used.min(self.total) as f64 / self.total as f64 * 100.0) as f32)
    }
}
/// Local system configuration, not geolocation or a verified Internet egress IP.
#[derive(Debug, Clone, Default)]
pub struct HostInfo {
    pub region: Option<String>,
    pub local_ip: Option<std::net::IpAddr>,
    pub interface: Option<String>,
    pub connection: Option<Connection>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    Wifi,
    Ethernet,
    Cellular,
    Tunnel,
    Other,
}
impl Connection {
    pub fn label(self) -> &'static str {
        match self {
            Self::Wifi => "Wi-Fi",
            Self::Ethernet => "Ethernet",
            Self::Cellular => "Cellular",
            Self::Tunnel => "Tunnel",
            Self::Other => "Network",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryState {
    Charging,
    Discharging,
    Full,
    NotCharging,
    Unknown,
}
#[derive(Debug, Clone, Copy)]
pub struct Battery {
    pub percent: Option<f32>,
    pub on_ac: Option<bool>,
    pub state: BatteryState,
}
#[derive(Debug, Clone, Copy)]
pub struct NetworkRate {
    pub received: f64,
    pub sent: f64,
}
#[derive(Default)]
struct NetworkTracker {
    previous: Option<(String, (u64, u64), Instant)>,
}
impl NetworkTracker {
    fn update(
        &mut self,
        interface: Option<&str>,
        counters: Option<(u64, u64)>,
        now: Instant,
    ) -> Option<NetworkRate> {
        let next = interface
            .zip(counters)
            .map(|(name, bytes)| (name.to_owned(), bytes, now));
        let previous = std::mem::replace(&mut self.previous, next);
        let (name, (received, sent), _) = self.previous.as_ref()?;
        let (old_name, (old_received, old_sent), before) = previous?;
        let elapsed = now.checked_duration_since(before)?.as_secs_f64();
        if *name != old_name || elapsed <= 0.0 || elapsed > 5.0 {
            return None;
        }
        Some(NetworkRate {
            received: received.checked_sub(old_received)? as f64 / elapsed,
            sent: sent.checked_sub(old_sent)? as f64 / elapsed,
        })
    }
}
#[derive(Debug, Clone)]
pub struct SystemSample {
    pub host: HostInfo,
    pub battery: Option<Battery>,
    pub network: Option<NetworkRate>,
    pub cpu_percent: Option<f32>,
    pub gpu_percent: Option<f32>,
    pub memory: Option<Usage>,
    pub disk: Option<Usage>,
    pub sampled_at: Instant,
}
impl Default for SystemSample {
    fn default() -> Self {
        Self {
            host: HostInfo::default(),
            battery: None,
            network: None,
            cpu_percent: None,
            gpu_percent: None,
            memory: None,
            disk: None,
            sampled_at: Instant::now(),
        }
    }
}
impl SystemSample {
    pub fn is_fresh(&self) -> bool {
        self.sampled_at.elapsed() < SAMPLE_INTERVAL * 5
    }
}
/// Owned by the root application only. Extra windows consume the same samples.
pub struct SystemMonitor {
    samples: Arc<Mutex<Arc<Vec<SystemSample>>>>,
    stop: mpsc::Sender<()>,
    worker: Option<JoinHandle<()>>,
}
impl SystemMonitor {
    pub fn start() -> std::io::Result<Self> {
        let samples = Arc::new(Mutex::new(Arc::new(Vec::new())));
        let shared = samples.clone();
        let (stop, stopped) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("kiterm-metrics".into())
            .spawn(move || {
                let mut sampler = Sampler::new();
                let mut history = VecDeque::with_capacity(HISTORY_LENGTH);
                loop {
                    let sample = sampler.sample(); // No lock held while calling the OS.
                    push_sample(&mut history, sample);
                    let published = Arc::new(history.iter().cloned().collect());
                    if let Ok(mut samples) = shared.lock() {
                        *samples = published;
                    } else {
                        break;
                    }
                    match stopped.recv_timeout(SAMPLE_INTERVAL) {
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        _ => break,
                    }
                }
            })?;
        Ok(Self {
            samples,
            stop,
            worker: Some(worker),
        })
    }
    pub fn samples(&self) -> Arc<Vec<SystemSample>> {
        self.samples
            .lock()
            .map(|samples| samples.clone())
            .unwrap_or_default()
    }
}
impl Drop for SystemMonitor {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn push_sample(history: &mut VecDeque<SystemSample>, sample: SystemSample) {
    if history.len() == HISTORY_LENGTH {
        history.pop_front();
    }
    history.push_back(sample);
}
/// CPU states are user/system/idle/nice on macOS. Counters wrap at u32::MAX.
#[cfg(any(target_os = "macos", test))]
fn cpu_percent(previous: [u32; 4], current: [u32; 4]) -> Option<f32> {
    let delta: Vec<u64> = current
        .iter()
        .zip(previous)
        .map(|(now, old)| now.wrapping_sub(old) as u64)
        .collect();
    let total: u64 = delta.iter().sum();
    (total > 0).then(|| ((total - delta[2]) as f64 / total as f64 * 100.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn traffic_uses_elapsed_time_and_rebaselines_after_failures_or_interface_changes() {
        let mut tracker = NetworkTracker::default();
        let now = Instant::now();
        assert!(tracker.update(Some("en0"), Some((100, 200)), now).is_none());
        let rate = tracker
            .update(Some("en0"), Some((1100, 700)), now + Duration::from_secs(2))
            .unwrap();
        assert_eq!(rate.received, 500.0);
        assert_eq!(rate.sent, 250.0);
        let rate = tracker
            .update(Some("en0"), Some((1100, 700)), now + Duration::from_secs(3))
            .unwrap();
        assert_eq!(rate.received, 0.0);
        assert_eq!(rate.sent, 0.0);
        assert!(tracker
            .update(
                Some("en1"),
                Some((8000, 9000)),
                now + Duration::from_secs(4)
            )
            .is_none());
        assert!(tracker
            .update(Some("en1"), Some((1, 2)), now + Duration::from_secs(5))
            .is_none());
        assert!(tracker
            .update(None, None, now + Duration::from_secs(6))
            .is_none());
        assert!(tracker
            .update(Some("en1"), Some((100, 200)), now + Duration::from_secs(7))
            .is_none());
        assert!(tracker
            .update(Some("en1"), Some((200, 300)), now + Duration::from_secs(14))
            .is_none());
        assert!(tracker
            .update(Some("en1"), Some((200, 300)), now + Duration::from_secs(14))
            .is_none());
    }
    #[test]
    fn cpu_deltas_use_all_cores_idle_time_and_wrapping_counters() {
        assert_eq!(cpu_percent([10, 20, 30, 0], [30, 30, 100, 0]), Some(30.0));
        assert_eq!(cpu_percent([0; 4], [0; 4]), None);
        assert_eq!(cpu_percent([u32::MAX, 0, 0, 0], [0, 0, 1, 0]), Some(50.0));
    }
    #[test]
    fn history_is_bounded_and_unavailable_is_not_a_zero_reading() {
        let mut history = VecDeque::new();
        for _ in 0..120 {
            push_sample(&mut history, SystemSample::default());
        }
        assert_eq!(history.len(), HISTORY_LENGTH);
        assert!(history.back().unwrap().cpu_percent.is_none());
        assert!(SystemSample::default().is_fresh());
        let stale = SystemSample {
            sampled_at: Instant::now() - Duration::from_secs(10),
            ..Default::default()
        };
        assert!(!stale.is_fresh());
        assert_eq!(Usage { used: 5, total: 10 }.percent(), Some(50.0));
        assert_eq!(Usage { used: 5, total: 0 }.percent(), None);
    }
    #[test]
    fn worker_publishes_samples_and_shutdown_does_not_wait_for_the_interval() {
        let monitor = SystemMonitor::start().unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while monitor.samples().is_empty() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(!monitor.samples().is_empty());
        let first = monitor.samples();
        for _ in 0..1000 {
            assert!(
                Arc::ptr_eq(&first, &monitor.samples()),
                "Unchanged samples must not be deep-cloned"
            );
        }
        let start = Instant::now();
        drop(monitor);
        assert!(start.elapsed() < Duration::from_millis(500));
    }
}
