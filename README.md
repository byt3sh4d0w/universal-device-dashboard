<div align="center">

<img src="src-tauri/icons/icon.png" alt="Universal Device Dashboard icon" width="96">

# Universal Device Dashboard

**See what your computer is doing, from live resource usage to individual processes.**

![Version 0.1.0](https://img.shields.io/badge/version-0.1.0-7c5cfc)
![Tauri 2](https://img.shields.io/badge/desktop-Tauri%202-24c8db)
![Rust and React](https://img.shields.io/badge/stack-Rust%20%2B%20React-475569)
[![MIT License](https://img.shields.io/badge/license-MIT-2ea44f)](LICENSE)

[Downloads](https://github.com/byt3sh4d0w/universal-device-dashboard/releases) · [Quick start](#quick-start) · [Usage](#usage) · [Platform support](#platform-support) · [Architecture](#architecture) · [Testing](#testing)

</div>

**Development preview.** The Windows x64 installer and Android viewer APK are available from [GitHub Releases](https://github.com/byt3sh4d0w/universal-device-dashboard/releases). The Windows desktop executable launched with native telemetry. Clean-machine installer acceptance, Android Wi-Fi acceptance for Viewer 0.3.0, and a native Linux desktop run remain pending.

## What you can monitor

| View | What it shows |
| --- | --- |
| **Performance** | Live CPU, memory, GPU, storage, and network charts with links to detailed readings. |
| **Processes** | A searchable, sortable table with configurable columns, CPU and memory shading, and actions to inspect a process or copy its name or PID. |
| **Storage** | Mounted filesystem capacity and available space, plus disk activity when supported. |
| **Network** | Traffic and byte counters by interface, with adapter selection and available connection details. |
| **System, Hardware, and Devices** | Operating system, uptime, processor and memory details, local device identity, and available metric capabilities. |
| **Alerts and Settings** | Session alerts for CPU or memory threshold crossings, chart history, sampling interval, and light or dark appearance. |

See the [design guide and visual references](GUI_REFERENCE.md) for the original layout and styling references.

## Quick start

Install Node.js 24 and npm, Rust 1.95 or newer, and the [Tauri prerequisites for your platform](https://v2.tauri.app/start/prerequisites/). Clone the repository or use your existing checkout.

```sh
git clone https://github.com/byt3sh4d0w/universal-device-dashboard.git
cd universal-device-dashboard
```

### Windows with MSYS2 UCRT64

Use MSYS2 UCRT64 with `gcc` and `windres` available, plus WebView2. Run these commands in PowerShell from the project root. Adjust the paths to match your installation.

```powershell
$env:Path = 'C:\msys64\ucrt64\bin;C:\msys64\usr\bin;C:\nodejs;C:\Rust\Cargo\bin;C:\Windows\System32;C:\Windows'
rustup toolchain install stable-x86_64-pc-windows-gnu
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
npm.cmd ci
npm.cmd run tauri -- dev
```

For MSVC, install the Visual Studio C++ workload and Windows SDK, install and select `stable-x86_64-pc-windows-msvc` with Rustup, and run the same npm commands from PowerShell.

### Linux

Install the Linux development dependencies for your distribution, including WebKitGTK 4.1 and the D-Bus development package (`libdbus-1-dev` on Debian-based distributions). Persistent trusted phones also need an unlocked desktop Secret Service. In a VM, run from a checkout on the guest filesystem so it can build with Linux dependencies.

```sh
npm ci
npm run tauri -- dev
```

The desktop command starts Vite and opens the Tauri window. Keep the terminal open while using the app. If port 1420 is busy, stop the earlier development session with **Ctrl+C**. Use `npm run dev` for a browser preview. The Tauri window is required for live readings.

## Usage

1. Start on **Performance** to see the latest readings. Select **Details** on a card to inspect the resource.
2. Open **Processes** to search by name or PID, sort by CPU or memory, or change the visible columns. Right-click a row or use **⋯** to inspect it or copy details.
3. Open **Storage** or **Network** to inspect a drive or adapter. Available readings depend on the OS and hardware.
4. Use **Devices** to check what the collector supports, and **Settings** to change the theme, history window, refresh rate, or alert thresholds.

## Platform support

| Platform | Verification |
| --- | --- |
| **Windows** | Live development runtime verified with Rust GNU and MSYS2 UCRT64. GPU telemetry was exercised on Intel UHD Graphics. |
| **Linux** | Core CPU, memory, storage, network, and process collectors are implemented. Desktop build and runtime verification are pending. Linux GPU telemetry is unsupported. |
| **Android** | Read-only viewer for PC telemetry over the local network. |
| **Other targets** | macOS, phone telemetry collection, and network or IoT device adapters are future scope. |

**Services** and **Applications** provide searchable local inventories. Windows reports Service Control Manager entries and applications registered for uninstall. Linux support targets systemd service units and XDG desktop applications. In **Processes**, the row menu offers **End process…** for the Windows collector. A native confirmation and Windows permissions apply. **Devices → Remote devices** starts private-network sharing, creates QR and text invitations, and lists phones you can revoke. See [Android viewer setup](docs/ANDROID_VIEWER.md), [platform evidence](docs/PLATFORM_SUPPORT.md) and the [release checklist](docs/RELEASE_CHECKLIST.md).

## Architecture

```mermaid
flowchart LR
    OS["Operating system APIs and counters"] --> Worker["Rust sampling worker"]
    Worker --> Cache["Latest telemetry snapshot"]
    Cache --> IPC["Tauri local commands"]
    IPC --> UI["React dashboard"]
```

The Rust worker collects measurements independently of the UI. React and TypeScript use Tauri commands to read cached data. ECharts renders live history, with Vite and Tailwind CSS supporting the frontend.

| Path | Role |
| --- | --- |
| [`src/`](src/) | React interface, charts, settings, and typed desktop client |
| [`src-tauri/`](src-tauri/) | Rust platform collectors, snapshot cache, and desktop commands |
| [`tests/`](tests/) | Frontend behavior and security configuration checks |
| [`docs/`](docs/) | Platform evidence, design decisions, and release documentation |

## Security and privacy

Telemetry is read on the local machine with the current user's permissions. Tauri scopes the app's telemetry commands to its main window. Chart history and alerts stay in memory for the session. See the [security model](SECURITY_MODEL.md) and [measurement sources](DATA_SOURCES.md).

## Testing

```sh
npm test
node --test tests/security-config.test.mjs
npm run build
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

The [verification record](docs/TEST_RESULTS.md) includes 21 frontend tests, three static security checks, a production frontend build, and earlier Windows Rust and desktop verification. See the [test plan](TEST_PLAN.md) for desktop acceptance criteria.

## Project documentation

| Topic | Where to read more |
| --- | --- |
| Product and design | [Requirements](PRD.md) · [Design](DESIGN.md) · [GUI references](GUI_REFERENCE.md) |
| System internals | [Architecture](ARCHITECTURE.md) · [Data sources](DATA_SOURCES.md) · [API](API.md) · [Database design](DATABASE.md) |
| Verification and release | [Test results](docs/TEST_RESULTS.md) · [Release checklist](docs/RELEASE_CHECKLIST.md) · [Packaging](packaging/README.md) |
| Development history | [Migration spec](docs/UNIVERSAL_MIGRATION.md) · [Implementation plan](IMPLEMENTATION_PLAN.md) · [Implementation checklist](IMPLEMENTATION_CHECKLIST.md) · [Project audit](docs/PROJECT_AUDIT.md) · [Bug fixes](docs/BUG_FIX_REPORT.md) |
| Community | [Contributing](CONTRIBUTING.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security policy](SECURITY.md) |
| Contributor workflow | [Project instructions](AGENTS.md) · [Workflow prompts](PROMPTS.md) |

## License

The project is licensed under [MIT](LICENSE). Dependencies are covered by their own licenses. See [Third-Party Notices](THIRD_PARTY_NOTICES.md).
