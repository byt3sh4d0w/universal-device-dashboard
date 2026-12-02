> Historical workflow: apply docs/UNIVERSAL_MIGRATION.md and current AGENTS.md first. The user has authorized React/Tauri and Windows/Linux; GTK/Kali-only instructions below are superseded, not new requirements.

# Code Review and Refactoring

Review the current implementation against all project source-of-truth documents. Look for incorrect telemetry logic, architecture violations, races, duplicated code, poor error handling, unnecessary dependencies, UI-thread blocking, unbounded queues/history and security issues. Fix only clearly justified problems. Do not rewrite working code for style alone. Run relevant tests and report findings, changes, tests and remaining technical debt.

