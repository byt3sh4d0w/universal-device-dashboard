# Development scripts

`verify.ps1` (PowerShell) and `verify.sh` (POSIX shell) run frontend tests/build, IPC configuration tests, and Rust format/check/clippy/tests. They stop on a failing command. Add `-Desktop` / `--desktop` for a Tauri debug build. Install dependencies before invoking. Desktop prerequisites remain platform-specific; scripts do not install system packages or elevate privileges.

When Windows GNU builds use a separate installed toolchain for Rust formatting, run `./scripts/verify.ps1 -RustfmtToolchain stable-x86_64-pc-windows-msvc`. The option selects the toolchain for `cargo fmt`. Cargo check, Clippy, and tests use the active build toolchain.
