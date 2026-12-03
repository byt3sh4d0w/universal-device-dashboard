# Universal Device Dashboard

Licensed under the [MIT License](LICENSE). Copyright (c) 2026 Ayush Sharma.

**Work in progress.** Windows development builds and live telemetry have been verified using MSYS2 UCRT64 and the Rust GNU toolchain. Linux collectors are implemented, with Linux desktop build and runtime verification pending. Installers and other device platforms remain pending.

The app includes live CPU, memory, GPU where available, storage and network charts, detail views, process search and sorting, configurable process columns, local process inspection menus, capability discovery, session alerts and settings. Services, application inventory, process termination and remote monitoring are unsupported. Latest recorded frontend verification passed 21 tests and the TypeScript/Vite production build. Historical reports below describe earlier milestones.

An in-place evolution of the original Kali Linux dashboard specifications into a React + TypeScript + Tauri 2 + Rust desktop application. Windows and Linux are the first targets. This is an implementation in progress, not a released or fully verified MVP.

## Current architecture

React/Vite/Tailwind/ECharts renders typed snapshots from a Rust worker through three Tauri commands. Collection does not run in UI callbacks. The local registry exposes actual capability states. No local metrics server, cloud account, telemetry upload, remote management, or privileged helper is enabled.

The original requirements and visual assets are preserved. [Migration specification](docs/UNIVERSAL_MIGRATION.md) records the authorized architecture change; [checklist](IMPLEMENTATION_CHECKLIST.md) tracks actual verification. [Phase 0 audit](docs/PHASE_0_AUDIT.md) records the original state and backup hash. Historical GTK proposals are not current implementation requirements.

## Development

Requirements: Node/npm, Rust stable and WebView2 on Windows. Tauri documents the MSVC setup and the Linux packages, including WebKitGTK 4.1, in its [platform prerequisites](https://v2.tauri.app/start/prerequisites/).

On Windows, open PowerShell in this directory after installing **Desktop development with C++** and the Windows SDK through Visual Studio Build Tools. Run:

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
npm.cmd ci
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-msvc'
npm.cmd run tauri -- dev
```

The environment variable selects MSVC for this PowerShell session. If the build reports `link.exe not found`, check that the C++ workload and SDK are installed. If port 1420 is in use, stop any previous dashboard preview or development session with `Ctrl+C` in its terminal before launching again.

For the Windows GNU build, open **MSYS2 UCRT64** and run from the project directory. The PATH below matches the tested machine. Adjust the Node and Cargo directories if yours differ. The shorter PATH avoids the resource compiler failure observed with the inherited Windows environment.

```bash
export PATH=/ucrt64/bin:/usr/bin:/c/nodejs:/c/Rust/Cargo/bin:/c/Windows/System32:/c/Windows
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-gnu
npm run tauri -- dev
```

Install frontend dependencies with `npm ci` first if `node_modules` is missing. The UCRT64 shell needs both `gcc` and `windres` on PATH.

If you see a black or blank window, close it and restart with `npm run tauri -- dev`. Wait for Vite to report that `http://127.0.0.1:1420/` is ready and for Cargo to launch the executable. Keep that terminal running while you use the app. The development executable in `src-tauri/target/debug` expects the Vite server. If port 1420 is already occupied by an earlier dashboard session, stop that session with `Ctrl+C` before restarting. If the dashboard shows a recovery screen, use **Reload dashboard** or restart from the terminal.

With MSYS2 installed at `C:\msys64`, you can use the same GNU toolchain from PowerShell. Run `npm.cmd ci` once to restore dependencies, then use this in the project directory:

```powershell
$env:Path = 'C:\msys64\ucrt64\bin;C:\msys64\usr\bin;C:\nodejs;C:\Rust\Cargo\bin;C:\Windows\System32;C:\Windows'
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
npm.cmd run tauri -- dev
```

On Linux, run from this directory after installing the platform prerequisites:

```sh
npm ci
npm run tauri -- dev
```

A browser-only `npm run dev` is useful for UI inspection but cannot collect native metrics. It must show a desktop-required state rather than demo readings.

```sh
npm test
npm run build
node --test tests/security-config.test.mjs
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo check --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
npm run tauri -- build --debug --no-bundle
```

Core Rust checks do not require a webview: the `desktop` feature activates Tauri. `scripts/verify.ps1` and `scripts/verify.sh` run the baseline gates; `-Desktop` / `--desktop` includes the desktop build. A successful core test does not verify desktop startup.

## Product truth and scope

Show real measurements or an explicit unavailable state. CPU uses time deltas; process CPU is normalized to total logical CPU capacity. Process memory, system memory and filesystem capacity are different measurements. Network rates require two observations. Windows GPU availability depends on the adapter and driver. Linux GPU readings, application inventory, services and process actions are unsupported. Remote pairing and other device platforms remain future work until their acceptance tests pass.

No SQLite schema is active. Metrics stay in bounded memory; preferences must not persist process metadata. See [DATA_SOURCES.md](DATA_SOURCES.md), [SECURITY_MODEL.md](SECURITY_MODEL.md), [API.md](API.md), [DATABASE.md](DATABASE.md), and [TEST_PLAN.md](TEST_PLAN.md).

## Visual references

Both [reference-dashboard.png](docs/reference-dashboard.png) and [reference-dashboard2.png](docs/reference-dashboard2.png) govern the dense slate/lavender interface. Their example readings are never used as live data.

## Verification status

Consult [IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md) and the phase reports in `docs/`. Windows/Linux architecture is not a claim of platform runtime verification. macOS, Android/TV, remote servers, Raspberry Pi, network and IoT devices are extension targets, not implemented support.

## Preserved history

`backups/pre-universal-migration.zip` contains the original specifications, prompts and placeholder directories before migration. The installed skill directories are untouched. The original project had no Git repository. `BRAIN.md` remains the brain protocol; no brain state was fabricated when its CLI was unavailable.

Verification update (2026-11-16): 13 frontend tests, 10 Rust tests and three security configuration tests passed, along with strict TypeScript/Vite build and core Rust fmt/check/clippy. Windows native smoke verified advancing samples and matched independent CIM CPU count and memory totals. The desktop build fails in GNU windres resource preprocessing; no desktop launch or IPC verification is claimed. The local MVP remains incomplete. See [verification report](docs/PHASE_REPORT_2026-11-16.md).

Windows setup update (2026-11-17): Rust MSVC is installed on the test machine, and PowerShell reaches Tauri with the session commands above. A minimal MSVC compile still reports `link.exe not found`. The 13 frontend tests, type check and production build passed after the Vitest 5.1 upgrade.

The MSYS2 UCRT64 commands above built and launched the Windows desktop in development mode on 2026-11-17. The Overview showed live Windows data with advancing sample times. Production desktop acceptance remains pending.
