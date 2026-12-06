use crate::{
    changes::{ChangeSnapshot, Comparison},
    core::SamplingWorker,
    history::{MetricKey, RecordingPreferences, Session, SessionId},
    recorder::{Assessment, Capture, HistoryPage, Recorder, RecordingStatus, RecordingWorker},
};
use std::{
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::State;

async fn run<T: Send + 'static>(
    recorder: State<'_, Arc<RecordingWorker>>,
    operation: impl FnOnce(&mut Recorder) -> Result<T, crate::history::HistoryError> + Send + 'static,
) -> Result<T, &'static str> {
    let recorder = Arc::clone(recorder.inner());
    tauri::async_runtime::spawn_blocking(move || recorder.request(operation))
        .await
        .map_err(|_| "Black Box worker unavailable")?
}

#[tauri::command]
pub async fn black_box_status(
    recorder: State<'_, Arc<RecordingWorker>>,
) -> Result<RecordingStatus, &'static str> {
    run(recorder, |state| state.status()).await
}

#[tauri::command]
pub async fn black_box_configure(
    recorder: State<'_, Arc<RecordingWorker>>,
    preferences: RecordingPreferences,
) -> Result<RecordingStatus, &'static str> {
    run(recorder, move |state| state.configure(preferences)).await
}

#[tauri::command]
pub async fn black_box_sessions(
    recorder: State<'_, Arc<RecordingWorker>>,
) -> Result<Vec<Session>, &'static str> {
    run(recorder, |state| state.sessions()).await
}

#[tauri::command]
pub async fn black_box_read(
    recorder: State<'_, Arc<RecordingWorker>>,
    session: SessionId,
    metric: MetricKey,
    start_ms: i64,
    end_ms: i64,
) -> Result<HistoryPage, &'static str> {
    run(recorder, move |state| {
        state.read(session, metric, start_ms..end_ms)
    })
    .await
}

#[tauri::command]
pub async fn black_box_bookmark(
    recorder: State<'_, Arc<RecordingWorker>>,
    session: SessionId,
    timestamp_ms: i64,
    label: String,
) -> Result<(), &'static str> {
    run(recorder, move |state| {
        state.bookmark(session, timestamp_ms, &label)
    })
    .await
}

#[tauri::command]
pub async fn black_box_diagnose(
    recorder: State<'_, Arc<RecordingWorker>>,
    session: SessionId,
    start_ms: i64,
    end_ms: i64,
) -> Result<Assessment, &'static str> {
    run(recorder, move |state| {
        state.diagnose(session, start_ms..end_ms)
    })
    .await
}

#[tauri::command]
pub async fn capture_system_change(
    recorder: State<'_, Arc<RecordingWorker>>,
    worker: State<'_, Arc<SamplingWorker>>,
) -> Result<Capture, &'static str> {
    static CAPTURE_LOCK: Mutex<()> = Mutex::new(());
    let worker = Arc::clone(worker.inner());
    let (capture, time) = tauri::async_runtime::spawn_blocking(move || {
        let _guard = CAPTURE_LOCK
            .try_lock()
            .map_err(|_| "A system capture is already running")?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|value| i64::try_from(value.as_millis()).ok())
            .ok_or("Could not timestamp system capture")?;
        let snapshot = worker.read_snapshot().filter(|snapshot| {
            u64::try_from(now)
                .ok()
                .and_then(|now| now.checked_sub(snapshot.sampled_at_ms))
                .is_some_and(|age| age <= 15_000)
        });
        Ok::<_, &'static str>((ChangeSnapshot::capture(snapshot.as_deref()), now))
    })
    .await
    .map_err(|_| "System snapshot collection failed")??;
    run(recorder, move |state| state.save_capture(capture, time)).await
}

#[tauri::command]
pub async fn list_system_changes(
    recorder: State<'_, Arc<RecordingWorker>>,
) -> Result<Vec<Capture>, &'static str> {
    run(recorder, |state| state.captures()).await
}

#[tauri::command]
pub async fn compare_system_changes(
    recorder: State<'_, Arc<RecordingWorker>>,
    previous: i64,
    latest: i64,
) -> Result<Comparison, &'static str> {
    run(recorder, move |state| {
        state.compare_captures(previous, latest)
    })
    .await
}
