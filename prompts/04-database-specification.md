> Historical workflow: apply docs/UNIVERSAL_MIGRATION.md and current AGENTS.md first. The user has authorized React/Tauri and Windows/Linux; GTK/Kali-only instructions below are superseded, not new requirements.

# Database Specification

Read PRD.md and ARCHITECTURE.md. Create or revise DATABASE.md for only the local persistence actually required. Define database choice, tables, columns/types, keys, relationships, constraints, indexes, ownership, sensitive data, migrations, retention and recovery. The live dashboard must work without a database. Do not create accounts or remote database infrastructure. Do not write application code.

