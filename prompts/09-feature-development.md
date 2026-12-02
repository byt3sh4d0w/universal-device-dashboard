> Historical workflow: apply docs/UNIVERSAL_MIGRATION.md and current AGENTS.md first. The user has authorized React/Tauri and Windows/Linux; GTK/Kali-only instructions below are superseded, not new requirements.

# Feature Development

Follow PRD.md, DESIGN.md, ARCHITECTURE.md, DATABASE.md, API.md, AGENTS.md and relevant data/security docs. Implement only this approved task: [TASK / FEATURE]. First inspect relevant code and dependencies, then state a concise approach. Reuse existing patterns, handle loading/empty/error/permission/stale states, validate data, add tests and keep changes focused. Do not silently change requirements. Stop and ask if a blocking ambiguity exists. Report files changed, tests actually run, results and remaining issues.

