> **Migration status (2026-11-15):** The active Windows/Linux React + TypeScript + Tauri 2 requirements and contract are in [UNIVERSAL_MIGRATION.md](docs/UNIVERSAL_MIGRATION.md). That accepted specification supersedes Kali-only, GTK/Relm4 and old milestone requirements below. Historical proposals below are retained for measurement semantics and design rationale; they are not claims of implemented features. Actual progress is in [IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md).

# Implementation Plan
## Kali Linux System Health Dashboard

This plan is documentation-first and does not imply that application code has been written.

## Phase 0 — Requirements and environment confirmation

**Goal:** Approve product scope and establish a repeatable target environment.

Tasks:
- Review PRD.md, DESIGN.md, ARCHITECTURE.md, DATA_SOURCES.md and SECURITY_MODEL.md.
- Confirm minimum supported Kali/kernel version.
- Record hardware, desktop environment, GTK version and Rust toolchain.
- Decide whether SQLite history is enabled in MVP.
- Decide whether process termination/service modification remain out of MVP.

Likely files: PRD.md, ARCHITECTURE.md, docs/DATA_SOURCES.md.

Tests: verify required packages and toolchain are available; record baseline system-monitor readings.

Completion: assumptions and approval-required decisions are resolved or explicitly tracked.

## Phase 1 — Repository and build foundation

**Goal:** Create a minimal runnable native Rust/GTK application.

Tasks:
- Initialize Cargo project and dependency lockfile.
- Add minimal GTK4/Relm4 application shell.
- Add module boundaries and configuration defaults.
- Set up formatting, linting and test commands.
- Add application metadata and basic build instructions.

Likely files: Cargo.toml, Cargo.lock, src/main.rs, src/app.rs, README.md, scripts/.

Dependencies: Phase 0.

Tests: build, launch, close cleanly, cargo fmt, clippy and unit test baseline.

Completion: app launches on target Kali without fake production metrics.

## Phase 2 — Design system and navigation shell

**Goal:** Match the reference image's visual structure.

Tasks:
- Implement dark surfaces, typography, spacing and accent tokens.
- Add sidebar and page navigation.
- Create reusable metric card, chart panel, table and status components.
- Add loading, empty, error and unsupported states.
- Ensure keyboard navigation and resize behavior.

Likely files: src/ui/shell.rs, sidebar.rs, shared components, theme assets, DESIGN.md.

Tests: navigation, resize, keyboard/focus, visual acceptance.

Completion: all planned pages have stable layouts, even if data collectors are not all implemented.

## Phase 3 — Core system metrics

**Goal:** Display actual CPU, memory, swap, load, disk capacity and network data.

Tasks:
- Implement CPU and memory collectors.
- Implement filesystem capacity and network interface counters.
- Add typed snapshots and status metadata.
- Implement delta calculations and bounded graph history.
- Add collector coordinator and non-blocking UI updates.

Likely files: src/collectors/, src/metrics/, src/models/, src/ui/overview.rs, src/ui/performance.rs.

Tests: fixture parsing, delta edge cases, comparison with independent tools, first-sample behavior and missing sources.

Completion: overview is connected to real telemetry and handles unsupported sources correctly.

## Phase 4 — Process manager

**Goal:** Implement useful Task Manager-style process inspection.

Tasks:
- Enumerate processes and available metadata.
- Calculate process CPU deltas and show memory/I/O fields with clear semantics.
- Add sorting, filtering and process detail view.
- Handle disappearing processes and PID reuse.
- Add open descriptor inspection where accessible.

Likely files: src/collectors/processes.rs, src/ui/processes.rs, src/attribution/.

Tests: process races, permissions, sorting, filter, identity checks and counter validation.

Completion: users can find and inspect processes without UI freezes.

## Phase 5 — Filesystem explorer and directory usage

**Goal:** Provide safe file inspection and disk-usage analysis.

Tasks:
- Add directory navigation, hidden files and metadata.
- Distinguish apparent and allocated size.
- Implement cancellable recursive size scans.
- Apply symlink and mount-boundary policies.
- Show partial results and permission errors.
- Add safe process/open-file associations where available.

Likely files: src/collectors/filesystem.rs, src/ui/files.rs, docs/DATA_SOURCES.md, docs/SECURITY_MODEL.md.

Tests: symlink loops, inaccessible paths, large directories, cancellation, disappearing files and special files.

Completion: filesystem exploration is real, safe and responsive.

## Phase 6 — Storage and network detail

**Goal:** Add device and interface drill-down.

Tasks:
- Map mounted filesystems to available devices.
- Show block-device counters and calculate rates.
- Add interface detail and connection inspection where supported.
- Correlate sockets to processes only when evidence is available.
- Display unsupported/permission states.

Likely files: src/collectors/storage.rs, network.rs, src/ui/storage.rs, network.rs, attribution/.

Tests: interface changes, counter resets, device mapping, permission failures and attribution limitations.

Completion: device/interface details are accurate and clearly scoped.

## Phase 7 — Sensors, hardware and services

**Goal:** Show supported hardware and read-only service state.

Tasks:
- Discover sensors dynamically.
- Read available CPU/GPU/battery details.
- Integrate systemd D-Bus only when available.
- Add read-only service list and detail view.
- Handle systems without sensors or systemd.

Likely files: src/collectors/sensors.rs, services.rs, relevant UI modules.

Tests: no-sensor environment, missing systemd, unavailable GPU data and malformed values.

Completion: pages reflect actual host capabilities without placeholders that imply unsupported readings.

## Phase 8 — Optional history and settings

**Goal:** Add controlled persistence if approved.

Tasks:
- Add SQLite schema and migrations.
- Store selected aggregate samples and validated settings.
- Add retention and bounded writes.
- Keep database work off the UI thread.
- Continue live monitoring if persistence fails.

Likely files: DATABASE.md, src/history/, src/config.rs, settings UI.

Tests: migration, retention, corrupt/unavailable DB, transaction failure and write overhead.

Completion: history is optional, bounded and does not compromise live monitoring.

## Phase 9 — Advanced attribution evaluation

**Goal:** Determine which additional file-level/process-level relationships are feasible.

Tasks:
- Review gaps in standard counters and open-file inspection.
- Benchmark optional tracing approaches against the target kernel.
- Document privileges, kernel support, event loss, overhead and packaging implications.
- Prototype only the smallest justified capability.
- Obtain approval before adding a privileged helper or eBPF dependency.

Likely files: docs/DATA_SOURCES.md, docs/SECURITY_MODEL.md, API.md and a future attribution module.

Tests: accuracy, dropped-event behavior, privilege boundaries, CPU/RAM overhead and graceful unsupported behavior.

Completion: a documented decision to implement, defer or reject advanced tracing based on evidence.

## Phase 10 — Hardening, packaging and release

**Goal:** Establish release quality.

Tasks:
- Run complete test plan.
- Profile cold/warm startup, idle CPU/RAM and active monitoring.
- Audit dependencies and security boundaries.
- Verify app behavior as a normal user.
- Package for Kali/Debian and document installation/uninstallation.
- Record limitations and supported environment.

Likely files: packaging/, scripts/, README.md, docs/TEST_PLAN.md.

Tests: full suite, manual acceptance, packaging install/uninstall, stress and long-session checks.

Completion: release gates in TEST_PLAN.md pass and the known limitations are published.

## Recommended first task

Complete Phase 0 by confirming the target Kali environment and approving the unresolved decisions, then implement Phase 1: a minimal runnable Rust + GTK4/Relm4 desktop shell. Do not begin advanced file tracing before core metrics, measurement definitions and performance baselines are established.

