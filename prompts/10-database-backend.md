> Historical workflow: apply docs/UNIVERSAL_MIGRATION.md and current AGENTS.md first. The user has authorized React/Tauri and Windows/Linux; GTK/Kali-only instructions below are superseded, not new requirements.

# Database and Backend Connection

This is a local desktop app, not a conventional web backend. Follow DATABASE.md, ARCHITECTURE.md, API.md and AGENTS.md. Implement only the approved local persistence and history services. Configure SQLite securely if approved, create migrations, validate settings and samples, handle transactions and retention, keep DB work off the UI thread and test failures. Live monitoring must continue if persistence fails. Do not add a server or credentials. Report migrations, services, tests and issues.

