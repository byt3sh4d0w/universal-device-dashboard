> **Migration status (2026-11-15):** The active Windows/Linux React + TypeScript + Tauri 2 requirements and contract are in [UNIVERSAL_MIGRATION.md](docs/UNIVERSAL_MIGRATION.md). That accepted specification supersedes Kali-only, GTK/Relm4 and old milestone requirements below. Historical proposals below are retained for measurement semantics and design rationale; they are not claims of implemented features. Actual progress is in [IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md).

# Internal API and Integration Contract

## 1. Scope

The application is a local native desktop program. The MVP does not expose HTTP endpoints, a REST server, cloud API, webhooks or external service integrations.

“API” in this document means typed internal interfaces between UI, collectors, metrics, attribution, history and permissions, plus a possible future local IPC protocol for a privileged helper.

### Local inventory and process commands

| Command | Input | Result |
| --- | --- | --- |
| `list_inventory` | `kind` is `services` or `applications` | `Metric<InventoryEntry[]>` with `id`, `name`, nullable `detail` and nullable `state`. Runs on demand off the UI thread. |
| `request_process_end` | `pid` and `startTime` from a fresh local snapshot | Windows confirms in a native dialog. `true` means Windows accepted the termination request, `false` means the user cancelled, and an error describes an unavailable or denied action. |
| `remote_sharing` | None | An optional active session and, when inactive, a suggested private IPv4 address. Session data includes the code, bound address, expiration and latest authenticated read time. |
| `start_remote_sharing` | `address`, this PC’s private IPv4 address, and `durationMinutes` (30, 60, 120 or 480) | Starts read-only monitoring and returns session status and its initial invitation if there is room for another trusted phone. |
| `create_remote_invitation` | None | Replaces the current invitation with a single-use code expiring in up to five minutes. |
| `revoke_remote_viewer` | `id`, the trusted-phone ID returned by the backend | Removes the phone’s authorization and closes the current socket. |
| `stop_remote_sharing` | None | Clears the invitation and stops monitoring. Trusted devices remain enrolled. |

## 2. Internal interfaces

Define Rust traits/types around these responsibilities:

### Collector
Purpose: collect one domain of system information.

Input:
- Collection request with timestamp/deadline and optional cancellation token.

Output:
- Typed domain snapshot.
- Collection timestamp and duration.
- Source status and structured errors.

Required behavior:
- No GTK widget access.
- No blocking work on the UI thread.
- No fabricated default values when a source is unavailable.
- Bounded work and safe cancellation where practical.

### Collector coordinator
Purpose:
- Schedule sampling.
- Enforce sampling limits.
- Coalesce or drop obsolete live updates.
- Track last successful sample and error state.
- Deliver changed snapshots to UI components.

### Metric calculator
Purpose:
- Calculate CPU percentages, network rates and I/O rates from consecutive samples.
- Validate elapsed time and counter monotonicity.
- Return “not yet available” for first samples or invalid deltas.

### Attribution service
Purpose:
- Correlate process records, descriptors, I/O counters, socket information and service membership.
- Attach evidence type, observation interval and limitations to associations.
- Never claim exact attribution without supporting data.

### History store
Purpose:
- Optionally persist selected aggregate metrics.
- Provide time-range queries.
- Apply retention.
- Fail independently of live collection.

### Capability provider
Purpose:
- Report whether a data source or operation is available and why.
- Distinguish permission denied, unsupported, missing source and transient failure.

## 3. Snapshot contract

Each domain snapshot should include:
- Observation timestamp.
- Collector/source identity.
- Domain data.
- Status: valid, partial, stale, unavailable, permission denied, unsupported, cancelled or failed.
- Optional error details safe for display/logging.

Numeric measurements include explicit units and defined semantics. Rate metrics include the sampling interval or enough metadata to derive it.

## 4. Optional privileged-helper protocol

Not required for MVP. If later approved:
- Use a local OS-protected IPC transport with peer identity checks.
- Define versioned request/response messages.
- Allow only named operations with typed parameters.
- Validate requests independently in the helper.
- Return structured success/error results.
- Apply timeouts and output limits.
- Do not provide a generic command-execution method.
- Do not accept arbitrary executable names or shell fragments.
- Require explicit OS authorization for operations covered by the chosen authorization mechanism.

## 5. Authentication and authorization

No application login or token is required. OS user identity and filesystem/process permissions are authoritative. A privileged helper, if introduced, must authorize each supported operation independently. UI visibility is not an authorization boundary.

## 6. Validation and error conventions

Use stable error categories:
- `permission_denied`
- `unsupported`
- `not_found_or_disappeared`
- `invalid_data`
- `timed_out`
- `cancelled`
- `stale`
- `io_error`
- `persistence_unavailable`
- `internal_error`

Include a safe human-readable message and relevant source/domain. Avoid exposing sensitive paths or full command lines in logs by default.

## 7. Filtering and pagination

- Process and file tables should filter/sort in memory or via incremental data models.
- Large directory listings should be streamed or paged in the UI rather than materialized without bounds.
- Use stable identities where available; do not assume PIDs or filenames remain stable.
- Keep sort/filter operations responsive.

## 8. External integrations

Required integrations are local OS APIs: `/proc`, `/sys`, filesystem APIs, supported netlink interfaces and GTK. systemd D-Bus and sensor sources are conditional. No external web API, webhook, API key, or environment secret is required.

## 9. Rate limiting and resource bounds

No HTTP rate limiter is needed. Apply:
- Sampling interval minimums.
- Per-collector timeouts where feasible.
- Bounded queues and history.
- Scan concurrency limits.
- Cancellation.
- Backoff for repeatedly failing collectors.
- Optional expensive collection only on demand or when explicitly enabled.

## 10. Privacy and failure handling

- The local dashboard works offline. The opt-in Android viewer has its own limited read-only contract in [REMOTE_PROTOCOL.md](docs/REMOTE_PROTOCOL.md).
- Do not persist detailed process/file/network information by default.
- If history fails, live collection continues.
- If one collector fails, other panels remain available.
- Missing values are represented as missing/status-bearing values, never silently coerced to zero.

## 11. Local investigation commands

The main desktop window can call `black_box_status`, `black_box_configure`, `black_box_sessions`, `black_box_read`, `black_box_bookmark` and `black_box_diagnose`. Recording, reads and comparisons run through the recorder worker. Reads select a session, metric and time range in UTC epoch milliseconds and report when the row limit truncated the result. Doctor uses the same recording and returns the observations and thresholds behind each finding.

`capture_system_change` collects a manual local inventory snapshot on a blocking worker. `list_system_changes` returns snapshot metadata, and `compare_system_changes` returns bounded differences across two snapshots. A category requires comparable observations in both captures before reporting additions or removals. Android pairing grants access to the live aggregate feed only.

