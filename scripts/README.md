# Development scripts

`verify.ps1` (PowerShell) and `verify.sh` (POSIX shell) run frontend tests/build, IPC configuration tests, and Rust format/check/clippy/tests. They stop on a failing command. Add `-Desktop` / `--desktop` for a Tauri debug build. Install dependencies before invoking. Desktop prerequisites remain platform-specific; scripts do not install system packages or elevate privileges.
