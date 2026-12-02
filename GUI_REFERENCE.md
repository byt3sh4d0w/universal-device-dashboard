> **Migration status (2026-11-15):** The active Windows/Linux React + TypeScript + Tauri 2 requirements and contract are in [UNIVERSAL_MIGRATION.md](docs/UNIVERSAL_MIGRATION.md). That accepted specification supersedes Kali-only, GTK/Relm4 and old milestone requirements below. Historical proposals below are retained for measurement semantics and design rationale; they are not claims of implemented features. Actual progress is in [IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md).

# GUI Reference — Kali Linux System Health Dashboard

## Purpose

`docs/reference-dashboard.png` is the primary visual reference for the dashboard UI. Treat it as the target layout and visual direction, not merely loose inspiration. Reproduce it as closely as practical while keeping the application usable, accessible, responsive, and truthful about measurements.

## Visual target

- A wide desktop application window with a dark charcoal/slate theme.
- Thin purple/lavender accent borders and highlights.
- Compact, information-dense tables on the left.
- A right-hand column of resource panels with grid-based live charts.
- Subtle separators, rounded panels, restrained shadows, and consistent spacing.
- Light text with clear hierarchy and small, readable secondary labels.
- A narrow top bar with window controls and navigation affordances.
- Vertical scrolling when the available screen height cannot fit all panels.

## Main layout

1. **Applications table** — app icon/name and available per-application CPU, memory, GPU, GPU VRAM, and disk activity.
2. **Processes table** — process name and available CPU, memory, GPU, GPU VRAM, and disk activity.
3. **Resource panels** — CPU, memory, disk I/O, network I/O, and GPU panels, each with a time-series graph, current summary values, and a details action where supported.
4. **Navigation and details** — selecting a row or activating Details opens a useful detailed view without blocking the UI.

## Implementation requirements

- Use the chosen Rust + GTK4 + Libadwaita + Relm4 stack unless an explicit architecture decision changes it.
- Build reusable components for resource cards, graph areas, sortable tables, and detail views.
- Keep UI rendering separate from metric collection; collect asynchronously and update the UI on a bounded cadence.
- Make the layout adapt to window size and scaling while preserving the reference's overall two-column composition.
- Use a consistent purple accent for chart strokes, filled areas, grid lines, focus indicators, and selected states.
- Prefer native GTK widgets and accessible labels over custom-drawn controls where practical.
- Avoid excessive animations, unbounded chart history, or high-frequency UI redraws that increase CPU or memory use.
- Keep the UI responsive while scans or metric collection are running.

## Accuracy and honesty

- Show only metrics that the system can measure or derive with a documented method.
- Distinguish measured values from estimates. Never fabricate GPU, per-process disk, VRAM, or per-file resource usage when the platform does not expose it.
- If a metric is unavailable, permission-limited, or unsupported on the current hardware, display a clear unavailable state rather than a misleading zero.
- Treat the screenshot as a visual target, not proof that every displayed metric is available on every Kali Linux machine.

## Acceptance checklist

- [ ] Dark charcoal/slate appearance with purple/lavender accents.
- [ ] Applications and Processes tables occupy the left region.
- [ ] Resource cards and grid-based graphs occupy the right region.
- [ ] CPU, memory, disk, and network summaries update from real collectors.
- [ ] GPU panel appears only with truthful supported data or a clear unavailable state.
- [ ] Tables support sorting and selection without freezing the UI.
- [ ] Window resizing and vertical scrolling work correctly.
- [ ] Chart history and update frequency are bounded.
- [ ] No fake values or misleading placeholder metrics in production UI.
- [ ] UI remains responsive during background collection and filesystem scans.

## Reference asset

- `docs/reference-dashboard.png` — user-provided visual reference.

