> Historical workflow: apply docs/UNIVERSAL_MIGRATION.md and current AGENTS.md first. The user has authorized React/Tauri and Windows/Linux; GTK/Kali-only instructions below are superseded, not new requirements.

# Security Audit and Hardening

Audit the current project against ARCHITECTURE.md, API.md, SECURITY_MODEL.md and AGENTS.md. Review filesystem traversal, symlinks, process/PID races, shell execution, privilege boundaries, unsafe Rust, dependencies, logging, persistent data and denial-of-service/resource-exhaustion risks. Prioritize exploitable high-impact findings. Fix only justified issues, preserve functionality and test each fix. Never add broad root execution or expose secrets. Report findings by severity, fixes, tests and remaining risk.

