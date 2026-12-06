ALTER TABLE metric_samples RENAME TO metric_samples_v1;
DROP INDEX metric_samples_retention;

CREATE TABLE metric_samples (
    session_id INTEGER NOT NULL REFERENCES history_sessions(id) ON DELETE CASCADE,
    timestamp_ms INTEGER NOT NULL CHECK (timestamp_ms >= 0),
    metric_key TEXT NOT NULL CHECK (metric_key IN (
        'cpu.percent', 'memory.used_bytes', 'gpu.percent', 'storage.highest_used_percent',
        'network.receive_bytes_per_second', 'network.transmit_bytes_per_second', 'gpu.temperature_celsius',
        'memory.used_percent'
    )),
    status TEXT NOT NULL CHECK (status IN (
        'ok', 'warming_up', 'unavailable', 'unsupported', 'permission_denied', 'error', 'gap', 'stale'
    )),
    value REAL,
    CHECK ((status = 'ok') = (value IS NOT NULL)),
    PRIMARY KEY (session_id, metric_key, timestamp_ms)
) STRICT;

INSERT INTO metric_samples SELECT session_id, timestamp_ms, metric_key, status, value FROM metric_samples_v1;
DROP TABLE metric_samples_v1;
CREATE INDEX metric_samples_retention ON metric_samples(timestamp_ms);

CREATE TABLE recording_preferences (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    enabled INTEGER NOT NULL CHECK (enabled IN (0, 1)),
    retention_days INTEGER NOT NULL CHECK (retention_days BETWEEN 1 AND 30)
) STRICT;
INSERT INTO recording_preferences VALUES (1, 0, 7);

CREATE TABLE history_bookmarks (
    session_id INTEGER NOT NULL REFERENCES history_sessions(id) ON DELETE CASCADE,
    timestamp_ms INTEGER NOT NULL CHECK (timestamp_ms >= 0),
    label TEXT NOT NULL CHECK (length(label) BETWEEN 1 AND 120),
    PRIMARY KEY (session_id, timestamp_ms)
) STRICT;
