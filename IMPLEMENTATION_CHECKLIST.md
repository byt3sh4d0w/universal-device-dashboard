# Universal Device Dashboard implementation checklist

UDD 2.0 foundation work, new verification evidence, and its continuation order are tracked in the [2.0 foundation ledger](docs/UDD_2.0_FOUNDATION.md).

## December 3, 2026 continuation

- [x] Optimized Windows window rendered advancing CPU, memory, GPU, storage and network readings. Previous window closure remains undetermined.
- [x] Rebuilt Windows EXE opened Performance, Processes and Settings, reflowed when maximized and restored, and exited with code 0 through the normal Close control.
- [~] Windows acceptance and performance. Short whole-process-tree sample recorded. Controlled workload and remaining interaction checks are pending.
- [x] Black Box storage v1. Integration tests verified database creation, durable reopen, schema-version rejection, atomic batches, explicit availability and gap states, session queries and bounded sample pruning.
- [x] Windows read-only Services and Applications collectors matched independent OS inventory counts. The optimized desktop reported both capabilities and displayed application rows.
- [x] Windows termination backend verified on a disposable child, including rejection of an incorrect identity and protected targets.
- [~] Windows native confirmation UI and Linux inventory runtime verification pending.
- [x] Android monitoring pilot artifacts built. Windows TLS loopback verified transmission and rejected unauthorized clients.
- [x] Windows in-app pairing controls, signed Android Viewer 0.2.0, and four Rust pairing tests verified on December 5.
- [!] Linux build and runtime checks require a Linux host with a graphical session. Parser tests passed on Windows.

## December 6, 2026 local investigation

- [x] Eight native Black Box metric series persisted and reopened after shutdown on Windows. Existing samples survived migration.
- [~] Black Box retention, timeline, bookmarks and export. Android history access remains open.
- [~] System Doctor has four recorded-telemetry rules. Swap, pressure, process, battery and baseline diagnostics remain open.
- [~] Manual Change Detective snapshots, comparison timeline and navigation from recorded Doctor findings. Automatic captures and startup/update inventory remain open.
- [!] Android Viewer 0.3.0 discovery, QR and reconnect need acceptance with a connected phone on Wi-Fi.

## Initial migration

Updated 2026-11-16. Owner: root; original workers backend_high and frontend_high owned separate Rust/frontend modules. Status: [ ] pending, [~] in progress, [x] verified, [!] blocked, [-] not applicable.

- [x] Phase 0 repository/docs/prompts/reference audit and original-document backup; docs/PHASE_0_AUDIT.md.
- [x] Frontend: 13 tests, strict TypeScript and production Vite build; src/, tests/frontend/.
- [x] Rust core: formatting, check, clippy with warnings denied, nine unit tests and one integration test; src-tauri/src/, src-tauri/tests/.
- [x] Windows native smoke: advancing samples, seven domains OK, CPU count and total physical memory matched independent CIM; src-tauri/examples/smoke.rs.
- [x] Three IPC/CSP static regression tests; tests/security-config.test.mjs. Runtime enforcement unverified.
- [~] Phase 1 documentation aligned; historical specifications superseded and current limitations recorded.
- [x] Phase 2 Windows development build and launch via MSYS2 UCRT64. Live Windows samples advanced in the Tauri webview on 2026-11-17.
- [~] Phase 3 shell, charts, navigation and states implemented with component tests; desktop interactions and visual fidelity unverified.
- [~] Phase 4 Windows collectors smoke verified; Linux parser tests pass on Windows, Linux build/runtime pending.
- [~] Phase 5 local registry/capabilities implemented and contract tested; desktop selection/IPC pending.
- [~] Phase 6 bounded session history, alerts/settings implemented with frontend tests; desktop runtime pending.
- [x] Windows processor identity, RAM totals and Intel UHD Graphics live readings verified in the native smoke and MSYS2 desktop launch. Frontend regression covers adapter name, real zero utilization and missing memory readings. Passed 14 frontend tests, 12 Rust tests and three security configuration tests.
- [ ] Linux GPU and Linux process termination explicitly unsupported.
- [~] Phase 7 debug collector timings observed; UI overhead, memory footprint and long-session profiling pending.
- [~] Phase 8 passive security review and configuration tests completed; runtime IPC enforcement pending.
- [~] Phase 9 core/frontend gates and Windows development launch pass. Production build and full desktop acceptance are pending.
- [!] Linux build/runtime and packaging: no Linux environment available.
- [~] Remote pairing and encrypted telemetry verified in Windows Rust tests. Physical Android reconnect and end-to-end acceptance are pending.
- [ ] macOS/Android/other-device implementation and platform verification.

Skills applied: awesome-architecture-audit, awesome-design-doc, codex-spawn, react-best-practices, awesome-security-audit, awesome-code-review, awesome-bug-fix, Gravitas. Dependency graph: docs/UNIVERSAL_MIGRATION.md. Evidence: docs/PHASE_REPORT_2026-11-16.md. No whole-phase completion is inferred from source presence.
