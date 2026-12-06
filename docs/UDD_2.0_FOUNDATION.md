# UDD 2.0 foundation and development ledger

The master development brief supersedes the earlier feature roadmap. The existing migration specification and implementation decisions describe the current runtime. The historical Kali and GTK proposals remain useful design records.

## Baseline and architecture

| Layer | Observed implementation |
| --- | --- |
| Rust | Separate Windows and Linux collectors produce versioned snapshots. The background worker stores a single latest `Arc<Snapshot>` and uses a wakeable sampling loop. SQLite history storage is tested independently of the live worker. |
| TypeScript | React reads the cache through Tauri IPC. A shared in-flight snapshot request and one hook control polling. Chart history is bounded to 300 points. |
| JavaScript | The repository's `.mjs` test checks Tauri capabilities, content security policy, and development server configuration. |
| CSS and HTML | The frontend stylesheet and HTML entry point provide presentation, structure and startup feedback. |
| PowerShell and POSIX shell | The two verification scripts invoke development tools with fixed commands. Source inspection found no process spawning or shell fallback in the runtime telemetry path. The spawn in the Rust worker creates a thread. |
| Tauri | The local main window can read the cache, list local devices and set a Rust-validated interval. The current capability grants no shell or filesystem operations. |

Windows native telemetry passed the live host smoke check. Linux collector code and parser tests are present. Linux desktop execution remains unverified. Local service and application inventories and guarded Windows process termination are implemented. Linux process termination, Linux GPU, and remote devices remain unsupported. Historical recording, diagnosis, change tracking, process graphs, storage analysis and portable reports are planned.

## Findings and repairs

| Priority | Evidence and impact | Change or next check |
| --- | --- | --- |
| Medium | The IPC client previously trusted return annotations. A response carrying schema version 1 could pass the hook's version check with an object in place of a network array and then reach array operations in chart code. | `src/lib/telemetryWire.ts` checks the version, timestamps, device identity, status and value pairs, and nested fields before state updates. Invalid responses enter the existing error and retry path. Regression tests use the actual desktop client with a mocked Tauri transport. Full runtime test still required for platform-specific fields. |
| Medium | The PowerShell verifier exited at `cargo fmt` because the installed GNU toolchain lacks the formatter. The host already has Rustfmt in the MSVC toolchain. | `scripts/verify.ps1` accepts an explicit formatting toolchain and uses `npm.cmd` on Windows. The formatter selection uses a validated argument passed directly to Cargo. Build checks continue to use the active toolchain. |
| Investigation | Every accepted sample can still carry a complete process list over IPC. Profiling has yet to establish what this costs in serialization, rendering or memory. | Establish whole-process-tree CPU and memory baselines with the same workload before changing process refresh or publication cadence. |
| Verification gap | The environment has a Windows GNU toolchain. The WSL inventory returned a path error. | Run the project in the Kali guest or an independent Linux desktop and compare metrics with native OS tools. A shell parser check does not establish Linux runtime support. |

The new local `cross-platform-telemetry` skill under `.agents/skills/` records the project-specific collector and wire-contract workflow. Existing architecture-audit and verification skills cover the general process. Create further skills alongside the modules that need them.

