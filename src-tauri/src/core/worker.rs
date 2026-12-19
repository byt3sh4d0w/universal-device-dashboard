use super::{Device, PerformanceMode, Snapshot};
use crate::platforms::{Collector, discover_local_device};
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DEFAULT_INTERVAL_SECONDS: u64 = 1;

struct WorkerState {
    device: OnceLock<Device>,
    latest: Mutex<Option<CachedSample>>,
    interval_seconds: AtomicU64,
    mode: AtomicU8,
    stopping: AtomicBool,
}

struct CachedSample {
    snapshot: Arc<Snapshot>,
    collection_duration: Duration,
}

pub struct SamplingWorker {
    state: Arc<WorkerState>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl SamplingWorker {
    pub fn start() -> io::Result<Self> {
        let state = Arc::new(WorkerState {
            device: OnceLock::new(),
            latest: Mutex::new(None),
            interval_seconds: AtomicU64::new(DEFAULT_INTERVAL_SECONDS),
            mode: AtomicU8::new(PerformanceMode::Live as u8),
            stopping: AtomicBool::new(false),
        });
        let worker_state = Arc::clone(&state);
        let thread = thread::Builder::new()
            .name("dashboard-sampling".into())
            .spawn(move || sample_until_stopped(&worker_state))?;
        Ok(Self {
            state,
            thread: Mutex::new(Some(thread)),
        })
    }

    pub fn list_devices(&self) -> Vec<Device> {
        self.state.device.get().cloned().into_iter().collect()
    }

    pub fn read_snapshot(&self) -> Option<Arc<Snapshot>> {
        let latest = self.state.latest.lock().ok()?;
        Some(Arc::clone(&latest.as_ref()?.snapshot))
    }

    /// Returns the collection duration for a snapshot still in the latest-sample cache.
    pub fn collection_duration(&self, sequence: u64) -> Option<Duration> {
        let latest = self.state.latest.lock().ok()?;
        let entry = latest.as_ref()?;
        (entry.snapshot.sequence == sequence).then_some(entry.collection_duration)
    }

    pub fn set_performance_mode(&self, mode: PerformanceMode) {
        self.state.mode.store(mode as u8, Ordering::Release);
        if let Ok(thread) = self.thread.lock()
            && let Some(thread) = thread.as_ref()
        {
            thread.thread().unpark();
        }
    }

    pub fn performance_mode(&self) -> PerformanceMode {
        decode_mode(self.state.mode.load(Ordering::Acquire))
    }

    pub fn set_refresh_interval(&self, seconds: u64) -> Result<(), &'static str> {
        if !(1..=10).contains(&seconds) {
            return Err("Refresh interval must be between 1 and 10 seconds");
        }
        let thread = self
            .thread
            .lock()
            .map_err(|_| "Sampling worker is unavailable")?;
        self.state
            .interval_seconds
            .store(seconds, Ordering::Release);
        if let Some(thread) = thread.as_ref() {
            thread.thread().unpark();
        }
        Ok(())
    }

    pub fn shutdown(&self) {
        let thread = self
            .thread
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(thread) = thread {
            self.state.stopping.store(true, Ordering::Release);
            thread.thread().unpark();
            if thread.join().is_err() {
                tracing::error!("Dashboard sampling worker exited unexpectedly");
            }
        }
    }
}

impl Drop for SamplingWorker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn sample_until_stopped(state: &WorkerState) {
    let device = state.device.get_or_init(discover_local_device);
    let mut collector = Collector::new();
    let mut sequence = 0;
    while !state.stopping.load(Ordering::Acquire) {
        let started = Instant::now();
        if collect_once(state, &mut collector, device, sequence + 1, unix_time_ms()) {
            sequence += 1;
        }
        while !state.stopping.load(Ordering::Acquire) {
            let mode = decode_mode(state.mode.load(Ordering::Acquire));
            let base = state.interval_seconds.load(Ordering::Acquire);
            let effective = match mode {
                PerformanceMode::Live => base,
                PerformanceMode::Balanced => base.max(2),
                PerformanceMode::UltraLight => base.max(3),
                PerformanceMode::Background => base.max(5),
            };
            let cadence = Duration::from_secs(effective);
            match cadence.checked_sub(started.elapsed()) {
                Some(remaining) if !remaining.is_zero() => thread::park_timeout(remaining),
                _ => break,
            }
        }
    }
}

fn collect_once(
    state: &WorkerState,
    collector: &mut Collector,
    device: &Device,
    sequence: u64,
    sampled_at_ms: Option<u64>,
) -> bool {
    // Without a timestamp, retain the last successful snapshot so consumers can detect staleness.
    let Some(sampled_at_ms) = sampled_at_ms else {
        return false;
    };
    let mode = decode_mode(state.mode.load(Ordering::Acquire));
    let started = Instant::now();
    let snapshot =
        Arc::new(collector.sample_with_mode(device.clone(), sequence, sampled_at_ms, mode));
    let collection_duration = started.elapsed();
    if state.stopping.load(Ordering::Acquire) {
        return false;
    }
    let Ok(mut latest) = state.latest.lock() else {
        return false;
    };
    let previous = latest.replace(CachedSample {
        snapshot,
        collection_duration,
    });
    // Old rows can be expensive to drop. Keep the IPC read lock short.
    drop(latest);
    drop(previous);
    tracing::debug!(
        sequence,
        elapsed_ms = collection_duration.as_millis() as u64,
        "Dashboard sample updated"
    );
    true
}

fn unix_time_ms() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis()
        .try_into()
        .ok()
}

fn decode_mode(raw: u8) -> PerformanceMode {
    match raw {
        1 => PerformanceMode::Balanced,
        2 => PerformanceMode::UltraLight,
        3 => PerformanceMode::Background,
        _ => PerformanceMode::Live,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_survives_missing_timestamp_and_worker_wakes_to_shutdown() {
        let worker = SamplingWorker::start().expect("start sampling worker");
        assert!(worker.set_refresh_interval(0).is_err());
        assert!(worker.set_refresh_interval(11).is_err());
        assert!(worker.set_refresh_interval(1).is_ok());
        assert!(worker.set_refresh_interval(10).is_ok());

        let deadline = Instant::now() + Duration::from_secs(15);
        let before = loop {
            if let Some(snapshot) = worker.read_snapshot() {
                break snapshot;
            }
            assert!(
                Instant::now() < deadline,
                "worker did not publish a snapshot"
            );
            thread::sleep(Duration::from_millis(10));
        };
        let started = Instant::now();
        worker.shutdown();
        assert!(started.elapsed() < Duration::from_secs(3));
        assert_eq!(worker.list_devices(), vec![before.device.clone()]);

        assert!(!collect_once(
            &worker.state,
            &mut Collector::new(),
            &before.device,
            before.sequence + 1,
            None
        ));
        assert!(Arc::ptr_eq(&before, &worker.read_snapshot().unwrap()));
        assert!(worker.collection_duration(before.sequence).is_some());
        assert!(worker.collection_duration(before.sequence + 1).is_none());
    }
}
