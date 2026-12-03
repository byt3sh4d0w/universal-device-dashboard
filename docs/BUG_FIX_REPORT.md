# Bug Fix Report

## Slow Windows development startup

The webview stayed on the startup message while Vite resolved PostCSS configuration. A measured run waited about 47 seconds for the stylesheet.

The project now declares an empty PostCSS plugin list in [Vite configuration](../vite.config.ts). Tailwind continues to use its Vite plugin. In the measured Windows runs, webview document load fell from 51.6 seconds to 2.2 seconds. This timing starts at webview navigation. Rust compilation time is measured separately.

## Duplicate adapter entries in Windows

The Network page listed packet-filter driver interfaces alongside their adapters. The [Windows collector](../src-tauri/src/platforms/windows_io.rs) now excludes filter interfaces at collection time so those entries also stay out of aggregation.

A regression test covers filter and loopback exclusion. The Windows host check reported two active adapters after the change.

## Process context menu could outlive its row

The process menu resolves its target by PID and start time. A replacement process that reuses the PID cannot inherit the old menu's actions. The frontend tests cover that transition along with column toggles and clipboard feedback.

For commands and verification limits, see [Test Results](TEST_RESULTS.md). Earlier fixes are recorded in the [implementation report](PHASE_REPORT_2026-11-16.md).