The [Tauri security guidance](https://v2.tauri.app/security/) informs the command boundary. Frontend response validation protects render and state handling. Backend capability and argument checks remain the authorization boundary.

## Verification record

| Environment and command | Outcome |
| --- | --- |
| Windows, original `./scripts/verify.ps1` under Rust GNU | 21 frontend tests, frontend build and three static security tests passed. The overall run exited 1 at the missing GNU Rustfmt component. |
| Windows, `cargo +stable-x86_64-pc-windows-msvc fmt --manifest-path src-tauri/Cargo.toml --all -- --check` | Exit 0. |
| Windows GNU, `cargo check --manifest-path src-tauri/Cargo.toml --locked --offline` and `cargo clippy --manifest-path src-tauri/Cargo.toml --locked --offline --all-targets -- -D warnings` | Both exit 0. |
| Windows GNU, `cargo test --manifest-path src-tauri/Cargo.toml --locked --offline` | Exit 0. 19 unit tests and one wire contract integration test passed. |
| Windows GNU, `cargo run --manifest-path src-tauri/Cargo.toml --locked --offline --example smoke -- --verify-host 12 16795312128` | Exit 0. Advancing native samples matched the recorded host CPU count and physical-memory reference. First sample 197.1 ms, first collection 192.4 ms, second collection 82.7 ms, second sample period 1,010 ms. This is one collector-only observation. |
| Windows PowerShell parser and MSYS2 `sh -n scripts/verify.sh` | Zero PowerShell parser errors and shell exit 0. |
| Windows after IPC change, `npm test`, `node --test tests/security-config.test.mjs` and `npm run build` | All exit 0. 24 frontend tests and three static security tests passed. Strict TypeScript and production frontend build passed. |
| Windows GNU, `./scripts/verify.ps1 -RustfmtToolchain stable-x86_64-pc-windows-msvc` | Completed all frontend, security configuration and core Rust checks with exit 0. |
| Windows GNU, `npm.cmd run tauri -- build --no-bundle` | Exit 0. Produced the optimized Windows desktop executable. |
| Windows, earlier direct launch of the optimized desktop EXE | A titled window appeared and an earlier launch exited with code 0. The reason the earlier window disappeared could not be established from the available evidence. |
| Windows, optimized EXE with the typed IPC client in a persistent launch session | The native window rendered Performance. A sample timestamp advanced by one second, CPU advanced from 9% to 18.9%, GPU from 2.1% to 3.1%, and network readings changed. RAM, commit, page-file allowance and storage appeared. Actual page-file usage was unavailable. During navigation verification Windows reported a minimized window. A later process check found the process alive and responsive. No lifecycle change was supported by this evidence. |
| Windows GNU, `./scripts/verify.ps1 -RustfmtToolchain stable-x86_64-pc-windows-msvc` after SQLite storage | Exit 0. 24 frontend tests, strict TypeScript and Vite build, three IPC configuration tests, Rust format/check/clippy with warnings denied, and 23 Rust tests including three history store integration tests. |
| Windows GNU, `npm.cmd run tauri -- build --no-bundle` after SQLite storage | Exit 0. The optimized Rust build took 3 minutes 24 seconds and produced `src-tauri/target/release/universal-device-dashboard.exe`. This is build time. |
| Rebuilt Windows EXE, direct launch and desktop interaction | Performance displayed advancing samples and visible charts. Processes displayed 168 live rows at the observed sample. Settings opened and displayed sampling, history, threshold and theme controls. Maximize resized the layout, restore returned it to normal size, and clicking Close removed the window. The launcher reported process exit code 0. |

## Windows process-tree baseline

The optimized desktop process and its six `msedgewebview2` descendants ran on a Windows host with 12 logical processors. Windows process counters were sampled eight times about two seconds apart over 17.25 seconds. The window was last observed minimized. Cumulative CPU deltas across all seven processes represented 2.43% of total logical CPU capacity over the interval. Summed private committed memory averaged 274.6 MiB and peaked at 275.2 MiB. These figures describe one short minimized observation. Repeat under controlled visible idle and active use, capture first rendered sample and shutdown, and run a longer soak before optimizing or claiming improvements.

Changing settings, drag resize, minimizing and restoring in one controlled sequence, and inducing a live retry remain pending. Stale detection, focus refresh and IPC failure handling have automated coverage. Windows collector smoke previously checked CPU count and total physical RAM against independent host data. The latest window check did not compare all readings against a concurrent Windows reference.

## Linux verification

Platform selection uses target-specific compilation. Linux reads bounded `/proc/stat`, `/proc/meminfo` and `/proc/net/dev` input, maps denied reads to an explicit metric state and uses shared collectors for storage and process information. The Linux CPU, memory and network parser tests passed in the Windows test harness. Linux GPU remains unsupported. WSL inventory failed with `The system cannot find the path specified`; the active Rust target was Windows GNU. The Kali guest was not accessible for a Linux build or desktop run.

In a Linux graphical session, install the distribution's C build toolchain and Tauri development dependencies including WebKitGTK 4.1. Copy or check out the project onto the guest filesystem and run:

```sh
npm ci
sh scripts/verify.sh --desktop
npm run tauri -- dev
```

Compare RAM and swap with `free -b`, storage with `df -B1`, network counters with `ip -s link`, CPU/process activity with `top`, and uptime with `/proc/uptime`. Align sampling intervals and labels before comparing rates. Exercise a cold start, device capability display, navigation and a normal close.

## Black Box increment and next milestones

The platform-independent Rust store creates the initial database schema, discovers sessions by device, writes in bounded transactions and queries a time range per metric. Integration tests exercise reopening on disk, preserving a newer schema, rejecting invalid inputs and pruning a bounded batch. Gap states are representable now. Automatic gap detection and retention require the recorder. See [database design](../DATABASE.md).

1. Finish Windows acceptance and repeat the process-tree baseline under controlled workloads, including startup and shutdown.
2. Verify Linux build and runtime independently. Validate availability, permissions and supported collector definitions before sharing performance or compatibility claims.
3. Address confirmed collector or rendering bottlenecks with comparable measurements. Keep local live monitoring independent of persistence.
4. Connect real collector snapshots to an opt-in history worker with bounded buffering, time-based sampling, scheduled retention and graceful flushing. Add user-facing history navigation, charts, bookmarks and CSV/JSON export after the recorder is verified.
5. Build System Doctor and Change Detective on verified observations. For Doctor, rule inputs need timestamps, explicit gaps and a defined window by metric. Skip thresholds without sufficient coverage, use actual swap activity rather than a page-file allowance, and retain evidence, severity, uncertainty, affected components and safe recommendations. Follow with Process DNA, Storage Intelligence and Diagnostic Passport.
6. Defer pairing, automation and optional AI to their security and capability milestones. The current roadmap includes authorized, read-only monitoring first.

## Live canvas hover corruption

The original Windows release reproduced rectangular holes across the Memory plot after two diagonal pointer sweeps while live samples advanced. The tooltip still displayed a sampled value. The shared `HistoryChart` used the ECharts 6.1.0 canvas renderer with partial repaint enabled. That configuration and the visible failure match [ECharts issue #21634](https://github.com/apache/echarts/issues/21634). The component already maintained one chart instance per mount and disposed both the instance and its resize observer on unmount.

The shared renderer now repaints the full canvas. The first rebuilt Windows run cleared the rectangular corruption, and also exposed an independent stale tooltip during scrolling with a stationary pointer. ECharts retains chart-local hover coordinates across live updates. A scroll can move a chart under the pointer without a fresh pointer-move event, and the default tooltip hide delay can leave the previous chart's tooltip visible briefly. The shared chart now clears axis hover on scroll, pointer exit and resize, and removes its listeners on unmount. During ordinary hover, live updates continue to use ECharts' built-in tooltip behavior.

This applies to Performance and its CPU, memory, GPU, disk activity and network detail views. The same frontend path runs in each WebView. Regression checks failed separately on the original partial-repaint setting and the missing scroll cleanup. The test exercises stable chart instances, live series updates, null sample preservation, one dismissal per hover, and observer and listener cleanup.

## Local inventory and guarded process actions

Services and Applications fetch separate read-only inventories when their pages open or the user clicks Refresh. The telemetry worker does not scan either inventory. The frontend validates the response and displays unavailable, denied and empty states. Windows reads services and current state through the Service Control Manager, and application details through registered uninstall keys. Linux targets the loaded systemd service list and XDG application desktop entries. These inventories cover the records each OS source exposes.

The Windows process action accepts only a PID and start time from a fresh local sample. The backend checks permissions, user, session and protected targets, opens a native confirmation with Cancel selected, then matches the precise native creation timestamp before using an owned process handle. Automated Windows tests rejected protected targets and a mismatched creation timestamp, then confirmed termination of a disposable child. The first version exposes no service control or app uninstall operations.

Windows native inventory smoke returned 290 services and 71 application entries. Independent `Get-Service` and uninstall registry queries matched both counts. `npm test` passed 28 tests, the Node security configuration suite passed three tests, and Windows GNU Rust formatting, desktop check, desktop Clippy with warnings denied and all 28 regular Rust tests passed. The native inventory test ran separately because it requires access to the local SCM.

The optimized desktop build passed and launched. The Windows Devices page showed Services, Applications and Process Actions as supported. The Applications page displayed real inventory rows with version and publisher. Windows SCM rows and process termination were verified through native tests. The full process-menu-to-dialog interaction was not exercised while the user was operating the desktop window.

At this milestone, the separate Android pilot described below provided manually enrolled read-only monitoring.

## Android viewer pilot

The optional `udd-remote-agent` CLI and native Android viewer implement one-snapshot reads over mutual TLS 1.3. The agent uses an explicit private network address, requires the enrolled viewer certificate, and expires after 15 minutes. The Android APK uses the device KeyChain for the viewer certificate and confirms the PC CA fingerprint. The aggregate feed excludes local device names, process data, volume paths and interface addresses. See [setup instructions](ANDROID_VIEWER.md) and [protocol and production acceptance criteria](REMOTE_PROTOCOL.md).

The Windows GNU optimized agent build, Rust formatting, Clippy and 34 Rust tests passed. Windows loopback transferred a real collector snapshot and rejected a missing client certificate, a different certificate signed by the same CA and an incorrect PC name. Android SDK API 34 built the debug APK, and APK signature verification passed. ADB reported zero connected devices, so Android runtime, certificate installation and Wi-Fi end-to-end verification remain pending. The desktop suite passed 28 frontend tests, three security configuration checks and the TypeScript/Vite build.

## In-app Android sharing

The user’s Android screenshot confirmed a successful Wi-Fi read from the earlier certificate pilot. The updated workflow starts in **Devices → Remote devices** and uses a 15-minute code with a certificate fingerprint and a random secret. This version uses the dashboard’s existing Rust sampler. Android viewer 0.2.0 graphs CPU, memory, GPU and storage. It supports touch inspection, pause and disconnect and polls only in the foreground. The standalone agent remains available for the legacy protocol.

The optimized Windows app launched and displayed the new sharing card with sharing off and the suggested Wi-Fi address. Submitting a loopback address through the desktop UI was rejected. The Windows SDK build signed and verified APK 0.2.0, and the Android code parser passed a JVM round trip and six malformed-input checks. This updated phone workflow still awaits a physical-device run.

Windows GNU Rust formatting, the legacy agent build check, and all four focused pairing tests passed. The pairing tests covered an authenticated snapshot, wrong TLS identity and secret rejection, address validation, and immediate shutdown of the listener and active socket. The frontend passed 29 tests with one worker, three security configuration checks, and the TypeScript/Vite build. The broader desktop-feature Rust test executable compiled but Windows stopped it before any tests ran with loader error `0xc0000139`. The optimized desktop application itself launched successfully.
## Android chart refresh

The user confirmed the pairing-code viewer was receiving live PC readings on their phone. Viewer 0.2.1 adds a responsive metric grid, shaded chart areas, labeled adaptive CPU and GPU scales, and a history window that grows to one minute. All 13 chart-scale checks and seven pairing parser checks passed. APK 0.2.1 replaced 0.2.0 at the existing path, and its Android signature matched the previous build. No Android device appeared in ADB, so the updated layout has not been checked on a phone.

## Trusted phone sharing and Android Viewer 0.3.0

An opt-in dashboard session advertises its private IPv4 endpoint over DNS-SD. The Android viewer looks up nearby PCs and uses the advertisement as an address hint. Pairing still verifies the PC's full TLS certificate fingerprint. QR codes and text carry the same single-use invitation. A separate device credential survives invitation expiry, and Windows Credential Manager or Linux Secret Service retains up to four authorized phones. Android can remember one PC using encrypted storage backed by Android Keystore. The dashboard supports four monitoring durations up to eight hours and revokes individual phone credentials. See [remote protocol and audit](REMOTE_PROTOCOL.md).

The frontend passed 30 tests and all three security configuration checks. The TypeScript and Vite production build, Rust formatting check, and Git whitespace check passed.

The Android viewer keeps the single-column layout and adds logical CPU selection, network graphs, battery charge, GPU temperature where available, and connection and reconnection states. Chart selection supports touch, keyboard, and accessibility actions. Windows battery uses the native power-status API. Linux reads the capacity of a single present system battery. The current Windows GPU collector does not report a temperature.

The Windows GNU release build launched and displayed live CPU, memory, storage, GPU, and network telemetry. A Windows loader probe exited with `0xc0000139` before adding the Common Controls v6 manifest and exited normally with it. The repaired release-profile desktop suite passed 51 tests. An additional temporary Credential Manager write, read, and delete test passed. The Android SDK built and verified APK 0.3.0 with the existing signing key. JVM checks passed for chart scaling, pairing-code parsing, and discovery endpoint parsing. ZXing decoded the QR image produced by the desktop generator and recovered a valid invitation. ADB reported zero connected devices, so QR capture, multicast discovery, and reconnect over Wi-Fi still need a physical-device test. Linux build and runtime verification remain open.

## Local investigation milestone — 2026-12-06

- **System Black Box** records real local observations every ten seconds when enabled. It writes on a separate bounded worker and supports retention, time range selection, chart zoom and pan, gaps, bookmarks, and CSV and JSON exports. Start from the Black Box tab and choose **Start recording**.
- **System Doctor** evaluates the selected recorded range for sustained CPU utilization, physical memory occupancy, low storage and reported GPU temperature. It requires continuous evidence and shows the readings behind its findings. Swap and paging, thermal throttling, process anomalies, memory growth, battery diagnostics and recurring baselines remain open.
- **Change Detective** compares manual captures of supported application, service, OS, hardware, graphics driver and network adapter information. A Doctor finding can open the nearest captures around its confirmation time. Timing alone cannot establish causation. Automatic captures, startup entries, OS update inventory and wider settings coverage remain open.
- Reviewed the actual text and QR invitation, TLS verification, token storage and revocation paths. Text and QR use the same 128-bit random secret. The Windows tests covered TLS identity, stale and replayed invitations, authorized monitoring beyond invitation expiry, revocation and listener shutdown. ADB again reported no connected phone. Android acceptance still needs a physical Wi-Fi test, and Android history and findings still need their own authorization and implementation.
- The optimized Windows desktop Rust suite passed 55 tests, with two platform integration tests and one subprocess fixture ignored by the default harness. The native recording test wrote eight actual metric series and reopened the database successfully after shutdown. The migration test preserved existing data. Linux runtime remains unverified.
- Rust formatting, release desktop Clippy with warnings denied and Git whitespace checks passed. The frontend passed 33 tests, including incident capture selection and difference filtering, plus three IPC and CSP configuration checks. TypeScript and Vite built successfully.
- The rebuilt Windows EXE opened a responding window. In one smoke run the native window handle appeared after 0.35 seconds. The dashboard process used 203.1 ms of CPU time during a ten-second sample and had a 34.7 MiB working set at the end. This measurement covers the main process only. It excludes WebView child processes and does not compare recording enabled and disabled.
- The current Android Viewer 0.3.0 APK remains at `android-viewer/build/sdk/udd-viewer-debug.apk`. The Windows distributable path is `src-tauri/target/release/universal-device-dashboard.exe`.
- The existing APK passed Android signature verification again. The temporary pre-build Windows executable was removed after the replacement launched successfully.

## UDD Mobile 0.4.0-preview.1 — Android layout

The first mobile redesign increment uses the specified dark palette and preserves full-width, single-column charts. Overview shows the eight supported live chart cards. Performance provides logical CPU selection, and Devices contains discovery, QR and text pairing and trusted PC controls. Navigation stays below the scrollable content and remembers each tab's scroll position when switching. This increment reuses the existing secure transport and bounded chart buffers.

The SDK build and APK signature verification passed. Package identity is `io.universaldevicedashboard.viewer` and version code increased from 6 to 7. The signer matches Viewer 0.3.0. Standalone JVM suites passed 16 chart-scale checks, seven pairing cases and 14 discovery endpoint cases. Installing over an existing copy, layout at different screen sizes and physical Wi-Fi acceptance remain unverified because ADB found no attached device and no emulator was installed. No runtime performance figures were collected.

The build replaces the APK at `android-viewer/build/sdk/udd-viewer-debug.apk`. The current desktop build is shared with the December 6 Windows preview. Continue with interactive chart expansion and time ranges, local Android telemetry with separate history buffers, persistent settings, and an authorized historical and diagnostic read path.

## UDD Mobile 0.4.0-preview.2 — Fullscreen chart inspection

Each metric can open a fullscreen copy of its current samples. The copy stays still during inspection while live polling continues. The 30-second, 1-minute, 5-minute and 15-minute ranges appear as enough history accumulates. Earlier and Later move by half a window within the buffered time span. Panning keeps selection inside the visible range, and missing samples and reconnect gaps remain visible. The inline charts retain their one-minute limit. Each metric and the per-core replay buffer is capped at 512 samples and roughly 15 minutes. A backwards sample timestamp resets the affected history.

Java compilation and JVM checks passed for 31 chart scale and viewport cases, seven pairing parser cases, and 14 discovery parser cases. The SDK build and APK identity checks use the existing signer and package with version code 8. ADB reported no devices and the SDK has no emulator. Fullscreen responsiveness, TalkBack, gestures and upgrade installation still need device verification. Chart snapshots do not query the PC's SQLite history.

Next, add permission-aware local Android telemetry and isolate its buffers from PC sessions, followed by persistent settings and authenticated Black Box history and System Doctor findings.

## UDD Mobile 0.4.0-preview.3 — Launcher icon

The Android launcher uses the desktop logo's lavender monitor and pulse in an adaptive vector icon. The SDK-only build now compiles Android resources before linking the APK. APK inspection verified the launcher resource and both adaptive icon layers. Signature verification confirmed the same signer and package as Preview 2 with version code 9. ADB found no phone or emulator for a launcher check.
