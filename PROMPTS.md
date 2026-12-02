> **Migration status (2026-11-15):** The active Windows/Linux React + TypeScript + Tauri 2 requirements and contract are in [UNIVERSAL_MIGRATION.md](docs/UNIVERSAL_MIGRATION.md). That accepted specification supersedes Kali-only, GTK/Relm4 and old milestone requirements below. Historical proposals below are retained for measurement semantics and design rationale; they are not claims of implemented features. Actual progress is in [IMPLEMENTATION_CHECKLIST.md](IMPLEMENTATION_CHECKLIST.md).

# Reusable Coding-Agent Prompts

These prompts are adapted to this native Rust/Kali Linux project. They are instructions for future agent runs, not proof that the tasks have been performed. Before using any prompt, follow AGENTS.md and inspect the current repository.

## 1. PRD Creation

You are a senior Product Manager and Software Architect. Create or revise PRD.md for the Kali Linux System Health Dashboard using the approved project goal and existing source documents. Include problem, value proposition, target users, journeys, user stories, functional and non-functional requirements, screens, permissions, data requirements, integrations, states, MVP/out-of-scope and success criteria. Do not write application code. Avoid unnecessary features. Label assumptions and decisions requiring approval.

## 2. Design Specification

Read PRD.md and the supplied dashboard reference image. Create or revise DESIGN.md as the source of truth for visual and interaction design. Define dark visual direction, color tokens, typography, spacing, reusable GTK components, navigation, states, interactions, resizing, accessibility and page layouts. Avoid generic SaaS design and decoration. Do not write code.

## 3. Architecture Specification

Read PRD.md and DESIGN.md. Create or revise ARCHITECTURE.md defining the Rust + GTK4/Relm4 desktop architecture, collectors, data flow, folder structure, optional persistence, internal interfaces, permissions, error handling, security, testing and packaging. Prefer a simple modular monolith. Do not introduce a web backend, microservices or external services without approval. Do not write code.

## 4. Database Specification

Read PRD.md and ARCHITECTURE.md. Create or revise DATABASE.md for only the local persistence actually required. Define database choice, tables, columns/types, keys, relationships, constraints, indexes, ownership, sensitive data, migrations, retention and recovery. The live dashboard must work without a database. Do not create accounts or remote database infrastructure. Do not write application code.

## 5. API and Internal Contract Specification

Read PRD.md, ARCHITECTURE.md and DATABASE.md. Create or revise API.md defining typed internal contracts among collectors, coordinator, metrics, attribution, history and UI. There is no REST API in the MVP. If a privileged helper is approved later, specify its narrow local IPC protocol and authorization. Define validation, errors, timeouts, resource bounds and privacy. Do not write code.

## 6. AGENTS.md / Coding Rules

Read all source-of-truth documents. Create or revise AGENTS.md with rules for repository inspection, Rust quality, GTK main-thread safety, modularity, telemetry accuracy, performance, permissions, dependencies, testing, documentation and focused Git changes. Require agents to inspect existing code, preserve user changes, avoid unrelated rewrites, never invent readings and report tests honestly. Do not write application code.

## 7. Implementation Planning

Read PRD.md, DESIGN.md, ARCHITECTURE.md, DATABASE.md, API.md, AGENTS.md, DATA_SOURCES.md, SECURITY_MODEL.md and TEST_PLAN.md. Create or revise IMPLEMENTATION_PLAN.md with small ordered phases. For each phase include goal, tasks, likely files, prerequisites, data/API changes, tests and completion criteria. Build the foundation before dependent features. Do not write application code. End with the recommended first task.

## 8. Project Setup

You are a senior Rust/Linux desktop engineer. Read PRD.md, DESIGN.md, ARCHITECTURE.md and AGENTS.md. Inspect the repository and user changes before modifying files. Initialize only the approved Rust + GTK4/Relm4 foundation, directory structure, configuration, styling tokens, reusable shell, development scripts and formatting/lint/test workflow. Do not implement monitoring features yet. Do not add unnecessary packages or secrets. Verify the app builds and runs on the target Kali environment. Report files created, commands run, actual test results and approval-required decisions.

## 9. Feature Development

Follow PRD.md, DESIGN.md, ARCHITECTURE.md, DATABASE.md, API.md, AGENTS.md and relevant data/security docs. Implement only this approved task: [TASK / FEATURE]. First inspect relevant code and dependencies, then state a concise approach. Reuse existing patterns, handle loading/empty/error/permission/stale states, validate data, add tests and keep changes focused. Do not silently change requirements. Stop and ask if a blocking ambiguity exists. Report files changed, tests actually run, results and remaining issues.

## 10. Database and Backend Connection

