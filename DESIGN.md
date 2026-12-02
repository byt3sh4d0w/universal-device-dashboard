> **Migration status (2026-11-15):** The active Windows/Linux React + TypeScript + Tauri 2 requirements and contract are in [UNIVERSAL_MIGRATION.md](docs/UNIVERSAL_MIGRATION.md). That accepted specification supersedes Kali-only, GTK/Relm4 and old milestone requirements below. Historical proposals below are retained for measurement semantics and design rationale; they are not claims of implemented features. Actual progress is in [IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md).

# Design System and UX Specification

The Processes page shows the full reported process list in a scrollable table. Column headers stay visible while scrolling, and the list accepts keyboard focus. Filtering and sorting return to the first row.

The Columns button and header context menu control visible process metrics and can show process memory as a share of physical RAM. CPU and Memory headers show system-wide utilization when available. The table shades measured CPU and memory cells according to usage. Disk, Network and GPU cannot be enabled because their readings are device-wide. Right-click a process or use its action button to inspect it, filter by name, or copy its PID or name locally. The menu follows the displayed PID and start time across samples.

Performance opens at startup and groups the CPU, memory, GPU, storage and network cards in rows with two columns. The last card spans the row. Details pairs charts with related readings, using two columns where space allows. Adapter addresses span the statistics grid, with one address per line. Storage and Network open their dedicated pages with selectable physical disks or adapters. Per-core, memory accounting and graphics summaries remain below the Performance cards. System presents device, operating system, CPU, RAM, graphics and local resource details.

On Network, the summary card sits beside the selected adapter’s throughput. On Storage, the capacity card sits beside physical disk active time.

Performance summary charts have a minimum plot height of 140 pixels and a labeled vertical scale. The page can scroll vertically when the viewport cannot fit all five cards.

## Kali Linux System Health Dashboard

- **Status:** Draft for approval
- **Reference:** User-provided dark Linux dashboard image
- **Product type:** Native desktop application; not a web dashboard

## 1. Visual direction

Create a professional, information-dense system utility. The interface should feel like a native Linux desktop tool with the clarity of a high-quality task manager. Use a dark charcoal/navy foundation, restrained accent colors, clear data hierarchy, compact charts and precise tables.

Avoid generic SaaS patterns, oversized hero sections, decorative gradients, unnecessary illustrations, excessive glass effects and large empty cards.

## 2. Design principles

1. Data first: measurements and labels take priority over decoration.
2. Stable layout: changing values should not cause panels to jump.
3. Clear density: show useful detail without crowding.
4. Progressive disclosure: summary first, detailed inspection on demand.
5. Truthful state: distinguish live, stale, estimated, unavailable and permission-restricted readings.
6. Reuse: shared cards, tables, badges, empty states and chart styles.
7. Native behavior: follow Linux desktop keyboard, focus, window and accessibility conventions.

## 3. Color tokens

Use these as starting tokens; verify contrast before release.

| Token | Value | Use |
|---|---|---|
| `background` | `#0B1118` | Main content background |
| `sidebar` | `#0C141E` | Navigation surface |
| `surface` | `#151F2B` | Cards and panels |
| `surface-raised` | `#1B2734` | Hovered/raised panels |
| `border` | `#293746` | Subtle dividers and outlines |
| `text-primary` | `#EDF3FA` | Main labels and readings |
| `text-secondary` | `#A6B4C4` | Secondary labels |
| `text-muted` | `#8191A4` | Supporting metadata only |
| `cpu` | `#32C5E9` | CPU series and indicator |
| `memory` | `#C084FC` | Memory series and indicator |
| `storage` | `#4ADE80` | Storage series and indicator |
| `network` | `#FBBF24` | Network series and indicator |
| `warning` | `#F59E0B` | Warnings |
| `error` | `#F87171` | Errors |
| `success` | `#34D399` | Healthy/available state |
| `focus` | `#93C5FD` | Keyboard focus ring |

Accent colors identify categories consistently. Do not rely on color alone to communicate meaning; always include labels, values or icons.

## 4. Typography

- Use the system UI font stack by default; do not bundle a font unless a clear need is approved.
- Page title: 22–26 px equivalent, medium/semibold.
- Section heading: 15–18 px equivalent, semibold.
- Metric value: 24–32 px equivalent, semibold; scale down on narrow windows.
- Table and body text: 13–15 px equivalent.
- Supporting metadata: 11–13 px equivalent, never too faint to read.
- Use tabular numerals for rapidly changing measurements where supported.
- Preserve user font scaling and desktop accessibility settings.

## 5. Spacing and shape system

Use a 4 px base spacing scale: 4, 8, 12, 16, 20, 24, 32 px.

- Main content padding: 20–24 px on wide windows; 12–16 px on narrow windows.
- Sidebar width: approximately 216 px when expanded; optional compact mode.
- Standard card gap: 12–16 px.
- Card padding: 14–18 px.
- Card radius: 10–14 px.
- Input/control height: use native GTK sizing; avoid tiny click targets.
- Borders: 1 px subtle outlines where needed, not around every nested element.
- Keep the same alignment and card heights for metric summaries.

## 6. Window and navigation

### App shell
- Native desktop window with application title and standard window controls.
- Persistent left navigation sidebar.
- Main content area with page title, optional subtitle, data freshness and contextual actions.
- Sidebar items: Overview, Processes, Performance, Files, Storage, Network, Hardware & Sensors, Services, Settings.
- Diagnostics/About may be placed at the bottom of the sidebar or in the application menu.
- Selected navigation item uses a restrained surface highlight and clear text/icon state.

### Navigation behavior
- Switching pages must not block on full scans.
- Preserve useful table filters and scroll position when feasible.
- Show an unsaved-change prompt only when a setting actually requires confirmation.
- Do not create browser-like navigation or web routes; use native application navigation.

