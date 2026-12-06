> **Migration status (2026-11-15):** The active Windows/Linux React + TypeScript + Tauri 2 requirements and contract are in [UNIVERSAL_MIGRATION.md](docs/UNIVERSAL_MIGRATION.md). That accepted specification supersedes Kali-only, GTK/Relm4 and old milestone requirements below. Historical proposals below are retained for measurement semantics and design rationale; they are not claims of implemented features. Actual progress is in [IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md).

# Test Plan and Quality Strategy

## 1. Objectives

Verify metric correctness, UI responsiveness, filesystem safety, permission handling, resource overhead and graceful failure. Tests must establish actual behavior; code presence alone is not evidence.

## 2. Test layers

### Unit tests
- Parse representative `/proc` and `/sys` fixtures.
- CPU percentage and counter-delta calculations.
- Network and disk rate calculations.
- Counter reset, first-sample and zero-duration handling.
- Memory field semantics and unit conversions.
- Status propagation and stale-data rules.
- Settings validation and history-retention logic.

### Integration tests
- Read real system counters on Kali Linux.
- Compare CPU, memory, process and network results with trusted independent tools.
- Test collector behavior when a source is missing or inaccessible.
- Verify one collector's failure does not crash other collectors.
- Verify history database failure does not stop live monitoring.

### Filesystem tests
Use temporary directories and fixtures for:
- Hidden files and nested directories.
- Empty files and sparse files where supported.
- Symlinks and symlink loops.
- Permission-denied directories.
- Disappearing/renamed files.
- Special files.
- Mount-boundary policy where safely testable.
- Cancellation and partial results.
- Very large directory listings and long filenames.
- Apparent versus allocated size.

### Process tests
- Rapidly starting and exiting processes.
- Missing `/proc/<pid>` entries.
- PID identity revalidation logic.
- Permission-denied process details.
- Invalid or truncated process data.
- Process sorting/filtering with changing samples.

### UI acceptance tests
- Application shell appears before expensive collectors complete.
- All sidebar pages navigate correctly.
- Metric values update without layout shifts.
- Search, sorting and selection work.
- Loading, empty, stale, unsupported and error states are understandable.
- Keyboard navigation and focus indicators work.
- Window resizing does not hide essential controls.
- No fake data appears in live mode.
- On the same Wi-Fi, open desktop Devices and confirm remote sharing starts off. Start a session, paste its code into Android, and verify advancing samples and touch inspection. Pause and resume the viewer, then stop desktop sharing and confirm the phone marks the prior reading stale. Try a changed code and a code from a stopped session.
- Confirm Android discovers the active PC. Pair once with the QR code and again separately with a new manual code. Verify that the code cannot enroll a second phone, processing continues after code expiry, and the selected monitoring duration is enforced.
- Remember the PC, restart the Android viewer, then stop and restart PC sharing. Confirm the existing phone reconnects without a new invitation. Repeat after a local address change. Revoke that phone from the desktop and confirm its next read is rejected and a different trusted phone can reconnect.
- In the Android viewer, scroll through CPU, memory, GPU, and storage in order. Check that each card spans the column at standard and large phone widths and at larger font sizes. Verify the first chart window is 15 seconds, grows to one minute, changes the CPU and GPU axis with load, and retains gaps after unavailable samples. Verify steady storage remains flat and touch inspection reports the original value and time.
- Under Android detailed metrics, select two logical CPUs and verify that switching preserves each core’s recent data. Verify network throughput units, battery availability, and temperature availability against the PC’s collectors.
- On a native desktop build, sweep across the live Performance charts after the history fills. Check that the tooltip and axis pointer move without leaving rectangular gaps or stale overlays. Repeat while new samples arrive, after scrolling and resizing, and on GPU, disk activity and network detail charts. Record the WebView, display scaling and hardware used.

### Security tests
- Recursive scans do not follow symlinks by default.
- User input cannot become arbitrary shell execution.
- Permission failures do not trigger automatic elevation.
- Any future helper rejects unapproved operations.
- Sensitive paths/command lines are not unnecessarily logged or persisted.
- Future destructive operations revalidate the target identity.

### Performance tests
Measure on a documented machine and Kali/kernel version:
- Cold startup and warm startup.
- For desktop development startup, restart Vite before measuring. Record time until the app shell renders separately from the Cargo build and the first live sample. Inspect the `/src/styles.css` request if the initial HTML appears but the shell stalls.
- Idle RSS/PSS and CPU after settling.
- Basic monitoring overhead at different sample intervals.
- Process enumeration time at different process counts.
- UI frame responsiveness during scans.
- Memory growth during long sessions.
- Large directory scan throughput, cancellation latency and I/O impact.
- SQLite write/query overhead if persistence is enabled.

Do not define an absolute pass threshold until a baseline is recorded. Then approve target budgets and test against them.

## 3. Reference validation

Use appropriate system tools available on the target environment, such as `top`/`htop`, `free`, `vmstat`, `ps`, `pidstat` if installed, `df`, `du`, `ip`, `ss`, and `/proc` counters. Compare measurements with matching definitions and sampling windows; different tools may legitimately use different accounting conventions.

## 4. Test environment matrix

At minimum:
- Primary Kali Linux desktop installation.
- A Kali Linux VM with limited CPU/RAM.
- A system with missing temperature/GPU sensors.
- A normal unprivileged user.
- A test environment with permission-restricted process data.
- A filesystem with unreadable directories and symlinks.

Record kernel version, desktop environment, hardware, GTK versions and test commands.

## 5. Release gates

Do not release until:
- Build and test commands pass in the documented environment.
- Critical metric calculations have tests and independent validation.
- UI remains responsive during scanning.
- Permission and filesystem safety tests pass.
- No critical/high unresolved security issues remain.
- Resource overhead has been measured and documented.
- Known unsupported features and limitations are disclosed.

