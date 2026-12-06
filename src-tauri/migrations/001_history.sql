CREATE TABLE history_sessions (
    id INTEGER PRIMARY KEY,
    device_id TEXT NOT NULL CHECK (length(device_id) BETWEEN 1 AND 128),
    started_at_ms INTEGER NOT NULL CHECK (started_at_ms >= 0)
) STRICT;

CREATE INDEX history_sessions_device_date ON history_sessions(device_id, started_at_ms, id);

CREATE TABLE metric_samples (
    session_id INTEGER NOT NULL REFERENCES history_sessions(id) ON DELETE CASCADE,
    timestamp_ms INTEGER NOT NULL CHECK (timestamp_ms >= 0),
    metric_key TEXT NOT NULL CHECK (metric_key IN (
        'cpu.percent', 'memory.used_bytes', 'gpu.percent', 'storage.highest_used_percent',
        'network.receive_bytes_per_second', 'network.transmit_bytes_per_second'
    )),
    status TEXT NOT NULL CHECK (status IN (
        'ok', 'warming_up', 'unavailable', 'unsupported', 'permission_denied', 'error', 'gap'
    )),
    value REAL,
    CHECK ((status = 'ok') = (value IS NOT NULL)),
    PRIMARY KEY (session_id, metric_key, timestamp_ms)
) STRICT;

CREATE INDEX metric_samples_retention ON metric_samples(timestamp_ms);
