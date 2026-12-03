# Test Results

## Current frontend checks

These commands ran for the documentation update on Windows with Node.js 26.13.1. See the [test plan](../TEST_PLAN.md) for acceptance criteria.

| Command | Result |
| --- | --- |
| `npm test` | Passed 21 tests across two files, including telemetry handling, process inspection, and settings. |
| `node --test tests/security-config.test.mjs` | Passed three checks covering the local window capability, production CSP, and development server configuration. |
| `npm run build` | Passed strict TypeScript checking and built the production frontend. |

## Recorded Windows verification

Earlier Windows development runs passed 20 Rust tests, Rust formatting and Clippy checks, and a native telemetry smoke test. The Tauri app displayed advancing live measurements. GPU verification used Intel UHD Graphics. The measured startup fix and its timing scope are recorded in the [bug fix report](BUG_FIX_REPORT.md).

The documentation update did not rerun Rust compilation or launch the desktop app. Linux runtime, standalone Windows acceptance, installers, long-session overhead and runtime IPC enforcement are pending. See the [platform evidence](PLATFORM_SUPPORT.md) and [release checklist](RELEASE_CHECKLIST.md).
