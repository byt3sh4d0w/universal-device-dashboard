param([switch]$Desktop)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    npm test
    if ($LASTEXITCODE -ne 0) { throw 'Frontend tests failed' }
    npm run build
    if ($LASTEXITCODE -ne 0) { throw 'Frontend build failed' }
    node --test tests/security-config.test.mjs
    if ($LASTEXITCODE -ne 0) { throw 'Security configuration tests failed' }
    cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
    if ($LASTEXITCODE -ne 0) { throw 'Rust formatting failed' }
    cargo check --manifest-path src-tauri/Cargo.toml --locked
    if ($LASTEXITCODE -ne 0) { throw 'Rust check failed' }
    cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Rust clippy failed' }
    cargo test --manifest-path src-tauri/Cargo.toml --locked
    if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed' }
    if ($Desktop) {
        npm run tauri -- build --debug --no-bundle
        if ($LASTEXITCODE -ne 0) { throw 'Desktop build failed' }
    }
} finally {
    Pop-Location
}
