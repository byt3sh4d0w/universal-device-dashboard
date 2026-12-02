> **Migration status (2026-11-15):** The active Windows/Linux React + TypeScript + Tauri 2 requirements and contract are in [UNIVERSAL_MIGRATION.md](docs/UNIVERSAL_MIGRATION.md). That accepted specification supersedes Kali-only, GTK/Relm4 and old milestone requirements below. Historical proposals below are retained for measurement semantics and design rationale; they are not claims of implemented features. Actual progress is in [IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md).

# Product Requirements Document (PRD)
## Kali Linux System Health Dashboard

- **Document status:** Draft for approval
- **Product type:** Native Linux desktop application
- **Primary platform:** Kali Linux (Debian-based Linux)
- **Primary implementation language:** Rust
- **Primary UI stack:** GTK4 + Relm4, with Libadwaita integration where appropriate
- **Product source of truth:** This document defines product intent and scope. Architecture and implementation details are specified in the linked technical documents.

## 1. Problem

Kali Linux users often need several tools and commands to understand system health, inspect processes, explore disk usage, identify resource-heavy activity, and inspect hardware or network state. Basic system monitors may not provide a unified, detailed view that connects resource measurements to the processes, files, services, or devices involved.

The application should present an accessible, coherent desktop interface for real system telemetry while keeping its own resource overhead low.

## 2. Value proposition

A native, lightweight dashboard that combines:
- At-a-glance system health and live resource graphs.
- Task-manager-style process inspection.
- Full accessible filesystem browsing and disk-usage analysis.
- Resource attribution where Linux exposes enough evidence.
- Explicit measurement semantics, permission states and data freshness.
- A polished dark interface inspired by the user-provided dashboard reference image.

The product prioritizes correctness, responsiveness, and transparency over showing unsupported or misleading metrics.

## 3. Target users

### Primary users
- Kali Linux desktop users who want a unified view of system health.
- Developers and technically capable users investigating CPU, memory, storage, network or process behavior.
- System administrators and learners who need to inspect available system telemetry.

### Non-goals
- A full replacement for every specialist Linux diagnostic tool.
- A malware scanner, antivirus, penetration-testing tool, or automated system optimizer.
- A promise that every file has an exact, universally measurable CPU/RAM/network usage value.
- A remote fleet-management or multi-user cloud service.

## 4. Product principles

1. **Real data only:** production UI must not use hardcoded demonstration metrics.
2. **Truthful attribution:** label measured, inferred, estimated, stale, unavailable and permission-restricted data distinctly.
3. **Fast by design:** keep expensive scans off the UI thread and use bounded caches/history.
4. **Least privilege:** run normally as the current user; privileged access is optional and narrowly scoped.
5. **Graceful failure:** one failed collector must not crash the application.
6. **Incremental delivery:** each phase should remain buildable and testable.
7. **No unnecessary features:** defer functionality that does not support the core monitoring use cases.

## 5. Core user journeys

### Journey A: Check system health
1. User launches the application.
2. The window appears promptly with the latest available snapshot or a clear loading state.
3. CPU, memory, disk and network panels populate from real Linux data.
4. User selects a metric to inspect a detailed page and its recent history.
5. If a source is unsupported or unavailable, the UI explains why.

### Journey B: Find a resource-heavy process
1. User opens Processes.
2. The table displays available process records and their measurement timestamps.
3. User sorts or searches by CPU, memory, I/O or process name.
4. User opens a process detail view.
5. The application displays available process metadata, resource deltas, open files and socket information where permissions permit.
6. Any destructive action requires confirmation and is restricted to supported, validated operations.

### Journey C: Inspect a file or directory
1. User opens Files.
2. The application displays a filesystem browser rooted at a safe default location.
3. User navigates directories, including hidden entries where accessible.
4. The UI shows metadata and apparent/allocated size where available.
5. Recursive size analysis runs asynchronously, reports progress, can be cancelled, and handles permission errors and mount boundaries.
6. User can inspect processes holding a file open when that information is available.

### Journey D: Investigate storage usage
1. User opens Storage.
2. The application lists detected filesystems, mount points and capacity.
3. User starts or opens a cached directory-size analysis.
4. The application distinguishes filesystem capacity, file size, allocated space and I/O activity.
5. User can inspect device-level throughput and process-level I/O counters where supported.

### Journey E: Inspect network activity
1. User opens Network.
2. Interface throughput is calculated from counter deltas.
3. User inspects available interfaces and connections.
4. Process-to-socket associations are displayed only when the OS exposes enough information and permissions allow access.

### Journey F: Review unavailable telemetry
1. A collector cannot read a source or hardware sensor.
2. The application records a typed error state.
3. The relevant panel displays “Unavailable”, “Permission required”, “Unsupported” or “Stale” with a concise explanation.
4. Other dashboard sections remain usable.

## 6. User stories

