# Platform support and acceptance

Updated during implementation; only executed checks establish a status.

| Platform/capability | Design | Implementation | Build/runtime evidence |
|---|---|---|---|
| Windows local telemetry | Accepted | In progress | Native Windows smoke verified 2026-11-16: advancing samples; seven domains OK; CPU count and physical memory matched CIM |
| Windows Tauri desktop | Accepted | Development launch verified | MSYS2 UCRT64 with GNU Rust built and launched the app on 2026-11-17. The Overview displayed advancing sample times and live CPU, memory, storage, network and process readings. |
| Linux local telemetry | Accepted | In progress | /proc parsers implemented and tested on Windows; no Linux build/runtime available |
| Linux Tauri desktop | Accepted | In progress | No Linux build or runtime claim |
| macOS | Adapter boundary | Unsupported | No macOS build/runtime |
| Android PC viewer | Read-only LAN | APK 0.3.0 built and signed | Earlier pairing-code viewer showed live PC readings on the user's phone. Android QR, multicast, and reconnect acceptance are pending. |
| Black Box and System Doctor | Local desktop | Opt-in recording and four deterministic rules | Windows native recording and desktop checks are recorded in the [foundation ledger](UDD_2.0_FOUNDATION.md). Android history and Linux runtime acceptance are pending. |
| Change Detective | Local desktop | On-demand snapshots and comparisons | Coverage depends on the available local inventory collectors. See the [foundation ledger](UDD_2.0_FOUNDATION.md). |
| Android / Android TV as monitored devices | Future adapter | Unsupported | Native client or agent acceptance is pending. |
| Remote Linux server / Raspberry Pi | Future authenticated agent | Unsupported | No remote transport or pairing |
| Network / IoT devices | Future protocol-specific adapter | Unsupported | No discovery/probe implementation |
| Windows GPU | Capability-gated | Tested on Intel UHD Graphics | Native smoke and the MSYS2 desktop launch showed live utilization and dedicated/shared memory fields on 2026-11-17 |
| Windows resource details | Capability-gated | Native smoke and development launch verified 2026-11-18 | CPU speed and system counts, RAM commit and firmware fields, five Intel GPU engine counters, one disk with active/read/write readings, and local adapter metadata. The running Network view showed live data. |
| Linux GPU | Capability-gated | Unsupported | Explicit status shown |
| Local service and application inventory | Read-only | Windows SCM and uninstall registry, Linux systemd and XDG | Windows native test matched 290 services and 71 application entries against independent OS queries. Linux parser tests passed in the Windows harness. Linux runtime acceptance is pending. |
| Process management | Guarded local operation | Windows confirmation and same-user, same-session termination | Native tests rejected protected targets and an incorrect identity, and ended a disposable child after an exact identity match. Linux termination is pending. |

The local MVP requires a real desktop launch, updating native metrics, successful capability discovery and navigation, meaningful tests, documented errors and responsive UI. A browser rendering test cannot substitute for Tauri IPC verification. The remote definition of done is separate and is listed in [REMOTE_PROTOCOL.md](REMOTE_PROTOCOL.md).

## Independent Windows baseline

PowerShell `Get-CimInstance Win32_OperatingSystem` and `Win32_ComputerSystem` returned Windows 11 Home Single Language 10.0.26300, 12 logical processors and 16,795,312,128 total visible memory bytes. These are cross-check values, not UI fixtures. Free memory, process counts and uptime vary with observation time and must be compared over matching intervals. Sandbox CIM access failed; the authorized read-only execution outside the sandbox succeeded.


Verification update (2026-11-16): Windows native collection has smoke-test evidence; desktop IPC, visual fidelity and long-session behavior remain unverified. See [verification report](PHASE_REPORT_2026-11-16.md).

The 2026-11-17 development launch verified telemetry delivery through Tauri IPC. A production build, full navigation and Linux runtime still require validation.

The hardware update was checked against Windows CIM inventory. The desktop Overview displayed the matching i5-12450H processor model, 8 physical cores, 12 logical processors and x86_64, along with RAM totals and dedicated/shared memory readings for Intel UHD Graphics. Observed GPU utilization changed from 1.8% to 0.3% as the sample time advanced. Other Windows GPU models have not been tested on hardware.