## 7. Reusable components

### Metric card
Contains:
- Label and optional source/status indicator.
- Current value and unit.
- Optional sub-value such as used/total.
- Small bounded history chart.
- Accessible textual description.
- Stale/permission/unsupported state when relevant.

Do not show fabricated sparkline data before the first real samples arrive.

### Chart panel
- Clear title, units, time range and legend.
- Fixed chart height within a layout.
- Bounded sample count.
- Tooltip or accessible details for sampled values where practical.
- Distinguish gaps in data from zero values.
- Avoid unnecessary animation; update only when new samples arrive.

### Data table
- Clear column labels and units.
- Sorting indicated visibly.
- Search/filter field with accessible label.
- Monospaced or tabular numerals for PIDs and measurements.
- Row selection with keyboard support.
- Context actions only where implemented and authorized.
- Support empty, loading, partial and error states.
- Avoid full-table rebuilds on each sample.

### Status badge
Text plus optional icon for Live, Stale, Estimated, Unavailable, Permission required, Unsupported, or Error. Color is supplementary.

### Detail panel
Use a side panel or secondary view for process, file, device and sensor details. Group related information and state which facts are unavailable.

### Empty/error state
Use a concise title, plain-language explanation, optional safe retry action, and no decorative illustration unless it helps the user understand the issue.

### Confirmation dialog
Use for destructive or privileged actions only. Clearly state the target and effect. No destructive action is required in the initial MVP.

## 8. Page-level layouts

### Overview
- Page title and overall collection status.
- First row: CPU, memory, storage and network metric cards.
- Middle: CPU/memory history and top resource-consuming processes.
- Lower area: filesystem capacity, discovered sensors and system summary.
- Use a responsive grid; prioritize CPU and memory at narrower widths.
- Never show demo metrics as if they were real.

### Processes
- Title and process count/collection status.
- Search/filter toolbar.
- Table with PID, name/command where permitted, user, CPU, memory, state and I/O where available.
- Selecting a process opens a detail panel with metadata, threads, counters, open files and socket associations where available.
- Explain that per-process figures may not sum exactly to system totals.

### Files
- Path/breadcrumb navigation and directory listing.
- Name, type, size, modified time and permissions/owner columns where available.
- Optional details panel.
- Directory-size analysis with progress, cancellation and partial-result indication.
- Do not recursively follow symlinks by default.
- Show apparent size and allocated size as separate concepts.

### Performance
- CPU total and per-core charts.
- Memory composition, swap, load and pressure metrics when supported.
- Units, sampling interval and freshness visible.

### Storage
- Filesystem/mount table with used, available and total capacity.
- Device-level throughput and latency only when meaningful data exists.
- Directory-size analysis entry point.
- Clearly distinguish capacity from active I/O.

### Network
- Interface cards/table with RX/TX rates and cumulative counters.
- Connection list only when supported.
- Process attribution labels and permission states.

### Hardware & Sensors
- Detected hardware summary.
- Dynamic sensor list; no empty placeholders for nonexistent sensors.
- Units and sensor source where useful.
- GPU and fan information only when exposed by the system.

### Services
- Read-only service status in MVP.
- Name, state and available process/resource summary.
- Any later start/stop actions require explicit confirmation and authorization.

### Settings
- Sampling interval, history retention and optional collector toggles.
- Explain the performance/privacy impact of expensive collection.
- Validate ranges and show save/error state.

## 9. Interaction and animation

- Use subtle hover/focus transitions, generally 100–160 ms where native behavior permits.
- Respect reduced-motion/accessibility preferences.
- Avoid animated number rolling and continuously pulsing decoration.
- Graph updates should not trigger layout shifts.
- Use asynchronous progress for scans.
- Allow cancellation of long-running scans.
- Show stale data with its last successful timestamp.
- Retry only when safe; never endlessly retry failing collectors at high frequency.
- Keyboard shortcuts may be added only where they are discoverable and do not conflict with desktop conventions.

## 10. Responsive behavior

This is a desktop application, so responsiveness means window resizing and scaling rather than mobile-first web breakpoints.

- Wide window: full sidebar, four metric cards in a row, multi-column overview.
- Medium window: preserve sidebar if practical; reduce metric grid columns.
- Narrow window: compact/collapsible navigation, stacked cards and horizontally scrollable or column-configurable tables.
- Never hide critical error or permission states because the window is narrow.
- Ensure minimum window dimensions still permit navigation and meaningful content.

## 11. Accessibility

- Keyboard navigation for all core pages and controls.
- Visible focus indicators.
- Screen-reader names for icon-only buttons.
- Sufficient text and focus contrast.
- Do not encode status solely through color.
- Respect system text scaling.
- Tables must have accessible column labels and selected-row state.
- Graphs should provide textual summaries and units.
- Error messages must be actionable and understandable.
- Avoid rapid visual flashing and unnecessary motion.

## 12. Loading, empty and error states

- Loading: stable skeleton/placeholder structure or a small spinner; do not show fake values.
- First sample pending: display “Collecting…” with the panel's purpose.
- Empty: explain why no records were found.
- Permission denied: show the restricted source and the available alternative.
- Unsupported: say the hardware/kernel does not expose the metric.
- Stale: show the last update time and a retry option if safe.
- Partial failure: keep valid data visible and mark only affected components.
- Cancelled scan: retain safe partial results and state that the scan was cancelled.
- Database unavailable: continue live monitoring when possible and report history persistence failure.

## 13. Design decisions requiring approval

- Final app name and icon.
- Whether the sidebar supports compact mode in MVP.
- Exact minimum window size.
- Whether Libadwaita conventions or a more fully custom GTK theme should take precedence.
- Whether process termination or service controls will ever be exposed.

