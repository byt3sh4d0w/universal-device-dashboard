# BRAIN.md — Project Brain Protocol

## Purpose

The project brain is the persistent, Markdown-based knowledge layer for the Kali Linux System Health Dashboard. Use it proactively to preserve durable requirements, architectural decisions, constraints, and lessons that are difficult to reconstruct from code alone.

**This file defines the contract; it is not the brain data itself.** The actual brain data lives at the location resolved by the brain CLI.

## Absolute rule: never hand-edit brain data

All brain reads and writes **must** go through the brain CLI. Never manually edit, create, or delete files inside the resolved brain directory. Manual edits can silently break frontmatter, page indexing, or the timeline that records why a page's understanding changed.

- Read using `brain` read subcommands.
- Write using `brain` write subcommands.
- Do not invent a validator; correctness is enforced by using the CLI correctly.
- If you find yourself opening a brain data file in an editor, stop and use a CLI subcommand instead.

## CLI invocation

The CLI is a zero-dependency Node.js ESM script shipped with the `brain-page` skill:

```sh
node <brain-page-skill-bundle>/bin/brain.mjs <subcommand> [flags]
```

Resolve `<brain-page-skill-bundle>` to the installed `brain-page` skill directory. In the source repository, it may be `skills/brain-page/`. Run commands from the project root. For full command details:

```sh
node <brain-page-skill-bundle>/bin/brain.mjs help
```

The short command name `brain` below means this same CLI invoked through the installed wrapper/alias, if available. If no wrapper exists, use the full `node .../bin/brain.mjs` form.

## Where the brain lives

The CLI resolves the brain location. Do not guess the directory or create a second brain.

1. If `./.mindmux/preferences.json` exists, contains valid JSON, and has `brainRoot`, use that path. Relative paths resolve from the project root; absolute paths may point to an external sidecar.
2. Otherwise, the brain is `./brain`.
3. Missing, malformed, or absent preferences fall back to `./brain`.

Check the actual resolved location with:

```sh
brain brain-dir
```

The output identifies the resolved directory, the source of the resolution, and whether it exists or is populated.

## Start every task by reading the brain

For every new requirement, discussion, implementation, refactor, or debugging task:

1. Run `brain list-pages` to see the page index.
2. Read relevant active pages using `brain read-page <id>`.
3. Read relevant root pages using `brain read-root <slug>` when project-level context is relevant.
4. Prefer narrow reads over dumping every page. Treat `active` pages as current; include `draft` or `archived` pages only when explicitly needed.
5. If the brain is empty or the CLI/skill is unavailable, report that limitation honestly. Do not pretend to have read or written brain data.

## Capture durable knowledge immediately

The brain is part of normal project work, not a separate archive task.

- When a durable requirement, constraint, design choice, or insight settles in discussion or implementation, capture it promptly.
- Use a root page for project-wide positioning, architecture, stack, or roadmap.
- Use a knowledge page for a specific decision, concept, person, organization, or reference.
- Pure implementation details already evident from source code or git history do not belong in the brain.
- If no durable decision or insight emerged from a task, do not write merely for the sake of writing.
- When a prior conclusion is overturned, append a timeline entry with `kind: reversal`, or archive the page with a reversal summary when appropriate.
- Keep the body of brain content in the project's working language; retain technical identifiers and paths verbatim.

## Root pages

Root pages are optional, fixed project-level slots, created only when meaningful evidence-backed knowledge exists:

| Slug | File | Purpose |
|---|---|---|
| `background` | `background.md` | Goals, non-goals, motivation, target users |
| `architecture` | `architecture.md` | Layers, modules, architecture diagrams |
| `flow` | `flow.md` | End-to-end flows and sequence diagrams |
| `mindmap` | `mindmap.md` | Feature branches and project scope |
| `stack` | `stack.md` | Technology choices, rationale, open questions |
| `roadmap` | `roadmap.md` | Milestones and delivery plan |

Read a root page with `brain read-root <slug>`. Create or update one through stdin:

```sh
brain update-root <slug> < <authored-markdown-file>
```

The body must begin with an authored `# Title`. The CLI generates frontmatter and derives the title from that heading. Root pages have no timeline; their history is carried by git. Prefer Mermaid code blocks for architecture, sequence, mindmap, and roadmap visuals.

## Knowledge pages

Knowledge pages live under `brain/pages/` and represent one durable unit of knowledge. Each page has exactly one category:

- `project`
- `concept`
- `decision`
- `person`
- `organization`
- `reference`

Pages maintain two parts:

- **`compiled_truth`** — the current best understanding; it may be rewritten through the CLI.
- **Timeline** — an append-only chain of evidence. Existing timeline entries must never be modified or deleted.

Read pages with:

