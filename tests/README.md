# Tests

Frontend behavioral tests live under tests/frontend. IPC configuration invariants are checked by `node --test tests/security-config.test.mjs`. Rust calculation and collector tests live beside their modules and in src-tauri/tests. Synthetic test data must never be imported into production source. See TEST_PLAN.md and docs/UNIVERSAL_MIGRATION.md for runtime acceptance gates.