This is a local desktop app, not a conventional web backend. Follow DATABASE.md, ARCHITECTURE.md, API.md and AGENTS.md. Implement only the approved local persistence and history services. Configure SQLite securely if approved, create migrations, validate settings and samples, handle transactions and retention, keep DB work off the UI thread and test failures. Live monitoring must continue if persistence fails. Do not add a server or credentials. Report migrations, services, tests and issues.

## 11. Authentication and Authorization

Read ARCHITECTURE.md, SECURITY_MODEL.md, API.md and AGENTS.md. This project has no application signup/login or account system. Do not add web authentication. Implement only the approved OS-permission and optional privileged-operation model. Keep the app unprivileged by default, validate every helper operation, use the approved OS authorization mechanism and test unauthorized/forbidden cases. Never run the entire GUI as root or expose secrets. Report the capability boundary and tests.

## 12. MCP Connection

Required MCP capability: [MCP SERVER / PURPOSE]. Determine what tools/resources it exposes, whether this project needs them, required permissions and credentials. Follow AGENTS.md and the project architecture. Configure only the minimum needed for the coding environment; do not add MCP functionality to the runtime app unless explicitly approved. Never commit credentials. Verify connectivity and report manual approval steps.

## 13. External API or Service Integration

Service: [SERVICE / PURPOSE]. First determine whether it is genuinely required by PRD.md; the baseline application has no remote service dependency. If approved, follow API.md, ARCHITECTURE.md and AGENTS.md. Implement secure configuration, validated operations, timeouts, safe retries, privacy-conscious logs and success/failure tests. Do not add unrelated functionality or expose credentials. If no requirement exists, explain why integration should not be added.

## 14. Testing and QA

Read PRD.md, API.md, ARCHITECTURE.md, DATA_SOURCES.md, SECURITY_MODEL.md, TEST_PLAN.md and current implementation. Create and execute tests for core user journeys, metric calculations, source parsing, permission restrictions, filesystem races, cancellation, unsupported sensors, loading/empty/error states, persistence failures and performance. Prioritize critical paths. Investigate failures rather than masking them. Report actual commands, pass/fail results, bugs, severity and fixes recommended.

## 15. Debugging and Root Cause

Problem: [ERROR / BUG / LOG / SCREENSHOT]. Follow AGENTS.md. Reproduce or trace the issue, inspect relevant code and dependencies, determine the root cause using evidence, explain it, make the smallest correct fix and run regression tests. Do not randomly patch, hide errors, weaken validation, remove tests or change unrelated behavior. If evidence is insufficient, state exactly what is missing. Report root cause, files changed, test results and remaining risk.

## 16. Security Audit and Hardening

Audit the current project against ARCHITECTURE.md, API.md, SECURITY_MODEL.md and AGENTS.md. Review filesystem traversal, symlinks, process/PID races, shell execution, privilege boundaries, unsafe Rust, dependencies, logging, persistent data and denial-of-service/resource-exhaustion risks. Prioritize exploitable high-impact findings. Fix only justified issues, preserve functionality and test each fix. Never add broad root execution or expose secrets. Report findings by severity, fixes, tests and remaining risk.

## 17. Code Review and Refactoring

Review the current implementation against all project source-of-truth documents. Look for incorrect telemetry logic, architecture violations, races, duplicated code, poor error handling, unnecessary dependencies, UI-thread blocking, unbounded queues/history and security issues. Fix only clearly justified problems. Do not rewrite working code for style alone. Run relevant tests and report findings, changes, tests and remaining technical debt.

## 18. Deployment and Production Setup

Follow ARCHITECTURE.md, DATABASE.md, SECURITY_MODEL.md and AGENTS.md. Prepare a Kali/Debian-compatible build and package. Verify dependencies, reproducibility, installation/uninstallation, permissions and launch as a normal user. Do not add hosting, a domain, HTTPS or remote database unless the architecture changes through approval. Do not commit secrets or destroy user data. Report package/build commands, verification results and manual steps.

## 19. Production Monitoring and Maintenance

For this local desktop app, focus on application diagnostics rather than remote server monitoring. Measure crashes, collector failures, stale data, startup time, idle CPU/RAM, scan duration, memory growth and persistence errors. Avoid collecting unnecessary system details or sending telemetry externally. Use bounded local logs and actionable diagnostics. Report what is measured, privacy implications, thresholds selected from evidence and remaining gaps.

## 20. Final Production Audit

Audit the full implementation against PRD.md, DESIGN.md, ARCHITECTURE.md, DATABASE.md, API.md, AGENTS.md, DATA_SOURCES.md, SECURITY_MODEL.md and TEST_PLAN.md. Verify actual behavior, not just code presence. Check metric correctness, all core user journeys, permissions, filesystem safety, UI consistency, accessibility, startup, idle/active overhead, tests, packaging and documentation. Do not make risky changes automatically. End with READY, READY WITH WARNINGS or NOT READY, findings by severity, required fixes, tests actually performed and anything requiring manual verification.

