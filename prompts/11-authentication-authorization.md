> Historical workflow: apply docs/UNIVERSAL_MIGRATION.md and current AGENTS.md first. The user has authorized React/Tauri and Windows/Linux; GTK/Kali-only instructions below are superseded, not new requirements.

# Authentication and Authorization

Read ARCHITECTURE.md, SECURITY_MODEL.md, API.md and AGENTS.md. This project has no application signup/login or account system. Do not add web authentication. Implement only the approved OS-permission and optional privileged-operation model. Keep the app unprivileged by default, validate every helper operation, use the approved OS authorization mechanism and test unauthorized/forbidden cases. Never run the entire GUI as root or expose secrets. Report the capability boundary and tests.

