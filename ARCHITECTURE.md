> **Migration status (2026-11-15):** The active Windows/Linux React + TypeScript + Tauri 2 requirements and contract are in [UNIVERSAL_MIGRATION.md](docs/UNIVERSAL_MIGRATION.md). That accepted specification supersedes Kali-only, GTK/Relm4 and old milestone requirements below. Historical proposals below are retained for measurement semantics and design rationale; they are not claims of implemented features. Actual progress is in [IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md).

# Software Architecture
## Kali Linux System Health Dashboard

- **Status:** Proposed architecture
- **Primary platform:** Kali Linux
- **Primary language:** Rust
- **Architecture style:** Modular monolithic desktop application with independent collectors; no network backend required for MVP.

## 1. Architecture goals

- Accurate, low-overhead system monitoring.
- UI remains responsive during collection and filesystem scans.
- Clear separation between UI, telemetry sources, calculations, persistence and optional privileged operations.
- Graceful degradation when a data source is missing or inaccessible.
- Small, auditable security boundary.
- Easy unit and integration testing.

## 2. Technology stack

### Required
- Rust stable toolchain.
- Cargo workspace or a single crate with modules initially; do not split into multiple crates until boundaries justify it.
- GTK4 for native widgets.
- Relm4 for component/state architecture.
- GTK CSS for the custom visual system.
- Linux OS interfaces: `/proc`, `/sys`, filesystem metadata/statistics, supported netlink and D-Bus interfaces.
- `cargo fmt`, `cargo clippy`, Rust unit/integration tests.

### Conditional
- Libadwaita: use where its behavior and theme integration fit; avoid fighting it with excessive custom overrides.
- Tokio: use only if async I/O requirements justify it; GTK main-loop integration must be designed carefully. Do not introduce multiple competing runtimes.
- SQLite: use for optional persistent history and preferences only where useful.
- Polkit and a narrowly scoped helper: only if approved privileged features require them.
- eBPF/libbpf or another tracing mechanism: future optional feature after kernel support, packaging, privilege, overhead and safety review.

### Dependency policy
Select crate versions after checking the target Kali repositories and current crate compatibility. Avoid adding a crate for a small operation that can be handled safely with standard library or an existing dependency. Pin/lock dependency versions for reproducible builds and review license/security status.

## 3. High-level components

1. **Desktop shell:** window, sidebar, navigation, global status.
2. **UI components:** metric cards, charts, tables, detail panels and status states.
3. **Collector coordinator:** schedules collectors, controls sampling, tracks freshness and cancels work.
4. **System collectors:** CPU, memory, processes, filesystem, storage, network, sensors and services.
5. **Metric calculators:** counter deltas, rates, CPU utilization and derived values with explicit units.
6. **Attribution engine:** correlates processes, file descriptors, I/O counters, sockets and services where data permits.
7. **Cache/history manager:** bounded in-memory samples and optional SQLite persistence.
8. **Permission capability manager:** reports access limitations and gates approved privileged operations.
9. **Diagnostics/logging:** structured, privacy-conscious internal logs.
10. **Optional privileged helper:** isolated, narrow allowlisted operations; not part of the initial MVP unless approved.

## 4. Data flow

1. A collector is scheduled by the coordinator.
2. It reads a documented OS source and returns a typed result with timestamp, units and source status.
3. Metric calculators compare samples where rate/delta calculations are needed.
4. Results are normalized into typed snapshots.
5. The coordinator updates bounded caches and optionally persists selected history.
6. UI components receive changed snapshots and update only affected widgets.
7. Errors are delivered as typed states and do not terminate unrelated collectors.

The UI must not perform recursive filesystem scans or blocking OS reads directly in event handlers.

## 5. Folder structure

```text
kali-linux-system-health-dashboard/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── PRD.md
├── DESIGN.md
├── ARCHITECTURE.md
├── DATABASE.md
├── API.md
├── AGENTS.md
├── IMPLEMENTATION_PLAN.md
├── PROMPTS.md
├── docs/
│   ├── DATA_SOURCES.md
│   ├── SECURITY_MODEL.md
│   └── TEST_PLAN.md
├── src/
│   ├── main.rs
│   ├── app.rs
│   ├── config.rs
│   ├── errors.rs
│   ├── models/
│   │   ├── mod.rs
│   │   └── snapshot.rs
│   ├── collectors/
│   │   ├── mod.rs
│   │   ├── cpu.rs
│   │   ├── memory.rs
│   │   ├── processes.rs
│   │   ├── filesystem.rs
│   │   ├── storage.rs
│   │   ├── network.rs
│   │   ├── sensors.rs
│   │   └── services.rs
│   ├── metrics/
│   │   ├── mod.rs
│   │   └── calculations.rs
│   ├── attribution/
│   │   ├── mod.rs
│   │   └── correlations.rs
│   ├── history/
│   │   ├── mod.rs
│   │   └── store.rs
│   ├── permissions/
│   │   ├── mod.rs
│   │   └── capabilities.rs
│   └── ui/
│       ├── mod.rs
│       ├── shell.rs
│       ├── sidebar.rs
│       ├── overview.rs
│       ├── processes.rs
│       ├── files.rs
│       ├── performance.rs
│       ├── storage.rs
│       ├── network.rs
│       ├── sensors.rs
│       ├── services.rs
│       └── settings.rs
├── tests/
│   ├── integration/
│   └── fixtures/
├── packaging/
│   └── debian/
└── scripts/
```