- As a user, I want to see current CPU and memory use so I can quickly understand system load.
- As a user, I want per-core CPU data so I can identify uneven load.
- As a user, I want a searchable process table so I can locate a process.
- As a user, I want to see process CPU, memory and I/O measurements with clear definitions.
- As a user, I want to browse hidden and system files that my account can access.
- As a user, I want to understand which directories occupy disk space.
- As a user, I want to see which processes have a file open where permitted.
- As a user, I want to see network throughput and available process/socket associations.
- As a user, I want unsupported metrics clearly identified rather than shown as zero.
- As a user, I want the dashboard to remain responsive during scans.
- As a user, I want the application to work without running the whole GUI as root.
- As a user, I want to configure sampling and history retention to balance detail and overhead.

## 7. Functional requirements

### FR-01: Overview
- Show CPU utilization, memory/swap, filesystem capacity, and network throughput from real sources.
- Show recent bounded graph history.
- Display data freshness and source/permission status where relevant.
- Never ship hardcoded sample metrics as live data.

### FR-02: Processes
- Enumerate processes visible to the current user and any additional processes accessible through supported permissions.
- Display PID, process name/command where permitted, user, state, CPU, RSS/VMS where available, thread count and process I/O counters where available.
- Support sorting and text filtering.
- Provide a process detail view.
- Protect against PID reuse by revalidating process identity before sensitive actions.
- Process termination is not required for the first MVP unless approved separately; if added, it must require confirmation and safe validation.

### FR-03: Files and directories
- Browse directories and file metadata without following symbolic links by default.
- Show name, path, type, size, timestamps, owner and permissions where available.
- Distinguish apparent size from allocated space.
- Support hidden files.
- Support asynchronous, cancellable directory-size analysis.
- Handle inaccessible files, changing directories, symlinks, mount boundaries and disappearing files.
- Show open-file associations where available; do not claim a file's own CPU usage.

### FR-04: Performance
- Show system and per-core CPU usage, memory, swap and load average.
- Use defined counter deltas and units.
- Add CPU/memory history.
- PSI/pressure metrics may be shown when the kernel exposes them.

### FR-05: Storage
- List filesystems, mount points, capacity, available space and usage.
- Show block-device counters where supported.
- SMART/device health is optional and deferred until supported device APIs and permissions are verified.

### FR-06: Network
- Show interface names, state where available, RX/TX rates and cumulative counters.
- Show socket/connection data only where supported.
- Process-to-socket ownership must be labelled unavailable if permissions or namespace boundaries prevent attribution.

### FR-07: Hardware and sensors
- Show CPU and hardware details available from supported system interfaces.
- Discover sensors dynamically.
- Do not assume GPU, temperature, fan or battery sensors exist.
- Do not display invented sensor values.

### FR-08: Services and applications
- Read systemd service state through supported system interfaces where available.
- Provide read-only inspection in MVP.
- Service start/stop/restart controls are deferred pending explicit approval and security review.
- Installed package inventory is optional and may be deferred.

### FR-09: Settings
- Configure sampling interval within safe bounds.
- Configure history retention.
- Choose whether to enable optional expensive collectors.
- Persist settings locally only where useful.

### FR-10: Diagnostics and errors
- Each collector returns typed success, unavailable, permission-denied, stale or failure information.
- Errors are visible without crashing unrelated sections.
- Logs must not expose unnecessary command lines, secrets or sensitive paths.

## 8. Non-functional requirements

### Performance
- Show the application shell before expensive scans complete.
- Keep filesystem scans and process enumeration off the GTK main thread.
- Bound in-memory history, queues and caches.
- Avoid full-widget-tree rebuilds for each sample.
- Measure cold/warm startup, idle CPU/RAM, active monitoring overhead and scan performance.
- Initial target: approximately one-second basic metric refresh, configurable. This is a target, not a guarantee.
- Initial startup target: usable shell within one second on the selected reference machine where feasible; verify with measurements.

### Reliability
- A collector failure must not crash the application.
- Handle processes and files disappearing between enumeration and inspection.
- Handle unsupported kernels, missing sensors, permission restrictions and read-only filesystems.
- Use cancellation and timeouts for potentially expensive work.

### Accuracy
- Define units and calculation methods.
- Use counter deltas for rates and CPU utilization.
- Distinguish RSS, VMS, shared memory, filesystem cache and system-wide memory.
- Distinguish filesystem capacity, apparent file size, allocated blocks and I/O throughput.
- Display sample timestamps and stale states.
- Do not present inference as direct measurement.

### Security
- No requirement to run the whole application as root.
- Optional privileged operations must use a narrow allowlisted interface and explicit authorization.
- Do not execute arbitrary shell strings assembled from user input.
- Do not follow symlinks during recursive scans by default.
- Validate process identity before any privileged process operation.
- Do not collect or persist sensitive data unnecessarily.

### Maintainability
- Modular Rust crates/modules with clear interfaces.
- Automated tests for calculations and edge cases.
- Document data sources, limitations, permissions and build steps.
- Keep dependencies justified and reviewed.

