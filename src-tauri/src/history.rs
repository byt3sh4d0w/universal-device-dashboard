use rusqlite::{Connection, TransactionBehavior, params};
use std::{fmt, ops::Range, path::Path, time::Duration};

const SCHEMA_VERSION: u32 = 3;
const MAX_WRITE_BATCH: usize = 512;
const MAX_READ_ROWS: usize = 3_600;
const MAX_PRUNE_ROWS: usize = 4_096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricKey {
    CpuPercent,
    MemoryUsedBytes,
    MemoryUsedPercent,
    GpuPercent,
    StorageHighestUsedPercent,
    NetworkReceiveBytesPerSecond,
    NetworkTransmitBytesPerSecond,
    GpuTemperatureCelsius,
}

impl MetricKey {
    pub const ALL: [Self; 8] = [
        Self::CpuPercent,
        Self::MemoryUsedBytes,
        Self::MemoryUsedPercent,
        Self::GpuPercent,
        Self::StorageHighestUsedPercent,
        Self::NetworkReceiveBytesPerSecond,
        Self::NetworkTransmitBytesPerSecond,
        Self::GpuTemperatureCelsius,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::CpuPercent => "cpu.percent",
            Self::MemoryUsedBytes => "memory.used_bytes",
            Self::MemoryUsedPercent => "memory.used_percent",
            Self::GpuPercent => "gpu.percent",
            Self::StorageHighestUsedPercent => "storage.highest_used_percent",
            Self::NetworkReceiveBytesPerSecond => "network.receive_bytes_per_second",
            Self::NetworkTransmitBytesPerSecond => "network.transmit_bytes_per_second",
            Self::GpuTemperatureCelsius => "gpu.temperature_celsius",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(tag = "status", content = "value", rename_all = "snake_case")]
pub enum ObservationState {
    #[serde(rename = "ok")]
    Available(f64),
    WarmingUp,
    Unavailable,
    Unsupported,
    PermissionDenied,
    Error,
    Gap,
    Stale,
}

impl ObservationState {
    fn encode(self) -> (&'static str, Option<f64>) {
        match self {
            Self::Available(value) => ("ok", Some(value)),
            Self::WarmingUp => ("warming_up", None),
            Self::Unavailable => ("unavailable", None),
            Self::Unsupported => ("unsupported", None),
            Self::PermissionDenied => ("permission_denied", None),
            Self::Error => ("error", None),
            Self::Gap => ("gap", None),
            Self::Stale => ("stale", None),
        }
    }

