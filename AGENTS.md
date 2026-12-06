# AGENTS.md — Coding Agent Rules

## 1. Source of truth

Before making changes, read the relevant parts of:
- `PRD.md`
- `DESIGN.md`
- `ARCHITECTURE.md`
- `DATABASE.md`
- `API.md`
- `DATA_SOURCES.md`
- `SECURITY_MODEL.md`
- `TEST_PLAN.md`
- `IMPLEMENTATION_PLAN.md`

If documents conflict, stop and identify the conflict. Do not silently invent a new requirement. PRD governs product scope; DESIGN governs UX; ARCHITECTURE governs implementation; DATA_SOURCES governs metric semantics; SECURITY_MODEL governs permissions and trust boundaries.

## 2. Inspect before editing

- Inspect the existing repository, status, dependencies and relevant modules before modifying anything.
- Preserve working patterns and user changes.
- Do not assume a file is empty or safe to overwrite.
- Describe the intended focused change before a multi-file implementation.
- Ask for clarification when a blocking ambiguity or approval-required decision exists.

## 3. Project scope

- Build Universal Device Dashboard in place using React, strict TypeScript, Vite, Tailwind CSS, ECharts, Tauri 2 and Rust. Windows/Linux first. Read docs/UNIVERSAL_MIGRATION.md, which records the user-authorized supersession of the historical Kali/GTK specifications.
- Do not introduce a web server, cloud backend, user authentication, AI integration or remote telemetry without approval.
- Do not add features beyond the approved task.
- Keep the app useful without root privileges.
- Never present hardcoded demo metrics as live data.

## 4. Code quality

- Use clear, descriptive Rust names and small focused modules.
- Prefer explicit types and enums over ambiguous strings or magic numbers.
- Keep functions focused and document non-obvious measurement semantics.
- Avoid unnecessary abstraction, global mutable state and duplicated logic.
- Use `cargo fmt` and address relevant `cargo clippy` findings.
- Do not suppress warnings without a documented reason.
- Use safe Rust by default. Any `unsafe` block requires a specific justification, minimal scope, a safety comment and tests.

## 5. UI architecture

- Webview DOM is accessed only by the frontend; collectors run on a dedicated Rust worker, never in UI callbacks.
- Do not perform blocking reads, recursive scans or slow database work in UI callbacks.
- Reuse components from DESIGN.md.
- Do not rebuild the full widget tree for every metric sample.
- Every page must implement loading, empty, stale, unsupported, permission-denied and error states where relevant.
- Keep keyboard accessibility and visible focus states.

## 6. Telemetry correctness

- Read actual OS data; no fake production values.
- Document source, units and formulas.
- Use counter deltas for rates and utilization.
- Distinguish RSS/VMS/shared memory and filesystem capacity/apparent/allocated size.
- Do not claim exact file-level CPU/RAM/network usage without evidence.
- Preserve unavailable and permission-denied states rather than converting them to zero.
- Validate calculations against independent Linux tools when feasible.
- Handle process/PID reuse, disappearing files, mount changes, counter resets and stale samples.

## 7. Performance

- Keep sampling, filesystem scans and detailed inspection off the UI thread.
- Bound buffers, queues, caches and history.
- Coalesce obsolete UI updates.
- Avoid unnecessary polling, repeated full scans and high-frequency redraws.
- Make expensive scans cancellable.
- Measure startup, idle CPU/RAM, active monitoring overhead and large-directory behavior before claiming performance improvements.
- Do not optimize by weakening correctness or hiding errors.

## 8. Security and permissions

- Never require the entire GUI to run as root.
- Never automatically invoke `sudo`.
- Never construct shell commands by concatenating user-controlled data.
- Prefer direct system APIs over subprocesses where practical.
- Treat filenames, command lines, process metadata and kernel-derived strings as untrusted.
- Do not follow symlinks during recursive scans by default.
- Revalidate process identity before any future destructive action.
- Do not add privileged helper functionality without explicit approval and a security review.
- Never expose secrets or unnecessarily persist sensitive system details.

## 9. Dependencies and configuration

- Inspect existing dependencies before adding one.
- Add only dependencies needed for the approved task.
- Verify licenses, maintenance and compatibility with the target Windows/Linux environments.
- Keep `Cargo.lock` committed for the application.
- Do not add `.env` files or secret variables unless required by an approved integration.
- No external API keys are required by the baseline project.

## 10. Database and API

- Live monitoring must work without SQLite.
- Follow DATABASE.md before schema changes.
- Use migrations for persistent schema changes.
- Keep DB work off the UI thread.
- Do not add HTTP endpoints or a server unless approved.
- If a helper IPC protocol is added, follow API.md and SECURITY_MODEL.md.

## 11. Testing

- Add or update tests with each behavior change.
- Test calculations, parsing, permissions, cancellation, races and error states.
- Use fixtures for `/proc`/`/sys` parsing where practical.
- Use temporary directories for filesystem tests.
- Run relevant tests, `cargo fmt --check`, `cargo clippy` and `cargo test` where the environment supports them.
- Report commands and actual results; never claim tests passed without running them.
- Do not remove or weaken a test to make a change pass.

## 12. Documentation

- Update docs when behavior, data source, limitations, permissions, settings or architecture change.
- Keep comments focused on why, especially for unsafe operations and measurement formulas.
- Document unimplemented or unsupported functionality honestly.
- Do not claim a feature is complete because a UI control exists.

## 13. Git and change discipline

- Keep changes focused on the requested task.
- Do not overwrite user work or perform broad rewrites without approval.
- Do not commit generated binaries, caches, secrets or local machine data.
- After verifying each completed dashboard update, commit the intended source changes and push them to `byt3sh4d0w/universal-device-dashboard`. Publish verified Windows EXE and Android APK builds as GitHub Release assets when those builds change. Report the commit and release links, or record the specific blocker.
- Summarize changed files, tests run, outcomes, limitations and decisions requiring approval.
- If blocked, report the exact blocker and the smallest next action.

## 14. Definition of done

A task is complete only when:
1. It follows the approved documents.
2. Relevant code and tests are updated.
3. Required checks have been run or their inability is explained.
4. No known failure is hidden.
5. Performance and security implications are considered.
6. Documentation and final report accurately describe the result.