### Accessibility
- Keyboard-accessible navigation and tables.
- Readable contrast and scalable text.
- Status must not be communicated by color alone.
- Accessible labels for icons and controls.

## 9. Screens

1. **Overview:** summary cards, graphs, top resource consumers, filesystem and sensor summaries.
2. **Processes:** sortable/searchable table and process details.
3. **Files:** file browser, metadata panel and directory analysis.
4. **Performance:** CPU cores, memory composition, swap, load and pressure metrics where available.
5. **Storage:** devices, filesystems, mount points and I/O.
6. **Network:** interfaces, throughput and available connections.
7. **Hardware & Sensors:** discovered hardware and sensor values.
8. **Services:** read-only service status.
9. **Settings:** sampling, retention and optional collector settings.
10. **Diagnostics/About:** version, data-source availability and troubleshooting details.

## 10. Roles and permissions

There are no application accounts or multi-user roles.

- **Current user:** default access; may inspect information permitted by the OS.
- **Authorized privileged operation:** optional, specific operation requiring OS authorization; not a persistent application role.
- **Unavailable access:** shown explicitly without attempting to bypass OS security.

## 11. Data requirements

- Current system snapshot: transient and in memory.
- Process snapshots: transient; history optional and bounded.
- File metadata: read on demand; directory-size results may be cached.
- Network and block-device counters: sampled in memory.
- Sensor readings: sampled only from detected sources.
- Settings: persisted locally.
- Historical metrics: optional SQLite database with retention policy.
- No telemetry is sent to external services by default.

## 12. Integrations

Required:
- Linux `/proc` and `/sys` interfaces.
- Filesystem metadata and capacity APIs.
- Network interface statistics and supported netlink APIs.
- GTK4/Relm4 desktop stack.

Conditional:
- systemd D-Bus for service information.
- sensor interfaces available on the host.
- Polkit or a comparable authorization mechanism only if a privileged helper is approved.
- eBPF or other tracing only as a later, optional capability after compatibility, permissions and overhead testing.

No cloud API, authentication provider, webhook, or AI integration is required.

## 13. Loading, empty and error states

- **Loading:** show the page shell and per-panel progress indicator; don't block navigation.
- **Empty:** explain that no entries, interfaces, sensors or services were found.
- **Permission denied:** state which information is restricted and that the app is still running normally.
- **Unsupported:** explain that the current kernel/hardware/source does not provide the metric.
- **Stale:** show the last successful sample time.
- **Partial failure:** preserve successful panels and show an error only in the affected panel.
- **Cancelled scan:** report cancellation and preserve usable partial results when safe.
- **Filesystem changed:** handle vanished files and mount changes without crashing.
- **Database failure:** continue live monitoring if persistence fails; explain that history cannot be saved.
- **First run:** no fake data; show live collection status and helpful empty states.

## 14. MVP scope

### Included
- Native desktop shell and dark design system.
- Real CPU, memory, swap, load, disk capacity and network interface metrics.
- Bounded live graphs.
- Process enumeration, sorting, filtering and details.
- Filesystem browser with metadata and hidden files.
- Asynchronous directory-size scan with cancellation.
- Hardware/sensor discovery where available.
- Explicit permissions, stale states and collector errors.
- Performance measurement and automated tests.
- Read-only service inspection if practical within the first release.

### Deferred
- Continuous whole-filesystem file-operation tracing.
- eBPF-based attribution.
- Process termination and service modification controls.
- SMART health and advanced device management.
- Persistent long-term history beyond a basic optional implementation.
- Remote monitoring, multi-user accounts, cloud sync, AI explanations and telemetry upload.
- Automated cleanup, optimization or destructive actions.

## 15. Success criteria

The MVP is successful when:
1. It builds and runs on a documented Kali Linux environment.
2. Basic metrics come from actual OS data and are validated against independent tools.
3. The UI remains responsive during process enumeration and directory scanning.
4. Process and filesystem pages handle permission failures and changing resources gracefully.
5. No production metric is hardcoded or fabricated.
6. Idle and active resource overhead are measured and reported.
7. Automated tests cover metric calculations, collector errors, filesystem edge cases and permission boundaries.
8. The application runs without requiring the entire GUI to be root.
9. The visual layout follows DESIGN.md and the supplied reference image.
10. Known limitations are documented rather than hidden.

## 16. Assumptions and decisions requiring approval

### Assumptions
- Kali Linux is the primary supported platform.
- The app is a single-user local desktop utility.
- Rust + GTK4 + Relm4 is the intended stack.
- The UI should resemble the supplied dark dashboard reference.
- Normal user permissions are the default.

### Approval required
- Exact minimum Kali/kernel versions.
- Whether service start/stop and process termination belong in MVP.
- Whether SQLite history is enabled by default.
- Whether optional privileged tracing is permitted in a later release.
- Numerical resource budgets after baseline benchmarks.
- Final application name, icon and license.

