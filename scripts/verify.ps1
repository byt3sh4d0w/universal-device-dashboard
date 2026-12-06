param(
    [switch]$Desktop,
    [ValidatePattern('^[A-Za-z0-9][A-Za-z0-9._-]*$')]
    [string]$RustfmtToolchain
)
$ErrorActionPreference = 'Stop'
$npm = if ($env:OS -eq 'Windows_NT') { 'npm.cmd' } else { 'npm' }
$formatArgs = @('fmt', '--manifest-path', 'src-tauri/Cargo.toml', '--all', '--', '--check')
if ($RustfmtToolchain) { $formatArgs = @("+$RustfmtToolchain") + $formatArgs }
Push-Location (Join-Path $PSScriptRoot '..')
try {
    & $npm test
    if ($LASTEXITCODE -ne 0) { throw 'Frontend tests failed' }
    & $npm run build
    if ($LASTEXITCODE -ne 0) { throw 'Frontend build failed' }
    node --test tests/security-config.test.mjs
    if ($LASTEXITCODE -ne 0) { throw 'Security configuration tests failed' }
    cargo @formatArgs
    if ($LASTEXITCODE -ne 0) { throw 'Rust formatting failed' }
    cargo check --manifest-path src-tauri/Cargo.toml --locked
    if ($LASTEXITCODE -ne 0) { throw 'Rust check failed' }
    cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw 'Rust clippy failed' }
    cargo test --manifest-path src-tauri/Cargo.toml --locked
    if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed' }
    if ($Desktop) {
        & $npm run tauri -- build --debug --no-bundle
        if ($LASTEXITCODE -ne 0) { throw 'Desktop build failed' }
    }
} finally {
    Pop-Location
}
