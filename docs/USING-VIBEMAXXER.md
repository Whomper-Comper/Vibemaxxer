# Using Vibemaxxer

For coding agents: the installed commands and how to use them in any project. To change Vibemaxxer itself, read [TOOLKIT-GUIDE.md](./TOOLKIT-GUIDE.md).

- **Read the plain text.** It is the default and written for you. `--json` is for scripts that parse the result and costs 2 to 8 times as many tokens: `radiant map` 1,941 as text, 6,268 as JSON; `dyson list` 530 and 4,148; `magnetar ports list` 1,042 and 2,155; `radiant watch --only-alerts` 346 and 1,207.
- **Preview first.** Commands with `--dry-run` change or delete something. So do `chompzilla run`, `dyson set-profile`, `radiant trail --write` and `tesla init`. Everything else only reads.
- `[dir]` is the current folder unless you name another. Less common options: `<command> --help`.

## tesla: test a project, check for secrets, shorten logs

```text
tesla run [dir]                  Rust, ANT, Node/pnpm, Python, Agent-Instructions and .tesla.toml checks
    --changed                    only what changed in Git, and the crates that depend on it: the everyday check
    --mode quick|standard|full   syntax and types | tests and linters (default) | also formatting, no-default-features
    --strict                     warnings fail too; before a push: --mode full --strict
    --only <a,b>                 stacks: rust, ant, node, python, agent_instructions, custom
    --skip <a,b>                 kinds: fmt, clippy, lint, test, typecheck, hygiene
    --filter <text>              only targets whose path contains the text
    --fail-fast  --no-hygiene  --timeout <seconds>  --verbose  --max-lines <25>
tesla hygiene [dir] [--strict]   secrets, personal paths, broken links, library.json
tesla detect [dir]               lists what `run` would check
tesla init [dir] [--force]       writes a starter .tesla.toml
tesla roll [file|-] [--budget 80] [--context 2] [--keep-external]    shortens a log to its errors
tesla log-stats [file|-]         counts errors and warnings, lists the most repeated lines
```

- Exit codes: 0 passed, 1 failed, 2 wrong usage. An unknown stack, or an `--only` or `--filter` that matches nothing, is wrong usage; the message names the stacks that were found.
- `NO CHECKS` (exit 0) means that nothing ran, for example `--changed` on a clean tree. Do not report it as a pass.
- Only failed checks show output, without library frames and with repeats folded to `[×N]`.
- Tesla refuses to build EXEs and ends programs that hang. `tesla:ignore` in a line exempts it from hygiene.

## radiant: understand repositories

```text
radiant map [dir] [--budget 120] [--depth 4] [--no-symbols] [--no-git]    files, stacks, docs, symbols, Git
radiant diff [dir]               staged, unstaged, untracked and unpushed changes
radiant watch --only-alerts      unfinished work in every local repository: changes, unpushed commits, stashes,
                                 worktrees, detached HEAD, a Git address that is not GitHub noreply
    --root <dir>…  --library <file>  --no-default-roots  --with-sizes  --fail-on-alerts
radiant trail [dir] [--write <file>] [--force] [--no-ports]    facts for a handoff: Git, new TODOs, ports,
                                 untracked files sorted into safe to delete and ask first
```

## pharos: check the setup (read-only)

```text
pharos env [dir]                 .env against .env.example, without values; exit 1 on findings
pharos doctor [dir] [--scan-library]    toolchains, Git address, MCP paths, .venv health
pharos sync-status               installed agent files against the repository; exit 1 if they differ
pharos tokens [dir] [--top 10]   what each agent loads into every conversation
    --agent antigravity|claude|all    for all but `env`; default: every agent found
```

## magnetar: wait, programs, ports, disk space

