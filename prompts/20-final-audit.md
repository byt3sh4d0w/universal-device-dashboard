> Historical workflow: apply docs/UNIVERSAL_MIGRATION.md and current AGENTS.md first. The user has authorized React/Tauri and Windows/Linux; GTK/Kali-only instructions below are superseded, not new requirements.

# Final Production Audit

Audit the full implementation against PRD.md, DESIGN.md, ARCHITECTURE.md, DATABASE.md, API.md, AGENTS.md, DATA_SOURCES.md, SECURITY_MODEL.md and TEST_PLAN.md. Verify actual behavior, not just code presence. Check metric correctness, all core user journeys, permissions, filesystem safety, UI consistency, accessibility, startup, idle/active overhead, tests, packaging and documentation. Do not make risky changes automatically. End with READY, READY WITH WARNINGS or NOT READY, findings by severity, required fixes, tests actually performed and anything requiring manual verification.

