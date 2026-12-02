# Architecture Decision Log

Record decisions that materially affect scope, dependencies, security or performance.

## ADR-006: Use Tauri 2 and capability-based Windows/Linux adapters
- **Status:** accepted, 2026-11-15; supersedes ADR-001's Kali-only scope and ADR-003.
- **Context:** The owner explicitly requests two priority desktop platforms and React/TypeScript/Tauri. This changes a framework boundary and build requirements, so an ADR is warranted.
- **Decision:** React/Vite/Tailwind/ECharts renders snapshots collected in Rust and fetched through restricted Tauri commands. No local HTTP metrics server. See [the migration specification](UNIVERSAL_MIGRATION.md).
- **Alternatives considered:** Keep GTK/Relm4 for its Linux native widgets; rejected because it does not meet the approved UI stack. Use browser/server architecture for browser accessibility; rejected because local IPC is sufficient and avoids a listener.
- **Consequences:** Native Windows/Linux collection can share normalization. WebView2/MSVC and WebKitGTK prerequisites must be tested. Missing toolchains or source failures are early failure signals, not permission to claim platform support.
- **Non-goals:** No privileged helper, remote management, or destructive process actions in the first foundation. SQLite remains optional and unimplemented until useful.

Earlier decisions below are retained as historical rationale; conflicting parts are superseded by ADR-006.

## ADR-001: Native desktop application
- **Status:** Accepted
- **Decision:** Build a native Kali Linux desktop app rather than a browser dashboard.
- **Reason:** Matches the product requirement and reference UI.

## ADR-002: Rust as primary language
- **Status:** Accepted
- **Decision:** Use Rust for collectors and application logic.
- **Reason:** Native compilation, memory safety and control over resource behavior.
- **Caveat:** Performance must still be measured; language alone does not guarantee low overhead.

## ADR-003: GTK4 + Relm4
- **Status:** Proposed
- **Decision:** Use GTK4 with Relm4 for the native GUI.
- **Approval:** Verify package/crate compatibility on target Kali environment before locking versions.

## ADR-004: No web backend in MVP
- **Status:** Accepted
- **Decision:** Use in-process typed interfaces; no REST server.
- **Reason:** A single-user local desktop app does not need network service architecture.

## ADR-005: Optional SQLite history
- **Status:** Pending approval
- **Decision:** Live metrics remain in memory; persistent history is optional.
- **Open question:** Enable persistent history in MVP or defer it?
