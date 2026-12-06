CREATE TABLE change_snapshots (
    id INTEGER PRIMARY KEY,
    captured_at_ms INTEGER NOT NULL CHECK (captured_at_ms >= 0),
    payload TEXT NOT NULL CHECK (length(CAST(payload AS BLOB)) <= 1048576)
) STRICT;
