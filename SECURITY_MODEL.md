> **Migration status (2026-11-15):** The active Windows/Linux React + TypeScript + Tauri 2 requirements and contract are in [UNIVERSAL_MIGRATION.md](docs/UNIVERSAL_MIGRATION.md). That accepted specification supersedes Kali-only, GTK/Relm4 and old milestone requirements below. Historical proposals below are retained for measurement semantics and design rationale; they are not claims of implemented features. Actual progress is in [IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md).

## Active Tauri boundary

The local main window can read telemetry and inventories, set the bounded sampling interval, request native process confirmation, and control Android sharing. The Tauri manifest and capability explicitly list the individual commands. See [internal API](API.md).

Desktop remote sharing is off at startup. The local window starts or stops monitoring on a selected private IPv4 address for a configurable duration. The viewer pins the PC’s TLS certificate before transmitting a one-use invitation or monitoring credential. The listener serves aggregate telemetry. The separate standalone pilot uses manually enrolled client certificates. See [Android viewer setup](docs/ANDROID_VIEWER.md) and [remote protocol](docs/REMOTE_PROTOCOL.md).

Inventory accepts only a fixed selector. On Windows the process command checks a fresh local snapshot, opens the candidate under current OS permissions, checks owner, session and protected-process status, then asks for confirmation in a Windows dialog with Cancel selected by default. The backend reopens the process, checks its precise creation timestamp and uses the checked process handle to issue termination. Logs record the action outcome without the process name or PID.

Production CSP permits bundled scripts and IPC connections only. Inline styles remain enabled for chart layout; script evaluation and external script sources are not enabled. Development Vite is bound to loopback; its HTTP/HMR access is development-only and is not a metrics server. Native OS reads execute as the current user. Snapshot data is untrusted display text and must pass through React escaping; charts receive numeric series only.

Network Details can display local interface IP addresses using the existing snapshot command. The app neither persists those addresses nor sends them off the device. The Windows WLAN query reads signal only and does not request location permission for SSIDs.

Threat register:

| Boundary | Threat | Mitigation / remaining verification |
|---|---|---|
| OS metadata to webview | Process/interface names contain markup | React text rendering; no innerHTML; verify rendered malicious-name fixtures |
| Webview to commands | Compromised UI requests broad native access | Explicit local command allowlist, bounded selectors, no shell or user-supplied path, and native confirmation for process termination |
| Collector to snapshot cache | Slow UI accumulates samples | Single latest Arc snapshot; bounded frontend chart/alert history |
| Webview to network | Leaked local telemetry | Production connect-src restricted to IPC. The Rust sharing command requires an explicit local start. |
| Process snapshot to action | PID reuse targets another process | No action implemented; future action must revalidate with stronger platform identity |
| Dependency/build system | Package compromise or missing prerequisites | Lockfiles and limited dependencies; transitive advisory checks and real builds required |

Invitations exist only in memory. Windows Credential Manager and Linux Secret Service protect the host identity and credential digests. Android encrypts its saved credential using an Android Keystore key. Revocation deletes a viewer’s authorization and closes the current socket. DNS-SD advertisements contain only an endpoint and a certificate fingerprint prefix. Static configuration tests cover the desktop command allowlist. Runtime evidence is tracked in [platform support](docs/PLATFORM_SUPPORT.md).

# Security Model

## 1. Security goals

- Operate as the current user by default.
- Never require the whole GUI to run as root.
- Display only information that the current user or an explicitly authorized capability can access.
- Keep privileged functionality small, optional and auditable.
- Protect filesystem traversal and process operations against races and unsafe targets.
- Avoid unnecessary collection or persistence of sensitive information.

## 2. Threat model

Consider:
- Malicious or unusual filenames.
- Symlink loops and path traversal.
- Files disappearing or changing between enumeration and inspection.
- PID reuse between process selection and action.
- Untrusted process command-line strings and service names.
- Malformed kernel/source data.
- Resource exhaustion caused by huge directories or high-frequency polling.
- Compromised UI attempting to request unauthorized privileged operations.
- Accidental disclosure through logs or stored history.

The app is a local system utility, not a sandbox or security boundary for hostile root-level software.

## 3. Default permissions

- Launch and render UI as the normal user.
- Read `/proc`, `/sys`, filesystem metadata and network information only where permitted.
- Show permission-denied states without repeated aggressive retries.
- Do not automatically invoke `sudo`.
- Do not prompt for elevation merely to make the overview appear complete.

## 4. Privileged operations

No privileged helper is required for the initial MVP. If a later approved feature requires one:
- Use an OS-supported authorization mechanism such as Polkit where appropriate.
- Define a narrow allowlist of named operations.
- Validate every argument in the helper, not just in the UI.
- Do not accept arbitrary shell commands, executable paths or unrestricted filesystem paths.
- Apply timeouts, bounded output and cancellation.
- Log security-relevant outcomes without storing sensitive payloads.
- Keep the helper separate from the UI process.
- Document installation, authorization policy and removal.
- Conduct a security review before enabling it by default.

## 5. Filesystem safety

- Do not follow symlinks by default during recursive scans.
- Use file-descriptor-relative operations where practical to reduce path races.
- Identify entries by device/inode where useful, but revalidate before acting.
- Make scans cancellable and bounded by user-selected scope.
- Handle mount points according to an explicit “cross filesystem” policy.
- Skip or specially handle sockets, FIFOs, devices and other special files.
- Never read file contents merely to calculate size or metadata.
- Do not automatically delete, modify or repair files.

## 6. Process safety

- Treat PIDs and displayed command lines as volatile/untrusted data.
- Re-read process identity before any action.
- Do not expose termination controls in MVP unless separately approved.
- If later implemented, require confirmation, handle permission errors and avoid signalling a process whose identity changed.
- Do not execute command lines discovered from processes.

## 7. Network and privacy

- Network information stays local.
- Do not upload interface names, addresses, socket details or process command lines.
- Persist detailed connection data only if a future approved feature needs it.
- Avoid storing full command lines or sensitive paths in history by default.

## 8. Logging

- Use structured logs with bounded verbosity.
- Never log secrets or credentials.
- Avoid full command lines, user document paths and socket endpoints unless essential for a user-requested diagnostic.
- Rate-limit repeated collector errors.
- Allow diagnostics to be exported only through an explicit user action if export is later implemented.

## 9. Data storage

- Store local settings/history under the standard per-user application data directory.
- Use restrictive default file permissions.
- Do not store credentials in the MVP.
- Provide a history-retention setting.
- Database failure must not prevent live monitoring.
- No remote telemetry or cloud synchronization by default.

## 10. Security acceptance criteria

- No permanent root requirement for normal use.
- No arbitrary shell execution from user-controlled strings.
- Recursive scans do not follow symlinks by default.
- Scan cancellation and resource bounds are tested.
- Process identity is revalidated before any future destructive action.
- Permission errors are handled and surfaced.
- Logs and persistent history avoid unnecessary sensitive data.
- Any privileged helper has a documented interface and security review.