```text
magnetar wait port <port>                          something listens on it
magnetar wait url <address> [--text <text>]        it answers with a status below 400 (and contains the text)
magnetar wait log <file> <text> [--fail <text>]    the text appears; the --fail text ends it early as failed
magnetar wait file <path>                          the file or folder exists
magnetar wait exit <pid or program name>           the program has ended
    --timeout <110>  --gone                        --gone: until the port is free or the file is gone
magnetar ps [project]                              programs running from project folders
magnetar ps <project> --stop [--dry-run]           stops them, never agents, editors, terminals or Windows
magnetar ports list [--port <n>] [--project <text>] [--all]    --all also lists the ports of Windows itself
magnetar ports check <port>…                       exit 0 if all are free, 1 if not
magnetar ports kill --port <n> | --pid <n> [--no-tree] [--dry-run]    refuses system programs
magnetar locks <path>                              who holds a file or folder open; exit 1 if anyone does
magnetar audit [--scope repo|gemini|caches|all] [--repo <dir>] [--active-conv <id>]
magnetar clean [same options] <categories> [--dry-run]
    --tier1 (= --builds --logs --caches)  --gemini-media  --gemini-scratch  --gemini-backups
    --cargo-cache  --shader-cache
```

- Use `wait` instead of `sleep` loops. It prints one line. Exit codes: 0 ready, 1 failed, 2 wrong usage, 3 timed out.
- `clean` deletes nothing without a category. It always keeps release EXEs and DLLs, `.git/`, `.env`, `access-policy.toml`, chats, plans and agent settings.

## chompzilla: servers and databases

```text
chompzilla status                                  load, memory, disk, services that run or failed
chompzilla logs <service> [--lines 60] [--grep <text>] [--since "1 hour ago"]
chompzilla run "<command>"                         runs it on the server; `-` reads a script from standard input
chompzilla db <file> ["<SELECT …>"] [--limit 30]   read-only SQLite; without SQL: tables, columns, row counts
chompzilla db server:/path/on/server.db ["<SELECT …>"]
    --project <folder>  --timeout <100>  --full    --full: no shortening
```

The server is described in the `.env` of the project (`--project`, default: current folder) as `DEPLOY_HOST`, `DEPLOY_USER`, `DEPLOY_PORT` and `DEPLOY_SSH_KEY_PATH`, or `SSH_HOST`, `SSH_USER`, `SSH_PORT` and `SSH_KEY_PATH`; otherwise in the `.env` of the Vibemaxxer repository. The output never shows the address, user or key, and masks passwords and tokens.

## dyson: the projects folder

```text
dyson setup [folder] [--dry-run]    writes AGENTS.md, CLAUDE.md and t3.json where they are missing
dyson sync [--dry-run] [--prune] [--refresh-profiles]    updates library.json; --prune drops deleted projects
dyson validate                      exit 0 if library.json is sound
dyson list [--group <id>]
dyson set-profile --id <group/project> --name <name> --cmd <command> [--args <arg>]… [--cwd <subfolder>]
                  [--url <address>] [--mode console|gui-window|open-folder] [--make-default]
dyson relocate --to <dir> [--dry-run]    moves the projects folder, leaving a link at the old path
```

## finish-push, vibemaxxer, czkawka-lite-cli

```text
finish-push audit                   Git state, hygiene, and what could be cleaned up
finish-push push --title "<title>" --bullet "<change>"… [--test] [--pr] [--clean-builds] [--dry-run]
finish-push ci [--commit <sha>] [--timeout <seconds>]    waits for GitHub Actions: 0 passed, 1 failed,
                                    3 still running or nothing started
finish-push clean --builds|--logs|--worktrees|--all [--dry-run]
vibemaxxer status                   the whole setup at a glance; exit 1 if something needs fixing
vibemaxxer sync [--agent antigravity|claude|all] [--dry-run]    installs rules, skills, hooks, playbooks
vibemaxxer ping "<message>"         Discord message to the user, only when they ask for one
czkawka-lite-cli scan dup|empty-folders|empty-files|temp --dir <folder>… [--exclude <text>]… [--out <file>]
```

Push and clean only when the user asked; before `clean`, tell them sizes and paths. What the safety guard lets through: [hooks.md](../website/content/agent/hooks.md). Playbooks for bigger jobs: `%USERPROFILE%\.vibemaxxer\actions\` ([list](../actions/README.md)).

## If a command is not installed

```powershell
cargo run --quiet --manifest-path "$env:USERPROFILE\Downloads\Vibecode-QOL\utils\<tool>\Cargo.toml" -- <arguments>
ant "$env:USERPROFILE\.vibemaxxer\scripts\<finish-push|chompzilla|vibemaxxer>.mjs" <arguments>
```

Dyson is in `utils\project-library` and needs `--bin dyson` before the `--`. Do not use `cargo build --release` unless the user asked for an EXE.