```sh
brain list-pages
brain read-page <id>
```

Create a page only after reading the `brain-page` skill's taxonomy and usage guidance:

```sh
brain create-page --id <kebab-case-id> --category <category> --title "<title>" [--tags a,b] [--status active] [--source "<source>"]
```

When updating a page's current understanding, use the atomic command that rewrites `compiled_truth` and appends a timeline entry together:

```sh
brain update-truth --id <id> < <new-compiled-truth-file>
```

Append evidence without rewriting current understanding:

```sh
brain append-timeline --id <id> --kind <kind> --summary "<summary>" [--source "<source>"] [--affects <page-id,page-id>]
```

Other supported maintenance commands include:

```sh
brain archive-page --id <id> [--reversal-summary "<summary>"]
brain set-tags --id <id> --tags a,b,c
brain reindex
brain lint-links
```

The timeline is append-only. If understanding changes, preserve the evidence trail; do not silently overwrite it. Use `brain update-truth` rather than editing page content directly.

## Wiki links

Reference other knowledge pages using `[[page-id]]`. Do not use a `refs` frontmatter field as a substitute. Only use wiki links for IDs confirmed in `brain/index.md`, page frontmatter, or trusted brain content.

When discussing a brain page in user-facing responses, prefer its confirmed `[[page-id]]` form and add a short natural-language explanation. Do not use wiki-link syntax for root-page slugs, file paths, ordinary terms, or unconfirmed IDs.

## Agent configuration wiring

Use the CLI to wire agent instructions. Do not manually add or edit generated brain blocks:

```sh
brain init
brain wire
brain wire --agent all
brain wire --agent claude-code,codex,opencode,cursor,pi
```

`brain init` ensures `BRAIN.md` exists, scaffolds the brain data only if the resolved location is empty, and wires the default agent files. The default `brain wire` targets `CLAUDE.md` and `AGENTS.md`; explicit agent choices are available. Wiring is idempotent and preserves user content outside its managed markers.

- Claude Code uses `CLAUDE.md`, including `@import ./BRAIN.md`.
- Codex, OpenCode, Cursor, and Pi use `AGENTS.md`.
- Use `brain wire` / `brain init` for changes to generated instruction blocks.

## Optional hooks

After verifying the CLI version and agent compatibility, hooks can inject a compact page-list snapshot at session start:

```sh
brain install-hooks
brain install-hooks --agent codex
brain uninstall-hooks
```

Claude Code uses `.claude/settings.json`; Codex uses `.codex/hooks.json` and has version/platform/trust requirements. Hooks are optional, read through the CLI, and never write brain data. They no-op when the brain is empty and should exit successfully on failure. Uninstall and reinstall hooks if the project is moved.

## Complete command mapping

| Need | CLI command |
|---|---|
| Resolve brain location | `brain brain-dir` |
| List pages | `brain list-pages` |
| Read a page | `brain read-page <id>` |
| Read a root page | `brain read-root <slug>` |
| Create a knowledge page | `brain create-page ...` |
| Rewrite current truth + append timeline atomically | `brain update-truth --id <id>` |
| Append timeline evidence | `brain append-timeline --id <id> ...` |
| Archive a page, optionally recording reversal | `brain archive-page --id <id> ...` |
| Change tags | `brain set-tags --id <id> --tags ...` |
| Create/update a root page | `brain update-root <slug>` |
| Rebuild index | `brain reindex` |
| Check wiki links | `brain lint-links` |
| Scaffold and wire | `brain init` |
| Wire agent instructions | `brain wire [--agent ...]` |
| Install optional hook | `brain install-hooks [--agent codex]` |

## Project-specific starting principles

For the Kali Linux System Health Dashboard, use the brain to preserve durable choices such as:

- The goal of fast, comprehensive Linux system visibility with low dashboard CPU and memory overhead.
- The distinction between directly measured metrics and inferred/estimated attribution; never present estimates as exact measurements.
- The chosen implementation stack and the evidence behind it.
- Security boundaries, permission requirements, and any decision to introduce privileged helpers or tracing.
- Performance budgets, collection intervals, data-retention limits, and user-approved scope.

These are examples of knowledge worth capturing, not claims that these decisions have already been written to the brain. Verify the current brain before relying on them.

UDD implementation milestones and verification evidence are recorded in the [foundation ledger](docs/UDD_2.0_FOUNDATION.md). The [implementation checklist](IMPLEMENTATION_CHECKLIST.md) tracks remaining acceptance work.

## When the brain tools are unavailable

Do not bypass the contract by manually editing brain files. Explain that the `brain-page` skill/CLI needs to be installed or located, then continue only with work that does not require a brain read/write. Never claim a brain read, write, hook installation, or wiring succeeded unless the CLI reports success.
