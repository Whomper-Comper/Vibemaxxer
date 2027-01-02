# Project Library

Looks after the projects folder that all your coding agents share, by default `%USERPROFILE%\Downloads\Projects`. Two programs use the list of projects in its `library.json`:

- **`dyson`**: a command for you and your coding agents
- **`project-library`**: a Windows app that starts and stops your projects

## `dyson`

```powershell
# What is there, and is library.json sound?
dyson list
dyson list --group web-apps
dyson validate

# Read the folders into library.json; your launch profiles and pins stay
dyson sync --dry-run
dyson sync
dyson sync --prune              # also drops projects whose folder is gone

# Give a project the files coding agents need (default: the current folder)
dyson setup "D:\Projects\tools\my app" --dry-run
dyson setup "D:\Projects\tools\my app"

# Add or change how a project starts
dyson set-profile --id web-apps/my-app --name "Dev" --cmd ant --args dev --url http://localhost:3000 --make-default

# Move the whole projects folder
dyson relocate --to "D:\Projects" --dry-run
dyson relocate --to "D:\Projects"
```

People and agents read the plain text. `list` and `setup` also have `--json` for scripts; an agent would pay several times as many tokens for it.

The older names `project-sync` and `antigravity-sync` still work after installation.

### `dyson setup`

Adds the files that are missing and never changes one that exists:

| File | Contents |
| :--- | :--- |
| `AGENTS.md` | What the project is, its commands and its folders. A draft to complete |
| `CLAUDE.md` | Imports `AGENTS.md`, so Claude Code reads the same instructions |
| `t3.json` | The commands that run and test the project. T3 Code offers them in the project's action menu under "From t3.json", where one click imports each |

- The facts come from the project's entry in `library.json`, its README and its files. What cannot be seen there is left out.
- The commands work in Windows PowerShell 5.1 and in PowerShell 7. They put the folder and the variables they change back afterwards, because T3 Code uses the same terminal again.
- Variables and arguments that look like secrets are never copied. A note names what was left out and why.

### `dyson relocate`

Renames the folder on the same drive and leaves a link at the old path, so shortcuts, virtual environments and MCP settings keep working. It updates `library.json` and lists other files that still name the old path. It stops if a program is running from the folder, and undoes the move if a step fails.

## The app

- Shows your projects by group. Search with `/`, move with `↑` and `↓`, start or stop with `Enter`, sync with `F5`. Filters show only running, pinned or archived projects.
- Shows the output of running projects and opens their address in Firefox.
- Ends everything it started, child processes included, when you close the window.
- Notices changes to `library.json` within about a second.
- `LIBRARY | BOT PANEL` switches to the [Bot Control Panel](../local-bot-control-panel/README.md) for Discord bots on this computer or a server. `project-library --view bots` starts there.

The older name `antigravity-library` still works after installation.

## Where the projects folder is

The first match counts:

1. `--root <folder>`
2. `VIBEMAXXER_PROJECTS_DIR`, then `ANTIGRAVITY_ROOT` (older name)
3. the nearest folder with a `library.json`, looking up from the program and from the current folder (4 levels)
4. `%USERPROFILE%\Downloads\Projects`, then `%USERPROFILE%\Downloads\Antigravity` (older default)

The other tools use the same variables and default folders (`utils/toolkit-core`).

`dyson sync` skips a folder that contains an empty file named `.libraryignore`. Keep secrets out of `library.json`.

## Development

```powershell
cargo run --bin dyson -- list          # try it without installing
cargo test
cargo clippy --all-targets -- -D warnings
cargo check --no-default-features      # the app without the bot panel
```
