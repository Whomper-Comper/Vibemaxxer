# Agent Actions (`actions/`)

Reusable, self-contained **action playbooks** and **copy-paste starter prompts** that instruct your AI agent to execute high-leverage local maintenance tasks safely — always starting with a read-only `/plan` before moving, modifying, or deleting files.

Synced automatically to `%USERPROFILE%\.gemini\config\actions\` when you run `ant .\Agent-Instructions\scripts\sync.mjs` (or `sync.ps1`).

---

## Action Catalog

| Action Playbook | What It Does | Natural Antigravity Trigger | Default Mode |
| :--- | :--- | :--- | :--- |
| **[unify-antigravity-library.md](./unify-antigravity-library.md)** | Scans scattered coding projects across your PC, groups them into `%USERPROFILE%\Downloads\Antigravity\<group>\`, repairs broken `.venv`s / MCP configs / hardcoded paths, and syncs `library.json`. | *"unify my projects into Downloads\Antigravity"*, *"organize all my coding projects"* | Plan-first (`/plan`) |
| **[organize-project.md](./organize-project.md)** | Audits a single messy repository or project folder, proposes a clean minimal-churn layout (`git mv`), cleans up `README.md` / `AGENTS.md` / `.gitignore`, and triages uncertain files via `Delete-Request`. | *"organize this project"*, *"clean up this repo structure"*, *"declutter this project"* | Plan-first (`/plan`) |
| **[clean-computer-and-antigravity.md](./clean-computer-and-antigravity.md)** | Reclaims disk space safely across surgical Rust/JS/Python build artifacts (preserving compiled release `.exe`s), Windows/dev caches, Antigravity (`~/.gemini`) chat media/scratch/backups/worktrees, and optional local AI model caches. | *"clean up my computer"*, *"free disk space"*, *"clean antigravity files"* | Plan-first (`/plan`) |
| **[duplicate-and-tidiness-audit.md](./duplicate-and-tidiness-audit.md)** | Runs a strictly read-only duplicate file, empty folder/file, and stale `.bak` tidiness scan (via local `czkawka-lite-cli` if available, or portable Czkawka CLI), filters false positives, and presents grouped cleanup picks. | *"find duplicate files"*, *"run a czkawka audit"*, *"check for empty folders and duplicates"* | Read-only `/plan` |

---

## 3 Ways to Run an Action

1. **Natural language in any Antigravity chat** *(recommended)*:
   After syncing (`ant .\Agent-Instructions\scripts\sync.mjs`), lightweight progressive-disclosure skills (`antigravity-library`, `disk-cleanup`, `project-organizer`) automatically detect your intent and load the synced playbook from `%USERPROFILE%\.gemini\config\actions\`.
2. **Copy-paste a prompt**:
   Open any playbook above, copy one of the **Quick Prompts (Copy & Paste)** blocks at the top, and paste it into Antigravity or any other AI coding agent.
3. **Direct file reference**:
   Point your agent directly at a playbook file:
   ```text
   /plan Follow %USERPROFILE%\.gemini\config\actions\clean-computer-and-antigravity.md
   ```

---

## Companion Built-In Workflow Skills

These shorter day-to-day workflows already live as progressive-disclosure skills in [Agent-Instructions/skills/](../Agent-Instructions/skills/) and activate automatically on demand:

| Skill | When It Activates |
| :--- | :--- |
| **`antigravity-library`** | Ongoing `library.json` sync (`antigravity-sync.exe`) and routing full initial workspace unification to `unify-antigravity-library.md`. |
| **`bug-hunt`** | Structured local bug-hunting, optimization, and verification when you say *"optimize and bughunt"*. |
| **`docs-sync`** | Pre-push `README.md` + project `AGENTS.md` verification and post-push clean worktree removal. |
| **`project-bootstrap`** | Scaffolding a clean new repo (`README.md`, `AGENTS.md`, `.gitignore`, ANT or Python `.venv`). |
| **`session-handoff`** | Writing `HANDOFF.md`, deleting unambiguous temp files, and outputting an explained `Delete-Request`. |
| **`universal-test`** | Multi-stack tests, static hygiene & log compaction via `tesla` (`run`, `hygiene`, `roll`). |
| **`windows-exe-release`** | Explicit-request-only EXE/installer build and SHA-256 smoke-test checklist (Rule 3). |

---

## Adding Your Own Action

Create a new Markdown file `actions/<action-name>.md` following this structure, then run `ant .\Agent-Instructions\scripts\sync.mjs`:

```markdown
# Action: <Title>

> **Purpose:** <1-line summary of what this action accomplishes.>
> **Default Mode:** Plan-first (`/plan`) — inspect read-only and get explicit approval before modifying or deleting files.

## Quick Prompts (Copy & Paste)

### Full Run (Recommended — Plan First)
```text
/plan ...
```

---

## Agent Playbook (Instructions for the AI Agent)

### 1. Hard Safety Guardrails & Exclusions
### 2. Phase 1 — Read-Only Discovery & Measurement
### 3. Phase 2 — Categorized Plan & Tiered Approval
### 4. Phase 3 — Safe Execution
### 5. Phase 4 — Mandatory Verification
```

Note: `sync.mjs` and `sync.ps1` sync managed files from this directory per entry without wiping custom personal `.md` files you place directly in `%USERPROFILE%\.gemini\config\actions\`.
