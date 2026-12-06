# Universal Device Dashboard — active migration specification

Status: accepted by the master build directive, 2026-11-15.
This specification supersedes Kali-only scope and GTK/Relm4 requirements in the original documents. Originals are preserved in `backups/pre-universal-migration.zip`. Existing accuracy, least privilege, accessibility and bounded-work requirements remain binding.

## Requirements and boundaries

R1: Build an in-place React/TypeScript/Vite/Tailwind/ECharts frontend with a Tauri 2 Rust backend. Windows and Linux are the first targets. No replacement project or local HTTP metrics server.
R2: Collect actual CPU, memory, mounted storage, network, processes, hardware identity and uptime. Missing data must carry status, never invented zeroes. GPU, services, applications, process actions and remote devices must not be advertised as implemented before verification.
R3: Use a local device registry and capability discovery. macOS, Android, remote agents and network devices are architecture-only until individually implemented and tested.
R4: Keep collection on a dedicated worker, use a latest snapshot rather than an event queue, and cap chart history at 300 samples. The default sampling interval is one second. The default history window is one minute. Process and disk discovery may be slower. No persistent metrics or credentials in this increment.
R5: Preserve the supplied dense table-left/chart-right composition, narrow sidebar, slate surfaces, lavender borders and gridded area charts. Native title bar is retained. Exact token values are adaptations, not measurements from screenshots.

## Contract v1

Rust serde uses camelCase fields. Shared TypeScript declarations live in `src/types/telemetry.ts`.
`Metric<T> = {status: 'ok'|'warming_up'|'unavailable'|'unsupported'|'permission_denied'|'error', value: T|null, reason: string|null}`.
`Snapshot = {schemaVersion: 1, sampledAtMs: number, sequence: number, device: Device, cpu: Metric<Cpu>, memory: Metric<Memory>, disks: Metric<Disk[]>, network: Metric<Network[]>, processes: Metric<Process[]>, uptimeSeconds: Metric<number>, hardware: Metric<Hardware>, gpu: Metric<Gpu[]>, capabilities: Capability[]}`.
Device: `{id, name, os, platform, connection: 'local', status: 'online'}` (all other fields strings).
Cpu: `{usagePercent: number, logicalCores: number, perCorePercent: number[]}`.
Memory: `{totalBytes, availableBytes, usedBytes}` (numbers), plus `{swapTotalBytes, swapUsedBytes}` (number or null). Optional page-file data must not suppress successfully read physical memory. Linux reports actual swap bytes; Windows reports commit beyond physical memory and page-file commit allowance, not exact page-file occupancy.
Disk: `{id, name, mountPoint, fileSystem, totalBytes, availableBytes}`.
Network: `{name, receivedBytes, transmittedBytes, receiveBytesPerSecond: number|null, transmitBytesPerSecond: number|null}`.
Process: `{pid: number, startTime: number, name: string, cpuPercent: number|null, memoryBytes: number|null, status: string}`. CPU convention is percentage of total logical CPU capacity. Process identity is PID plus start time. No process actions in the first foundation.
Hardware: `{cpuBrand, cpuVendor, physicalCores, logicalProcessors, architecture, osVersion}`. The architecture is a string. The other fields are nullable independently.

`Snapshot.gpu` is `Metric<Gpu[]>`. Each adapter has `id` and `name`, plus nullable `usagePercent`, `dedicatedTotalBytes`, `dedicatedUsedBytes`, `sharedTotalBytes`, and `sharedUsedBytes`. GPU capability status follows discovery. The graphics chart shows the highest reported adapter utilization at each sample, and the details show each adapter separately.

The detail views use additive snapshot fields `cpuDetails`, `memoryDetails`, `storageActivity` and `networkDetails`, which are nullable on platforms without those collectors. GPU rows also carry engine readings and nullable driver metadata. Series for individual disks, adapters and GPU engines share the bounded frontend history. Network addresses are local display data and are not added to chart history.
Capability: `{id: string, status: 'supported'|'unsupported'|'unavailable', reason: string|null}`.
Commands: `get_snapshot() -> Snapshot|null` reads the cache, `list_devices() -> Device[]` reads the device registry, and `set_refresh_interval({seconds: integer})` accepts 1–10 inclusive. `list_inventory` and `request_process_end` are specified in [API.md](../API.md). The frontend polls cached state without overlapping requests and checks the cache when the window regains focus or the sampling interval changes. Backend sampling is independent of rendering. Failure retains the last sample with its original timestamp and a visible stale or error state.

## Architecture and dependency plan

React pages → typed Tauri commands → cached core snapshot → platform collector → OS APIs.
The shared sysinfo crate supplies native Windows/Linux collection where suitable; platform modules gate supported operating systems. Source errors that sysinfo cannot distinguish must be documented honestly. No custom unsafe code.

1. Audit and backup → architecture/contract alignment (root).
2. Contract → Rust collection, models, tests and headless smoke example (backend owner).
3. Contract → React shell, chart/table components, typed client, UI tests (frontend owner).
4. Both → Tauri wiring, restrictive permissions, integration/build checks (root).
5. Integration → runtime validation, security/code review, measurements, documentation (root).

## Alternatives and decision

GTK/Relm4 preserves the original native Linux plan and avoids a webview, but does not meet the explicitly chosen cross-platform UI stack. A browser with a local server simplifies browser access but adds an unnecessary listening transport and violates the local IPC requirement. Tauri 2 is selected because R1 explicitly requests it and it keeps native collection in Rust. It adds WebView2/MSVC and Linux WebKit prerequisites; compilation and launch must be evidenced separately.

## Risks, verification and rollback

Primary risks are dependency/toolchain availability (early signal: dependency fetch or linker failure), misleading source failures (signal: zero-valued missing data), and costly process refresh (signal: measured collector duration exceeding interval). Resolve prerequisites, represent uncertain readings explicitly, and measure before tuning.
Verify pure rate/first-sample/reset tests, frontend states/filtering, strict TypeScript build, Rust format/check/clippy/tests, real Windows collection, and actual desktop launch. Linux execution requires a Linux environment. Release remains blocked by any failed mandatory gate; zero failed mandatory gates is the release criterion. Restore the inspected backup if migration must be rolled back; no user database is migrated. Remote transport and destructive management remain separate milestones with their own threat model and acceptance tests.

## Open verification questions

Minimum supported OS versions, Linux runtime access, Windows MSVC build availability, long-session overhead and packaging are not yet verified. No numerical performance claims are approved from source inspection alone.