This is the target structure, not a requirement to create every empty module on day one. Create modules when their implementation phase begins.

## 6. Threading and responsiveness

- GTK widgets are accessed on the GTK main thread.
- OS sampling and filesystem scans run in worker tasks/threads.
- Workers communicate through channels or Relm4-supported messaging.
- Use bounded channels or coalescing updates so a slow UI cannot accumulate unbounded snapshots.
- Prefer latest-value updates for rapidly changing metrics; do not queue every obsolete sample.
- Directory scans must be cancellable and yield progress.
- Use timeouts for potentially blocking integrations.
- Avoid busy loops and unnecessary high-frequency polling.
- Revalidate process identity and file metadata when acting on stale references.

## 7. Database interaction

- Live monitoring works without a database.
- SQLite is optional for settings and historical samples.
- Keep database work off the GTK main thread.
- Use transactions and migrations for schema changes.
- Apply retention limits and bounded write frequency.
- If the database fails, preserve live monitoring and report that history is unavailable.
- See DATABASE.md.

## 8. Internal API architecture

This is an in-process application, not a client/server product. Define typed Rust interfaces between collectors, coordinator, history and UI. Do not introduce an HTTP server or REST API for the MVP.

An optional privileged helper may communicate over a local, permission-protected IPC channel with a strict allowlist. Its protocol is specified in API.md.

## 9. Authentication and authorization

- No user signup, password, cloud identity or application accounts.
- The current Linux user's OS identity is the default authority.
- Check filesystem and process access using OS permissions.
- Do not elevate the full GUI.
- Any approved privileged helper must validate every request independently and expose only named operations.
- Do not use client/UI state as authorization.
- See SECURITY_MODEL.md.

## 10. External services

None required for MVP. No telemetry uploads, analytics service, cloud API, AI provider or webhook is part of the baseline architecture.

systemd D-Bus, sensor interfaces and kernel APIs are local OS integrations, not remote services.

## 11. Environment and configuration

- No secrets are required for the MVP.
- Use application settings for sample intervals, history retention and optional collector toggles.
- Validate all values and enforce safe minimum/maximum intervals.
- Avoid a `.env` file unless a future integration genuinely requires environment-based configuration.
- Do not hardcode host paths as assumptions; discover mounts and runtime paths from the system.
- Support command-line diagnostic flags only when justified and documented.

## 12. Error handling

Use typed error categories such as:
- PermissionDenied
- Unsupported
- NotFoundOrDisappeared
- ParseError
- TimedOut
- Cancelled
- Stale
- IoError
- PersistenceUnavailable
- InternalError

Errors must carry enough context for diagnosis without exposing unnecessary sensitive data. A failed collector is isolated; retries use bounded backoff and must not create a tight loop.

## 13. Security boundaries

- Default to unprivileged execution.
- Avoid shelling out where a safe library/API is available.
- If subprocess execution is needed, use fixed executables and argument arrays, never shell-concatenated user input.
- Do not follow symlinks during recursive scans by default.
- Enforce mount-boundary policy and cancellation.
- Keep privileged helper operations narrow and auditable.
- Do not log secrets or unnecessarily persist command lines and sensitive paths.
- See SECURITY_MODEL.md.

## 14. Testing

- Unit tests for parsing and metric calculations.
- Fixture-driven tests for `/proc` and `/sys` parsing.
- Integration tests against actual Linux sources.
- Filesystem tests using temporary directories, symlinks, permission-denied cases and disappearing files.
- UI tests or manual acceptance checks for navigation, state and accessibility.
- Performance tests for startup, idle footprint, sampling overhead and directory scanning.
- Security tests for privilege boundaries and unsafe path/process handling.
- See TEST_PLAN.md.

## 15. Deployment

- Build and test on a documented Kali Linux environment.
- Use Cargo.lock and reproducible build instructions.
- Package as a Debian package after the application is stable.
- Do not require root to launch the GUI.
- If an optional helper is later approved, package and authorize it separately.
- Document minimum supported Kali/kernel versions once tested.

## 16. MVP versus future scalability

### MVP
Single local desktop process, modular modules, local OS interfaces, bounded in-memory history and optional simple SQLite persistence.

### Future only if justified
Separate helper process, advanced tracing, long-term historical analytics, export tools and additional device-specific integrations. No microservices, cloud infrastructure or remote API is warranted.

