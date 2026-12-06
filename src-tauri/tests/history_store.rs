use std::time::{SystemTime, UNIX_EPOCH};
use universal_device_dashboard::history::{
    HistoryError, HistoryStore, MetricKey, Observation, ObservationState,
};

#[test]
fn batch_round_trip_keeps_zero_missing_and_recording_gaps_distinct() {
    let mut store = HistoryStore::open(":memory:").unwrap();
    let session = store.start_session("local", 1_000).unwrap();
    let other = store.start_session("local", 1_000).unwrap();
    let observations = [
        Observation {
            timestamp_ms: 1_000,
            metric: MetricKey::CpuPercent,
            state: ObservationState::Available(0.0),
        },
        Observation {
            timestamp_ms: 2_000,
            metric: MetricKey::CpuPercent,
            state: ObservationState::PermissionDenied,
        },
        Observation {
            timestamp_ms: 3_000,
            metric: MetricKey::CpuPercent,
            state: ObservationState::Gap,
        },
    ];
    store.append_batch(session, &observations).unwrap();
    store.append_batch(other, &observations[..1]).unwrap();
    assert_eq!(
        store
            .read(session, MetricKey::CpuPercent, 1_000..4_000, 3)
            .unwrap(),
        observations
    );
    assert!(
        store
            .read(session, MetricKey::MemoryUsedBytes, 1_000..4_000, 3)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        store
            .read(other, MetricKey::CpuPercent, 1_000..2_000, 3)
            .unwrap(),
        observations[..1]
    );
    assert_eq!(store.prune_before(2_000, 1).unwrap(), 1);
    assert_eq!(store.prune_before(2_000, 10).unwrap(), 1);
    assert_eq!(
        store
            .read(session, MetricKey::CpuPercent, 1_000..4_000, 3)
            .unwrap(),
        observations[1..]
    );
}

#[test]
fn invalid_batch_does_not_commit_a_partial_write() {
    let mut store = HistoryStore::open(":memory:").unwrap();
    let session = store.start_session("local", 1_000).unwrap();
    let first = Observation {
        timestamp_ms: 1_000,
        metric: MetricKey::CpuPercent,
        state: ObservationState::Available(42.0),
    };
    let duplicate = Observation {
        state: ObservationState::Available(13.0),
        ..first
    };
    assert!(store.append_batch(session, &[first, duplicate]).is_err());
    assert!(
        store
            .read(session, MetricKey::CpuPercent, 1_000..2_000, 10)
            .unwrap()
            .is_empty()
    );
    assert!(
        store
            .append_batch(
                session,
                &[Observation {
                    state: ObservationState::Available(f64::NAN),
                    ..first
                }]
            )
            .is_err()
    );
}

#[test]
fn committed_data_survives_reopen_and_newer_schemas_are_preserved() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("udd-history-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("history.sqlite");
    let point = Observation {
        timestamp_ms: 1_001,
        metric: MetricKey::CpuPercent,
        state: ObservationState::Available(42.0),
    };

    {
        let mut store = HistoryStore::open(&path).unwrap();
        let session = store.start_session("local", 1_000).unwrap();
        store.start_session("other-device", 1_001).unwrap();
        store.append_batch(session, &[point]).unwrap();
    }
    {
        let store = HistoryStore::open(&path).unwrap();
        let sessions = store.sessions("local", 10).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].started_at_ms, 1_000);
        assert_eq!(
            store
                .read(sessions[0].id, point.metric, 1_000..2_000, 10)
                .unwrap(),
            [point]
        );
    }
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection.pragma_update(None, "user_version", 99).unwrap();
    assert!(matches!(
        HistoryStore::open(&path),
        Err(HistoryError::UnsupportedVersion(99))
    ));
    let rows: i32 = connection
        .query_row("SELECT COUNT(*) FROM metric_samples", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 1);
    drop(connection);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn migrates_v1_and_preserves_samples_and_bookmarks_after_reopen() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "udd-history-migration-{}-{nonce}.sqlite",
        std::process::id()
    ));
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch(include_str!("../migrations/001_history.sql"))
            .unwrap();
        db.execute_batch(
            "PRAGMA user_version = 1;
            INSERT INTO history_sessions VALUES (1, 'local', 1000);
            INSERT INTO metric_samples VALUES (1, 1000, 'cpu.percent', 'ok', 0);",
        )
        .unwrap();
    }
    let session = {
        let mut store = HistoryStore::open(&path).unwrap();
        let id = store.sessions("local", 1).unwrap()[0].id;
        assert!(!store.preferences().unwrap().enabled);
        assert_eq!(
            store
                .read(id, MetricKey::CpuPercent, 1000..2000, 1)
                .unwrap()[0]
                .state,
            ObservationState::Available(0.0)
        );
        store
            .configure(universal_device_dashboard::history::RecordingPreferences {
                enabled: true,
                retention_days: 3,
            })
            .unwrap();
        store.bookmark(id, 1_000, "Incident").unwrap();
        assert!(store.bookmark(id, 1_001, "Missing point").is_err());
        store
            .append_batch(
                id,
                &[Observation {
                    timestamp_ms: 1_010,
                    metric: MetricKey::GpuTemperatureCelsius,
                    state: ObservationState::Stale,
                }],
            )
            .unwrap();
        id
    };
    {
        let mut store = HistoryStore::open(&path).unwrap();
        assert_eq!(store.preferences().unwrap().retention_days, 3);
        assert_eq!(
            store.bookmarks(session, 0..2000).unwrap()[0].label,
            "Incident"
        );
        assert!(store.storage_bytes().unwrap() > 0);
        store.prune_before(2_000, 4096).unwrap();
        store.prune_metadata(2_000, None).unwrap();
        assert!(store.sessions("local", 1).unwrap().is_empty());
    }
    std::fs::remove_file(path).unwrap();
}
