> Historical workflow: apply docs/UNIVERSAL_MIGRATION.md and current AGENTS.md first. The user has authorized React/Tauri and Windows/Linux; GTK/Kali-only instructions below are superseded, not new requirements.

# External API or Service Integration

Service: [SERVICE / PURPOSE]. First determine whether it is genuinely required by PRD.md; the baseline application has no remote service dependency. If approved, follow API.md, ARCHITECTURE.md and AGENTS.md. Implement secure configuration, validated operations, timeouts, safe retries, privacy-conscious logs and success/failure tests. Do not add unrelated functionality or expose credentials. If no requirement exists, explain why integration should not be added.