    fn decode(status: &str, value: Option<f64>) -> Result<Self, HistoryError> {
        match (status, value) {
            ("ok", Some(value)) if value.is_finite() => Ok(Self::Available(value)),
            ("warming_up", None) => Ok(Self::WarmingUp),
            ("unavailable", None) => Ok(Self::Unavailable),
            ("unsupported", None) => Ok(Self::Unsupported),
            ("permission_denied", None) => Ok(Self::PermissionDenied),
            ("error", None) => Ok(Self::Error),
            ("gap", None) => Ok(Self::Gap),
            ("stale", None) => Ok(Self::Stale),
            _ => Err(HistoryError::Invalid("invalid stored metric state")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Observation {
    pub timestamp_ms: i64,
    pub metric: MetricKey,
    #[serde(flatten)]
    pub state: ObservationState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SessionId(i64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: SessionId,
    pub started_at_ms: i64,
}

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingPreferences {
    pub enabled: bool,
    pub retention_days: u32,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bookmark {
    pub timestamp_ms: i64,
    pub label: String,
}

#[derive(Debug)]
pub enum HistoryError {
    Database(rusqlite::Error),
    UnsupportedVersion(u32),
    Invalid(&'static str),
}

impl fmt::Display for HistoryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(error) => write!(formatter, "history database error: {error}"),
            Self::UnsupportedVersion(version) => {
                write!(formatter, "unsupported history schema version {version}")
            }
            Self::Invalid(reason) => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for HistoryError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Database(error) => Some(error),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for HistoryError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(error)
    }
}

/// Synchronous storage API. Its caller owns the connection on a background thread.
pub struct HistoryStore {
    connection: Connection,
}

impl HistoryStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, HistoryError> {
        let mut connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(1))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        let migration = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: u32 = migration.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(HistoryError::UnsupportedVersion(version));
        }
        if version == 0 {
            migration.execute_batch(include_str!("../migrations/001_history.sql"))?;
        }
        if version < 2 {
            migration.execute_batch(include_str!("../migrations/002_black_box.sql"))?;
        }
        if version < 3 {
            migration.execute_batch(include_str!("../migrations/003_change_snapshots.sql"))?;
            migration.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        migration.commit()?;
        Ok(Self { connection })
    }

    pub fn preferences(&self) -> Result<RecordingPreferences, HistoryError> {
        Ok(self.connection.query_row(
            "SELECT enabled, retention_days FROM recording_preferences WHERE id = 1",
            [],
            |row| {
                Ok(RecordingPreferences {
                    enabled: row.get(0)?,
                    retention_days: row.get(1)?,
                })
            },
        )?)
    }

    pub(crate) fn save_change_snapshot(
        &mut self,
        captured_at_ms: i64,
        payload: &str,
    ) -> Result<i64, HistoryError> {
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO change_snapshots (captured_at_ms, payload) VALUES (?1, ?2)",
            params![captured_at_ms, payload],
        )?;
        let id = transaction.last_insert_rowid();
        transaction.execute(
            "DELETE FROM change_snapshots WHERE id IN
            (SELECT id FROM change_snapshots ORDER BY id DESC LIMIT -1 OFFSET 24)",
            [],
        )?;
        transaction.commit()?;
        Ok(id)
    }

    pub(crate) fn change_snapshots(&self) -> Result<Vec<(i64, i64)>, HistoryError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT id, captured_at_ms FROM change_snapshots ORDER BY captured_at_ms DESC, id DESC LIMIT 24")?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub(crate) fn change_snapshot(&self, id: i64) -> Result<(i64, String), HistoryError> {
        Ok(self.connection.query_row("SELECT captured_at_ms, payload FROM change_snapshots WHERE id = ?1 AND length(CAST(payload AS BLOB)) <= 1048576",
            [id], |row| Ok((row.get(0)?, row.get(1)?)))?)
    }

    pub fn configure(&self, settings: RecordingPreferences) -> Result<(), HistoryError> {
        if !(1..=30).contains(&settings.retention_days) {
            return Err(HistoryError::Invalid(
                "retention must be between 1 and 30 days",
            ));
        }
        self.connection.execute(
            "UPDATE recording_preferences SET enabled = ?1, retention_days = ?2 WHERE id = 1",
            params![settings.enabled, settings.retention_days],
        )?;
        Ok(())
    }

    pub fn storage_bytes(&self) -> Result<u64, HistoryError> {
        let pages: i64 = self
            .connection
            .pragma_query_value(None, "page_count", |row| row.get(0))?;
        let page_size: i64 = self
            .connection
            .pragma_query_value(None, "page_size", |row| row.get(0))?;
        u64::try_from(pages.saturating_mul(page_size))
            .map_err(|_| HistoryError::Invalid("invalid SQLite storage size"))
    }

    pub fn bookmark(
        &self,
        session: SessionId,
        timestamp_ms: i64,
        label: &str,
    ) -> Result<(), HistoryError> {
        let label = label.trim();
        if label.is_empty() || label.chars().count() > 120 || label.chars().any(char::is_control) {
            return Err(HistoryError::Invalid("invalid bookmark label"));
        }
        let changed = self.connection.execute(
            "INSERT INTO history_bookmarks SELECT ?1, ?2, ?3
             WHERE EXISTS (SELECT 1 FROM metric_samples WHERE session_id = ?1 AND timestamp_ms = ?2)
             ON CONFLICT DO NOTHING",
            params![session.0, timestamp_ms, label],
        )?;
        if changed == 0 {
            return Err(HistoryError::Invalid(
                "bookmark already exists or point is no longer recorded",
            ));
        }
        Ok(())
    }

    pub fn bookmarks(
        &self,
        session: SessionId,
        range: Range<i64>,
    ) -> Result<Vec<Bookmark>, HistoryError> {
        let mut query = self.connection.prepare_cached(
            "SELECT timestamp_ms, label FROM history_bookmarks WHERE session_id = ?1
             AND timestamp_ms >= ?2 AND timestamp_ms < ?3 ORDER BY timestamp_ms LIMIT 3600",
        )?;
        let rows = query.query_map(params![session.0, range.start, range.end], |row| {
            Ok(Bookmark {
                timestamp_ms: row.get(0)?,
                label: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn prune_metadata(
        &self,
        cutoff_ms: i64,
        active: Option<SessionId>,
    ) -> Result<(), HistoryError> {
        self.connection.execute(
            "DELETE FROM history_bookmarks WHERE rowid IN (SELECT rowid FROM history_bookmarks WHERE timestamp_ms < ?1 LIMIT 4096)",
            [cutoff_ms])?;
        self.connection.execute(
            "DELETE FROM history_sessions WHERE id IN (SELECT id FROM history_sessions s
             WHERE started_at_ms < ?1 AND id != COALESCE(?2, -1)
             AND NOT EXISTS (SELECT 1 FROM metric_samples m WHERE m.session_id = s.id) LIMIT 4096)",
            params![cutoff_ms, active.map(|id| id.0)],
        )?;
        Ok(())
    }

    pub fn start_session(
        &mut self,
        device_id: &str,
        timestamp_ms: i64,
    ) -> Result<SessionId, HistoryError> {
        if device_id.is_empty() || device_id.len() > 128 || timestamp_ms < 0 {
            return Err(HistoryError::Invalid("invalid history session"));
        }
        self.connection.execute(
            "INSERT INTO history_sessions (device_id, started_at_ms) VALUES (?1, ?2)",
            params![device_id, timestamp_ms],
        )?;
        Ok(SessionId(self.connection.last_insert_rowid()))
    }

    pub fn sessions(&self, device_id: &str, limit: usize) -> Result<Vec<Session>, HistoryError> {
        if device_id.is_empty() || device_id.len() > 128 || !(1..=MAX_READ_ROWS).contains(&limit) {
            return Err(HistoryError::Invalid(
                "invalid history device or session limit",
            ));
        }
        let mut statement = self.connection.prepare_cached(
            "SELECT id, started_at_ms FROM history_sessions WHERE device_id = ?1
             ORDER BY started_at_ms DESC, id DESC LIMIT ?2",
        )?;
        let sessions = statement.query_map(params![device_id, limit as i64], |row| {
            Ok(Session {
                id: SessionId(row.get(0)?),
                started_at_ms: row.get(1)?,
            })
        })?;
        Ok(sessions.collect::<Result<_, _>>()?)
    }

    pub fn append_batch(
        &mut self,
        session: SessionId,
        batch: &[Observation],
    ) -> Result<(), HistoryError> {
        if batch.len() > MAX_WRITE_BATCH {
            return Err(HistoryError::Invalid(
                "history batch exceeds the write limit",
            ));
        }
        let transaction = self.connection.transaction()?;
        {
            let mut insert = transaction.prepare_cached(
                "INSERT INTO metric_samples (session_id, timestamp_ms, metric_key, status, value)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for point in batch {
                let (status, value) = point.state.encode();
                if point.timestamp_ms < 0 || value.is_some_and(|value| !value.is_finite()) {
                    return Err(HistoryError::Invalid("invalid history observation"));
                }
                insert.execute(params![
                    session.0,
                    point.timestamp_ms,
                    point.metric.key(),
                    status,
                    value
                ])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn read(
        &self,
        session: SessionId,
        metric: MetricKey,
        range: Range<i64>,
        limit: usize,
    ) -> Result<Vec<Observation>, HistoryError> {
        if range.start < 0 || range.start >= range.end || !(1..=MAX_READ_ROWS).contains(&limit) {
            return Err(HistoryError::Invalid(
                "invalid history query range or limit",
            ));
        }
        let mut statement = self.connection.prepare_cached(
            "SELECT timestamp_ms, status, value FROM metric_samples
             WHERE session_id = ?1 AND metric_key = ?2 AND timestamp_ms >= ?3 AND timestamp_ms < ?4
             ORDER BY timestamp_ms LIMIT ?5",
        )?;
        let mut rows = statement.query(params![
            session.0,
            metric.key(),
            range.start,
            range.end,
            limit as i64
        ])?;
        let mut observations = Vec::new();
        while let Some(row) = rows.next()? {
            observations.push(Observation {
                timestamp_ms: row.get(0)?,
                metric,
                state: ObservationState::decode(
                    row.get_ref(1)?.as_str().map_err(rusqlite::Error::from)?,
                    row.get(2)?,
                )?,
            });
        }
        Ok(observations)
    }

    pub fn prune_before(&mut self, cutoff_ms: i64, limit: usize) -> Result<usize, HistoryError> {
        if cutoff_ms < 0 || !(1..=MAX_PRUNE_ROWS).contains(&limit) {
            return Err(HistoryError::Invalid(
                "invalid history retention cutoff or limit",
            ));
        }
        Ok(self.connection.execute(
            "DELETE FROM metric_samples WHERE rowid IN (
                SELECT rowid FROM metric_samples WHERE timestamp_ms < ?1
                ORDER BY timestamp_ms, rowid LIMIT ?2
             )",
            params![cutoff_ms, limit as i64],
        )?)
    }
}
