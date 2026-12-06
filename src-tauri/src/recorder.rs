use crate::{
    changes::{ChangeSnapshot, Comparison},
    core::{Metric, MetricStatus, SamplingWorker, Snapshot},
    doctor::{Finding, RULES, assess},
    history::{
        Bookmark, HistoryError, HistoryStore, MetricKey, Observation, ObservationState,
        RecordingPreferences, Session, SessionId,
    },
};
use serde::Serialize;
use std::{
    ops::Range,
    path::Path,
    sync::{
        Arc, Mutex,
        mpsc::{self, SyncSender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const CADENCE: Duration = Duration::from_secs(10);
const RETENTION_SWEEP: Duration = Duration::from_secs(60);
const BATCH_ROWS: usize = MetricKey::ALL.len() * 6;
const QUERY_LIMIT: usize = 3_599;

type Job = Box<dyn FnOnce(&mut Recorder) + Send>;

pub struct RecordingWorker {
    sender: Mutex<Option<SyncSender<Job>>>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStatus {
    preferences: RecordingPreferences,
    active_session: Option<SessionId>,
    storage_bytes: u64,
    write_failed: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPage {
    observations: Vec<Observation>,
    bookmarks: Vec<Bookmark>,
    truncated: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    findings: Vec<Finding>,
    truncated: bool,
    measured_metrics: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Capture {
    id: i64,
    captured_at_ms: i64,
}

impl RecordingWorker {
    pub fn start(path: &Path, samples: Arc<SamplingWorker>) -> std::io::Result<Self> {
        let path = path.to_owned();
        let (sender, receiver) = mpsc::sync_channel::<Job>(8);
        let thread = thread::Builder::new()
            .name("udd-history".into())
            .spawn(move || {
                let mut recorder = std::fs::create_dir_all(path.parent().unwrap_or(&path))
                    .map_err(|_| HistoryError::Invalid("history directory unavailable"))
                    .and_then(|()| HistoryStore::open(path))
                    .and_then(Recorder::new);
                let mut next = Instant::now();
                loop {
                    if Instant::now() >= next {
                        if let Ok(state) = &mut recorder {
                            state.tick(samples.read_snapshot().as_deref());
                        }
                        next = Instant::now() + CADENCE;
                    }
                    match receiver.recv_timeout(next.saturating_duration_since(Instant::now())) {
                        Ok(job) => {
                            if let Ok(state) = &mut recorder {
                                job(state);
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
                if let Ok(state) = &mut recorder {
                    let _ = state.flush();
                }
            })?;
        Ok(Self {
            sender: Mutex::new(Some(sender)),
            thread: Mutex::new(Some(thread)),
        })
    }

    pub fn request<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&mut Recorder) -> Result<T, HistoryError> + Send + 'static,
    ) -> Result<T, &'static str> {
        let (send, receive) = mpsc::channel();
        self.sender
            .lock()
            .map_err(|_| "Black Box is unavailable")?
            .as_ref()
            .ok_or("Black Box has stopped")?
            .try_send(Box::new(move |recorder| {
                let _ = send.send(operation(recorder));
            }))
            .map_err(|_| "Black Box is busy or unavailable")?;
        receive
            .recv()
            .map_err(|_| "Could not open the Black Box database")?
            .map_err(|error| match error {
                HistoryError::Invalid(reason) => reason,
                _ => "Black Box database operation failed",
            })
    }
    pub fn shutdown(&self) {
        self.sender
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take();
        if let Some(thread) = self
            .thread
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take()
        {
            let _ = thread.join();
        }
    }
}

impl Drop for RecordingWorker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub struct Recorder {
    store: HistoryStore,
    preferences: RecordingPreferences,
    session: Option<SessionId>,
    pending: Vec<Observation>,
    last_tick: Option<i64>,
    last_sample: Option<i64>,
    prune_at: Instant,
    write_failed: bool,
}

impl Recorder {
    fn new(store: HistoryStore) -> Result<Self, HistoryError> {
        let preferences = store.preferences()?;
        Ok(Self {
            store,
            preferences,
            session: None,
            pending: Vec::with_capacity(BATCH_ROWS),
            last_tick: None,
            last_sample: None,
            prune_at: Instant::now(),
            write_failed: false,
        })
    }

    pub fn status(&self) -> Result<RecordingStatus, HistoryError> {
        Ok(RecordingStatus {
            preferences: self.preferences,
            active_session: self.session,
            storage_bytes: self.store.storage_bytes()?,
            write_failed: self.write_failed,
        })
    }

    pub fn configure(
        &mut self,
        next: RecordingPreferences,
    ) -> Result<RecordingStatus, HistoryError> {
        if !next.enabled {
            self.flush()?;
        }
        self.store.configure(next)?;
        self.preferences = next;
        self.prune_at = Instant::now();
        if !next.enabled {
            self.session = None;
            self.last_sample = None;
            self.last_tick = None;
        }
        self.status()
    }

    pub fn sessions(&self) -> Result<Vec<Session>, HistoryError> {
        self.store.sessions("local", 100)
    }

    pub fn save_capture(
        &mut self,
        snapshot: ChangeSnapshot,
        time: i64,
    ) -> Result<Capture, HistoryError> {
        let payload = serde_json::to_string(&snapshot)
            .map_err(|_| HistoryError::Invalid("Could not encode system snapshot"))?;
        if payload.len() > 1_048_576 {
            return Err(HistoryError::Invalid(
                "System snapshot exceeds the storage limit",
            ));
        }
        let id = self.store.save_change_snapshot(time, &payload)?;
        Ok(Capture {
            id,
            captured_at_ms: time,
        })
    }

    pub fn captures(&self) -> Result<Vec<Capture>, HistoryError> {
        Ok(self
            .store
            .change_snapshots()?
            .into_iter()
            .map(|(id, captured_at_ms)| Capture { id, captured_at_ms })
            .collect())
    }

    pub fn compare_captures(&self, previous: i64, latest: i64) -> Result<Comparison, HistoryError> {
        let (previous_at, before) = self.store.change_snapshot(previous)?;
        let (latest_at, after) = self.store.change_snapshot(latest)?;
        if (latest_at, latest) <= (previous_at, previous) {
            return Err(HistoryError::Invalid(
                "Choose an earlier capture and a later capture",
            ));
        }
        let decode = |payload: &str| {
            serde_json::from_str::<ChangeSnapshot>(payload)
                .map_err(|_| HistoryError::Invalid("Invalid stored system snapshot"))
        };
        Ok(decode(&before)?.compare(decode(&after)?))
    }

    pub fn read(
        &mut self,
        session: SessionId,
        metric: MetricKey,
        range: Range<i64>,
    ) -> Result<HistoryPage, HistoryError> {
        self.flush()?;
        let mut observations = self
            .store
            .read(session, metric, range.clone(), QUERY_LIMIT + 1)?;
        let truncated = observations.len() > QUERY_LIMIT;
        observations.truncate(QUERY_LIMIT);
        let bookmarks = self.store.bookmarks(session, range)?;
        Ok(HistoryPage {
            observations,
            bookmarks,
            truncated,
        })
    }

    pub fn bookmark(
        &self,
        session: SessionId,
        timestamp: i64,
        label: &str,
    ) -> Result<(), HistoryError> {
        self.store.bookmark(session, timestamp, label)
    }

    pub fn diagnose(
        &mut self,
        session: SessionId,
        range: Range<i64>,
    ) -> Result<Assessment, HistoryError> {
        self.flush()?;
        let mut assessment = Assessment {
            findings: Vec::new(),
            truncated: false,
            measured_metrics: 0,
        };
        for rule in &RULES {
            let mut points =
                self.store
                    .read(session, rule.metric, range.clone(), QUERY_LIMIT + 1)?;
            assessment.truncated |= points.len() > QUERY_LIMIT;
            points.truncate(QUERY_LIMIT);
            assessment.measured_metrics += usize::from(
                points
                    .iter()
                    .any(|point| matches!(point.state, ObservationState::Available(_))),
            );
            assessment.findings.extend(assess(rule, &points));
        }
        assessment
            .findings
            .sort_by_key(|finding| std::cmp::Reverse(finding.confirmed_at_ms));
        assessment.truncated |= assessment.findings.len() > 30;
        assessment.findings.truncate(30);
        Ok(assessment)
    }

    fn tick(&mut self, snapshot: Option<&Snapshot>) {
        let Some(now) = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|time| i64::try_from(time.as_millis()).ok())
        else {
            return;
        };
        if self.preferences.enabled {
            self.write_failed = self.record(now, snapshot).is_err();
        }
        if Instant::now() >= self.prune_at {
            let cutoff = now
                .saturating_sub(i64::from(self.preferences.retention_days) * 86_400_000)
                .max(0);
            let result = self
                .store
                .prune_before(cutoff, 4096)
                .and_then(|_| self.store.prune_metadata(cutoff, self.session));
            self.write_failed |= result.is_err();
            self.prune_at = Instant::now() + RETENTION_SWEEP;
        }
    }

    fn record(&mut self, now: i64, snapshot: Option<&Snapshot>) -> Result<(), HistoryError> {
        if self.last_tick.is_some_and(|last| now <= last) {
            self.flush()?;
            self.session = None;
            self.last_tick = None;
            self.last_sample = None;
        }
        if self.pending.len() >= BATCH_ROWS / 2 {
            self.flush()?;
        }
        let sample = snapshot.and_then(|state| {
            i64::try_from(state.sampled_at_ms)
                .ok()
                .map(|time| (state, time))
        });
        let Some((snapshot, time)) = sample.filter(|(_, time)| {
            (now - 15_000..=now).contains(time)
                && self.last_sample.is_none_or(|last| *time > last)
                && self.last_tick.is_none_or(|last| *time > last)
        }) else {
            if self.session.is_some() {
                self.insert_missing(
                    now,
                    if sample.is_some() {
                        ObservationState::Stale
                    } else {
                        ObservationState::Gap
                    },
                );
                self.last_tick = Some(now);
            }
            return Ok(());
        };
        if self.session.is_none() {
            self.session = Some(self.store.start_session(&snapshot.device.id, time)?);
        }
        if let Some(last) = self.last_tick.filter(|last| time - last > 20_000) {
            self.insert_missing(last + 10_000, ObservationState::Gap);
        }
        self.pending.extend(project(snapshot, time));
        self.last_sample = Some(time);
        self.last_tick = Some(time);
        Ok(())
    }

    fn insert_missing(&mut self, time: i64, state: ObservationState) {
        self.pending
            .extend(MetricKey::ALL.map(|metric| Observation {
                timestamp_ms: time,
                metric,
                state,
            }));
    }

    fn flush(&mut self) -> Result<(), HistoryError> {
        if let Some(session) = self.session.filter(|_| !self.pending.is_empty()) {
            self.store.append_batch(session, &self.pending)?;
            self.pending.clear();
        }
        Ok(())
    }
}

fn project(snapshot: &Snapshot, timestamp_ms: i64) -> [Observation; MetricKey::ALL.len()] {
    use MetricKey::*;
    let point = |metric, state| Observation {
        timestamp_ms,
        metric,
        state,
    };
    let peak = |values: &[crate::core::Gpu], value: fn(&crate::core::Gpu) -> Option<f64>| {
        values
            .iter()
            .filter_map(value)
            .filter(|v| v.is_finite())
            .max_by(f64::total_cmp)
    };
    let rate = |iface: &[crate::core::Network],
                select: fn(&crate::core::Network) -> Option<f64>| {
        if iface.is_empty() {
            return None;
        }
        iface
            .iter()
            .try_fold(0.0, |sum, item| select(item).map(|value| sum + value))
    };
    [
        point(
            CpuPercent,
            status(&snapshot.cpu, |cpu| Some(cpu.usage_percent)),
        ),
        point(
            MemoryUsedBytes,
            status(&snapshot.memory, |memory| Some(memory.used_bytes as f64)),
        ),
        point(
            MemoryUsedPercent,
            status(&snapshot.memory, |memory| {
                (memory.total_bytes > 0 && memory.used_bytes <= memory.total_bytes)
                    .then(|| 100.0 * memory.used_bytes as f64 / memory.total_bytes as f64)
            }),
        ),
        point(
            GpuPercent,
            status(&snapshot.gpu, |gpu| peak(gpu, |value| value.usage_percent)),
        ),
        point(
            StorageHighestUsedPercent,
            status(&snapshot.disks, |disks| {
                disks
                    .iter()
                    .filter(|disk| disk.total_bytes > 0 && disk.available_bytes <= disk.total_bytes)
                    .map(|disk| {
                        100.0 * (disk.total_bytes - disk.available_bytes) as f64
                            / disk.total_bytes as f64
                    })
                    .max_by(f64::total_cmp)
            }),
        ),
        point(
            NetworkReceiveBytesPerSecond,
            status(&snapshot.network, |net| {
                rate(net, |item| item.receive_bytes_per_second)
            }),
        ),
        point(
            NetworkTransmitBytesPerSecond,
            status(&snapshot.network, |net| {
                rate(net, |item| item.transmit_bytes_per_second)
            }),
        ),
        point(
            GpuTemperatureCelsius,
            status(&snapshot.gpu, |gpu| {
                peak(gpu, |value| value.temperature_celsius)
            }),
        ),
    ]
}

fn status<T>(metric: &Metric<T>, project: impl FnOnce(&T) -> Option<f64>) -> ObservationState {
    match metric.status {
        MetricStatus::Ok => metric
            .value
            .as_ref()
            .and_then(project)
            .filter(|value| value.is_finite())
            .map_or(ObservationState::Unavailable, ObservationState::Available),
        MetricStatus::WarmingUp => ObservationState::WarmingUp,
        MetricStatus::Unavailable => ObservationState::Unavailable,
        MetricStatus::Unsupported => ObservationState::Unsupported,
        MetricStatus::PermissionDenied => ObservationState::PermissionDenied,
        MetricStatus::Error => ObservationState::Error,
    }
}
