> Historical workflow: apply docs/UNIVERSAL_MIGRATION.md and current AGENTS.md first. The user has authorized React/Tauri and Windows/Linux; GTK/Kali-only instructions below are superseded, not new requirements.

# Testing and QA

Read PRD.md, API.md, ARCHITECTURE.md, DATA_SOURCES.md, SECURITY_MODEL.md, TEST_PLAN.md and current implementation. Create and execute tests for core user journeys, metric calculations, source parsing, permission restrictions, filesystem races, cancellation, unsupported sensors, loading/empty/error states, persistence failures and performance. Prioritize critical paths. Investigate failures rather than masking them. Report actual commands, pass/fail results, bugs, severity and fixes recommended.

