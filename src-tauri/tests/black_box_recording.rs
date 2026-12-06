use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use universal_device_dashboard::{
    core::SamplingWorker,
    history::{HistoryStore, MetricKey, RecordingPreferences},
    recorder::RecordingWorker,
};

#[test]
fn persists_native_samples_and_flushes_on_shutdown() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "udd-recording-{}-{nonce}.sqlite",
        std::process::id()
    ));
    let samples = Arc::new(SamplingWorker::start().unwrap());
    let recorder = RecordingWorker::start(&path, Arc::clone(&samples)).unwrap();
    recorder
        .request(|state| {
            state.configure(RecordingPreferences {
                enabled: true,
                retention_days: 7,
            })
        })
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        if !recorder
            .request(|state| state.sessions())
            .unwrap()
            .is_empty()
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "No native recording session was created"
        );
        thread::sleep(Duration::from_millis(250));
    }
    recorder.shutdown();
    samples.shutdown();
    let store = HistoryStore::open(&path).unwrap();
    let session = store.sessions("local", 1).unwrap()[0].id;
    for metric in MetricKey::ALL {
        assert!(
            !store
                .read(session, metric, 0..i64::MAX, 2)
                .unwrap()
                .is_empty()
        );
    }
    drop(store);
    std::fs::remove_file(path).unwrap();
}
