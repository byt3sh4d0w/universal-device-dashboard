> **Migration status (2026-11-15):** The active Windows/Linux React + TypeScript + Tauri 2 requirements and contract are in [UNIVERSAL_MIGRATION.md](docs/UNIVERSAL_MIGRATION.md). That accepted specification supersedes Kali-only, GTK/Relm4 and old milestone requirements below. Historical proposals below are retained for measurement semantics and design rationale; they are not claims of implemented features. Actual progress is in [IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md).

## Current cross-platform implementation semantics

The original Linux inventory below remains a reference; it does not mean every listed collector exists. The foundation uses sysinfo 0.40.3 (MIT) for Windows native counters, both platforms' process and volume enumeration, and hardware/uptime. Linux CPU/memory/interface counters use bounded direct reads to preserve read and parse errors.

- CPU: Linux sums user through steal counter deltas, excluding guest fields already counted in user/nice; idle and iowait count as idle. Initial, reset, zero-delta and topology-change intervals have no reading. Windows uses sysinfo PDH deltas; an all-zero counter set is conservatively unavailable because this API cannot distinguish failure from complete idle.
- Physical memory: total minus available. Linux requires MemAvailable; absence is not guessed. Windows reads GlobalMemoryStatusEx through sysinfo. Process memory is resident memory on Linux and working set on Windows; zero ambiguous values are null.
- Processor identity: sysinfo reports model, vendor ID, physical and logical processor counts, and architecture. The dashboard keeps these separate from live CPU counters, so a missing utilization sample does not hide the processor model.
- Windows graphics: DXGI discovers hardware adapters, dedicated video memory capacity and the shared system memory limit. Windows PDH GPU Engine and GPU Adapter Memory counters match by LUID. Utilization sums process contributions on each engine and uses the busiest engine for each adapter or engine type. GPU Details charts the selected adapter's engine activity and memory. Driver metadata comes from Windows display and device inventory. DirectX feature level and temperature are unavailable. Linux GPU collection is unsupported.
- In remote sharing, the battery collector caches readings for 15 seconds. Windows reports the system-wide charge through GetSystemPowerStatus. Linux reads `/sys/class/power_supply` and reports capacity when one present system battery is identified. Multiple individual Linux percentages do not produce a system-wide value. [Windows power status](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getsystempowerstatus) [Linux power supply class](https://docs.kernel.org/power/power_supply_class.html)
- Windows page-file fields: sysinfo returns PageSize * max(CommitLimit - PhysicalTotal, 0) and PageSize * max(CommitTotal - PhysicalTotal, 0). These are commit allowance/beyond-physical estimates, not page-file occupancy. The UI uses platform-specific labels. Unreadable/ambiguous page-file values are null while physical memory remains available.
- Network: cumulative bytes and monotonic elapsed-time deltas. First observation, reset, identity change and missing source produce null rates. Aggregate interface traffic can count a packet more than once across virtual interfaces; it is not claimed as unique internet traffic.
- Storage: mounted volume total and user-available capacity; total minus available includes reserved space on Linux. It is not disk I/O or a recursive directory size. Only readable volumes are returned; source APIs do not report every omitted volume's error.
- Windows detail counters: CPU frequency is the mean of reported logical processor frequencies from `CallNtPowerInformation`; CPUID reports base frequency when available. Windows topology APIs report packages and caches. `GetPerformanceInfo` provides system process/thread/handle totals and commit, cache and pool sizes. Windows firmware inventory provides configured RAM speed, form factor and reported slots. Compressed RAM is unavailable. Hardware reserved is estimated as installed RAM minus OS-visible RAM.
- Windows physical disk details use PDH disk transfer, latency and idle counters. Active time is 100 minus idle time. Physical capacity/media discovery uses read-only storage queries. Mounted volume capacity remains separate. Page-file placement is unavailable.
- Windows uses IP Helper for cumulative traffic counters, interface names, link speeds and local unicast addresses. The adapter picker and traffic totals use active interfaces and exclude loopback and Windows filter modules. Active virtual adapters can still appear. Wi-Fi signal is shown when the driver exposes RSSI. SSID is unavailable because the dashboard does not request location access. Adapter addresses and related metadata remain local and are not persisted by the app.
- Processes: cumulative CPU milliseconds divided by elapsed seconds and logical processor count; 100% is total system CPU capacity. The telemetry identity uses PID and start time in seconds. Windows termination separately validates full Win32 process creation time and uses a process handle. Windows status is Unknown because sysinfo provides a placeholder status. No command lines or environment are requested.
- Service inventory: Windows reads local Win32 services and reported state from the Service Control Manager. Linux reads loaded systemd service units through a fixed, bounded `systemctl` query. Inventory refreshes on demand and is read-only.
- Application inventory: Windows reads visible machine and current-user uninstall registry records. Linux reads visible XDG desktop application entries. Portable applications, apps without those registrations, and per-application resource usage may be absent.
- Hardware identity is metadata cached for the session. Live domains are refreshed per sampling cycle; observation timestamp denotes cycle start, not an atomic all-domain OS transaction.

The snapshot carries status/reason per domain. Where the source abstraction cannot distinguish permission failure from unavailability, report unavailable rather than assert a specific permission error. These limitations are part of the contract, not fabricated production values. Runtime and platform verification are tracked separately in docs/PLATFORM_SUPPORT.md.

# Linux Data Sources and Measurement Semantics

## 1. Purpose

This document defines likely sources for monitoring Kali Linux. Availability depends on kernel configuration, permissions, hardware, namespaces, mounts and installed services. Collectors must detect support at runtime.

## 2. Source inventory

| Domain | Candidate source | Data | Important limitations |
|---|---|---|---|
| System CPU | `/proc/stat` | Aggregate CPU time counters | Calculate utilization from counter deltas; first sample alone is insufficient |
| Per-core CPU | `/proc/stat` per-CPU rows | Per-core time counters | CPU hotplug and counter reset/wrap scenarios must be handled |
| Memory/swap | `/proc/meminfo` | Total, available, cached, buffers, swap | Definitions must be documented; do not equate all cached memory with unavailable memory |
| Load | `/proc/loadavg` | 1/5/15-minute load averages and runnable/total tasks | Load is not CPU utilization |
| Process metadata | `/proc/<pid>/stat`, `status`, `cmdline`, `comm`, `io` | State, CPU counters, RSS-related fields, command, I/O counters | Processes can disappear; access may be restricted; PID reuse requires care |
| Process descriptors | `/proc/<pid>/fd` | Open descriptor targets where accessible | Races, permission restrictions, deleted files and non-file descriptors |
| Process maps | `/proc/<pid>/maps`, `smaps_rollup` when available | Memory mappings and detailed memory accounting | Can be expensive; permission-restricted; not a universal exact file memory attribution |
| Filesystem capacity | `statvfs` or equivalent safe filesystem API | Total/free/available blocks | Different from directory size and physical device I/O |
| File metadata | `stat`, directory traversal and filesystem APIs | Size, mode, owner, timestamps, inode/device identity | Permissions, races, symlinks, special files and mount boundaries |
| Block devices | `/sys/block/*/stat` and related sysfs | I/O counters and device properties | Device naming/mapping can be complex; counters are device-level |
| Mounts | `/proc/self/mountinfo` | Mount points, filesystem/device identifiers | Mounts may change; namespaces can differ |
| Network interfaces | `/sys/class/net/*/statistics/*` or netlink | RX/TX bytes, packets, errors | Interface changes and counter resets must be handled |
| Sockets | netlink socket diagnostics and/or `/proc/net` views | Available connection/socket data | Process ownership correlation may require permissions and careful inode/socket mapping |
| Sensors | `/sys/class/hwmon`, supported sensor APIs | Temperatures, fan speeds, voltage where exposed | Hardware-specific and often incomplete |
| GPU | Device/vendor-specific interfaces and supported kernel drivers | GPU identity, utilization, memory and temperature if exposed | No universal interface exposes all metrics for all GPUs |
| Battery | `/sys/class/power_supply` | Charge, capacity, status where available | Desktop systems may have no battery |
| Services | systemd D-Bus where systemd is active | Service state and properties | systemd may be unavailable or access may be restricted |
| Pressure | `/proc/pressure/*` where enabled | CPU/memory/I/O pressure stall information | Kernel/configuration dependent |
| Disk health | Supported SMART/device tooling or APIs | Device health indicators | May require privileges and device-specific support |

## 3. Calculation rules

### CPU utilization
Use deltas between consecutive CPU-time samples over measured elapsed time. Define which counter fields are included and validate against a trusted Linux tool. Handle initial samples, CPU hotplug and invalid/non-increasing counters.

### Network throughput
Compute byte-counter deltas divided by elapsed time. If a counter resets or an interface disappears, mark the rate unavailable for that interval instead of displaying a negative value.

### Process CPU
Compute process CPU-time deltas and define whether the percentage is normalized to one logical CPU or total system capacity. Label the convention in the UI.

### Memory
Display system-wide memory separately from process RSS and VMS. Shared pages mean summed RSS is not equivalent to total physical RAM consumed. Explain units and the meaning of “available” memory.

### File size
- Apparent size: logical file length.
- Allocated size: filesystem blocks allocated, where available.
- Directory total: recursively aggregated files under the selected traversal policy.
- Filesystem usage: capacity and available blocks reported by the filesystem.
These values are not interchangeable.

### Disk I/O
Block-device counters describe device activity. Process I/O counters describe process accounting and may not equal physical-device traffic. Do not attribute all device traffic to a single process unless supported evidence exists.

### File-level attribution
A file can be associated with a process through open descriptors or tracing events, but an open descriptor does not prove active I/O. Tracing may observe reads/writes but has overhead, permission requirements and blind spots. UI labels must identify the evidence and time window.

### Network attribution
Interface counters are aggregate. Per-process socket attribution requires mapping sockets to processes and can fail due to permissions, namespaces, short-lived sockets or races. Label unavailable associations.

## 4. Freshness and error states

Every collected value should include:
- Observation timestamp or sample interval.
- Source identifier or collector name.
- Unit and calculation method where relevant.
- Status: valid, stale, unavailable, permission denied, unsupported, cancelled or failed.
- Optional quality/attribution classification: direct measurement, correlated association or estimate.

Never silently replace unavailable data with zero.

## 5. Sampling policy

- Lightweight counters: configurable interval, initially around one second.
- Process enumeration: moderate interval; avoid full expensive metadata reads on every tick.
- Filesystem metadata: on demand.
- Recursive directory sizing: user-triggered or incremental background work.
- Detailed memory maps, socket ownership scans and tracing: opt-in or on-demand when justified.
- Sensors: moderate configurable interval; avoid excessive polling.
- History: bounded in memory and optionally persisted with retention.

## 6. Compatibility policy

Do not assume every source exists. Probe availability at runtime and test on the minimum supported Kali/kernel versions before claiming support. Record source limitations in diagnostics.


