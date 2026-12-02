> Historical workflow: apply docs/UNIVERSAL_MIGRATION.md and current AGENTS.md first. The user has authorized React/Tauri and Windows/Linux; GTK/Kali-only instructions below are superseded, not new requirements.

# Production Monitoring and Maintenance

For this local desktop app, focus on application diagnostics rather than remote server monitoring. Measure crashes, collector failures, stale data, startup time, idle CPU/RAM, scan duration, memory growth and persistence errors. Avoid collecting unnecessary system details or sending telemetry externally. Use bounded local logs and actionable diagnostics. Report what is measured, privacy implications, thresholds selected from evidence and remaining gaps.

