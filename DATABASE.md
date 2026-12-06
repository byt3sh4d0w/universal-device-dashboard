> **Migration status (2026-11-15):** The active Windows/Linux React + TypeScript + Tauri 2 requirements and contract are in [UNIVERSAL_MIGRATION.md](docs/UNIVERSAL_MIGRATION.md). That accepted specification supersedes Kali-only, GTK/Relm4 and old milestone requirements below. Historical proposals below are retained for measurement semantics and design rationale; they are not claims of implemented features. Actual progress is in [IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md).

# Database Design

## System Black Box and Change Detective storage

The desktop Black Box stores history in `black-box.sqlite3` in the per-user application data directory. A dedicated worker reads the existing native snapshot cache every ten seconds when the user enables recording. It writes bounded transactions, flushes on a normal stop or shutdown, and prunes old rows in batches once per minute. Live collection runs independently.

- `history_sessions` keeps a database-local session ID, a device ID and the UTC epoch start time in milliseconds.
- `metric_samples` has a composite key of session, metric and UTC epoch timestamp in milliseconds. The recorder stores CPU and GPU utilization, memory usage in bytes and percent, highest storage utilization, aggregate receive and transmit rates in bytes per second, and reported GPU temperature.
- Only successful samples carry a number. Warm-up, unavailable, unsupported, permission denied, collector error and recording gap are explicit states.
- Writes accept up to 512 samples per transaction. Queries use inclusive start and exclusive end times. Scheduled retention deletes up to 4,096 sample rows per pass.
- The store preserves databases with newer schema versions and reports an error. The current schema holds aggregate metrics and device/session identifiers. The recorder must supply the bounded local device ID and keep process names, executable paths, hostnames, network addresses and SSIDs out of history.
- Schema 2 preserves v1 samples and adds stale readings, GPU temperature, physical memory utilization, recording preferences, and incident bookmarks. Recording defaults to off with seven days of retention. The user can select one to thirty days. Storage usage is SQLite page count times page size, including free pages that SQLite can reuse.
- Each app run that records starts a local session on its first fresh sample. The timeline queries one session and metric at a time and reports when its 3,599-row limit cuts off results. CSV export contains the selected readings. JSON also includes the selected range's bookmarks.
- Schema 3 adds local Change Detective captures. Captures are manual and limited to 24 records of up to 1 MiB each. The inventory contains readable application, service, OS, hardware, driver and adapter information with hashed comparison keys. It excludes network addresses and SSIDs. This count limit is independent of the metrics retention setting.

The remaining sections preserve the earlier proposal for optional settings, scan metadata and future persistence.

## 1. Purpose and decision

The live dashboard does not require a database. Use bounded in-memory structures for current snapshots and short graph histories.

SQLite is the proposed optional local database for:
- User settings that benefit from persistence.
- Optional historical system metrics.
- Optional scan metadata/cache indexes if later justified.

Do not create a server database, cloud backend, user accounts or row-level security for this single-user local desktop MVP.

## 2. Data model

### `settings`
Stores explicitly persisted application settings.

| Column | Type | Constraints | Description |
|---|---|---|---|
| `key` | TEXT | PRIMARY KEY | Stable setting identifier |
| `value_json` | TEXT | NOT NULL | Validated setting value serialized as JSON |
| `updated_at_ms` | INTEGER | NOT NULL | Unix epoch milliseconds |

Only known setting keys and validated value types may be stored. Do not store secrets.

### `metric_samples`
Optional historical metric samples. Use only if persistent history is enabled.

| Column | Type | Constraints | Description |
|---|---|---|---|
| `id` | INTEGER | PRIMARY KEY | Local row identifier |
| `timestamp_ms` | INTEGER | NOT NULL | Observation time in epoch milliseconds |
| `metric_key` | TEXT | NOT NULL | Stable metric identifier, e.g. `cpu.total` |
| `value` | REAL | NOT NULL | Numeric value |
| `unit` | TEXT | NOT NULL | Explicit unit |
| `source` | TEXT | NOT NULL | Collector/source identifier |
| `status` | TEXT | NOT NULL | Validated status enum |
| `quality` | TEXT | NOT NULL | Direct, correlated, estimated or not applicable |

Avoid persisting high-volume per-process or per-file samples by default. Those can create substantial write load and sensitive records.

### `scan_cache` (deferred; add only if benchmarks justify it)
A possible cache for directory scan results. Before implementing, define cache invalidation and filesystem identity rules. Do not add this table in the first schema migration without evidence that an index is required.

## 3. Relationships / ER diagram

```text
settings
  key (PK)
  value_json
  updated_at_ms

metric_samples
  id (PK)
  timestamp_ms
  metric_key
  value
  unit
  source
  status
  quality
```

There are no foreign keys between these tables. Settings are key/value records; metric samples are append-only observations.

## 4. Constraints and validation

- `timestamp_ms` must be a non-negative, valid epoch-millisecond value.
- `metric_key`, `unit`, `source`, `status` and `quality` must be non-empty and validated against application-defined values.
- `value` must be finite; reject NaN and infinity.
- Validate settings against an allowlist and per-setting range.
- Store units with values; do not infer units from metric names.
- A status other than valid may require a nullable value in a future schema revision. If unavailable samples are persisted, revise the schema before implementation so missing data is represented without fabricated zeroes.
- Never store secrets or credentials.

## 5. Indexes

For optional history:
- Composite index on `(metric_key, timestamp_ms)` supports retrieving a metric over a time range.
- Avoid indexes that do not support a defined query.
- Evaluate write overhead before adding additional indexes.

## 6. Ownership and authorization

The database is local to the current OS user and should be created in the standard per-user application data directory with restrictive permissions. OS filesystem permissions are the primary ownership boundary. No row-level security is applicable.

## 7. Sensitive data

Do not persist process command lines, full file paths, connection endpoints or file contents in the initial history schema. Store only aggregate metrics by default. If a later feature needs detailed event history, it requires a documented privacy and retention decision.

## 8. Migrations and seed strategy

- Use versioned, transactional migrations.
- Keep migration files in source control.
- Back up or preserve existing data before destructive schema changes.
- No production seed data is needed.
- Tests may create temporary databases and synthetic metric samples.
- Do not seed fake values into the live dashboard.

## 9. Retention

- In-memory history uses a bounded ring buffer.
- Persistent history is optional and has a configurable retention period.
- Purge old samples in bounded batches.
- Do not block the UI while purging or migrating.
- If storage is full or writes fail, continue live monitoring and show a persistence warning.

## 10. Backup and recovery

No server backup system is required. If persistent history is enabled, document a safe SQLite backup/export approach. On corruption, preserve the original file where possible, report the problem and allow live monitoring to continue. Never silently discard the database.

