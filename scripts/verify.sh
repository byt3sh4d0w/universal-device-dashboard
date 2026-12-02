#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")/.."
npm test
npm run build
node --test tests/security-config.test.mjs
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo check --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
if [ "${1:-}" = '--desktop' ]; then
    npm run tauri -- build --debug --no-bundle
fi
