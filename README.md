# Universal Device Dashboard

<img src="src-tauri/icons/icon.png" alt="Universal Device Dashboard icon" width="80">

A desktop dashboard for monitoring the computer you’re using. See live resource usage, inspect running processes, and check which metrics your device supports.

**Version 0.1.0 · Development preview · MIT licensed**

[Get started](#quick-start) · [Platform support](#platform-support) · [Project documentation](#project-documentation) · [License](LICENSE)

## Features

- **Performance:** Live CPU, memory, GPU, storage, and network charts with detail views. GPU readings depend on the platform and adapter.
- **Process inspection:** Sort and search the process table, choose visible columns, and inspect or copy process details.
- **Device and hardware information:** View local device identity, hardware details, and available telemetry capabilities.
- **Session controls:** Adjust the sample interval, chart history, theme, and CPU and memory alert thresholds.

## Platform support

| Platform | Status |
| --- | --- |
| Windows | Development launch and live telemetry verified with MSYS2 UCRT64 and Rust GNU. GPU readings verified on Intel UHD Graphics. |
| Linux | Core collectors implemented. Native desktop build and live verification are pending. |
| Other devices | macOS, Android, remote devices, and network or IoT devices are future targets. |

Service and app inventory, process termination, and remote monitoring are pending. Windows installers and packaged Linux builds are also pending. See [platform verification](docs/PLATFORM_SUPPORT.md) and the [release checklist](docs/RELEASE_CHECKLIST.md).

## Quick start

Use Node.js 24 or another version supported by the lockfile, npm, and Rust 1.95 or newer. Run the commands from the project root after installing the [Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/).

### Windows with MSYS2 UCRT64

The verified Windows setup uses UCRT64 `gcc` and `windres`. Run in PowerShell and adjust the paths for your installation.

```powershell
$env:Path = 'C:\msys64\ucrt64\bin;C:\msys64\usr\bin;C:\nodejs;C:\Rust\Cargo\bin;C:\Windows\System32;C:\Windows'
rustup toolchain install stable-x86_64-pc-windows-gnu
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
npm.cmd ci
npm.cmd run tauri -- dev
```

For the MSVC toolchain, install the Visual Studio C++ workload and Windows SDK, select `stable-x86_64-pc-windows-msvc`, and use the same npm commands. The Windows desktop also requires WebView2.

### Linux

Install Tauri’s Linux dependencies for your distribution, including WebKitGTK 4.1. In a VM, use a checkout on the guest filesystem so Linux installs its own dependencies and build files.

```sh
npm ci
npm run tauri -- dev
```

Keep the development terminal open while using the dashboard. If port 1420 is busy, stop the earlier development session with **Ctrl+C**. `npm run dev` opens a browser preview. Native telemetry requires the Tauri desktop window.

## Architecture

React and TypeScript render the dashboard with Vite, Tailwind CSS, and ECharts. A dedicated Rust worker collects OS readings. The Tauri webview reads cached snapshots and capability data through typed local commands.

History and alerts are bounded to the current session. Telemetry stays on the machine. See [Architecture](ARCHITECTURE.md) and [Security model](SECURITY_MODEL.md).

## Project documentation

| Topic | Documents |
| --- | --- |
| Product and design | [Requirements](PRD.md), [design](DESIGN.md), [visual references](GUI_REFERENCE.md) |
| Telemetry and contracts | [Data sources](DATA_SOURCES.md), [API](API.md), [database design](DATABASE.md) |
| Verification and release | [Test results](docs/TEST_RESULTS.md), [test plan](TEST_PLAN.md), [release checklist](docs/RELEASE_CHECKLIST.md), [packaging](packaging/README.md) |
| Development history | [Project audit](docs/PROJECT_AUDIT.md), [bug fixes](docs/BUG_FIX_REPORT.md), [migration spec](docs/UNIVERSAL_MIGRATION.md), [implementation plan](IMPLEMENTATION_PLAN.md), [implementation checklist](IMPLEMENTATION_CHECKLIST.md) |
| Contributor guidance | [Contributor instructions](AGENTS.md), [workflow prompts](PROMPTS.md), [third-party notices](THIRD_PARTY_NOTICES.md) |

## License

Project source is distributed under the [MIT License](LICENSE). Dependencies retain their own licenses. See [Third-party notices](THIRD_PARTY_NOTICES.md).
