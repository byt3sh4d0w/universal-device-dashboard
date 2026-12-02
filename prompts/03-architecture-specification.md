> Historical workflow: apply docs/UNIVERSAL_MIGRATION.md and current AGENTS.md first. The user has authorized React/Tauri and Windows/Linux; GTK/Kali-only instructions below are superseded, not new requirements.

# Architecture Specification

Read PRD.md and DESIGN.md. Create or revise ARCHITECTURE.md defining the Rust + GTK4/Relm4 desktop architecture, collectors, data flow, folder structure, optional persistence, internal interfaces, permissions, error handling, security, testing and packaging. Prefer a simple modular monolith. Do not introduce a web backend, microservices or external services without approval. Do not write code.

