---
title: Dyson
subtitle: Keeps the list of your projects up to date and prepares a project for every coding agent.
category: Commands
icon: folder-tree
---

Dyson manages `%USERPROFILE%\Downloads\Projects\library.json`, which every Vibemaxxer tool and coding agent shares. The window app that reads the same file is [Project Library](/gui/launcher).

Plain text is the default. `list` and `setup` also accept `--json` for scripts.

## Prepare a Project

- ⚡ `dyson setup` adds `AGENTS.md`, `CLAUDE.md` and `t3.json` where they are missing (default: the current folder)
- ⚡ `dyson setup "D:\Projects\tools\my app" --dry-run` previews the files and commands without writing anything

Existing files are never changed. Drafts only use facts seen in `library.json`, the project's README and its files. Values and arguments that look like secrets are left out with a note.

In T3 Code, the commands from `t3.json` appear under **From t3.json** in the project's action menu, and each restores the folder and changed variables afterwards.

## Keep the List Up to Date

- ⚡ `dyson sync --dry-run` previews changes before updating `library.json`
- ⚡ `dyson sync` reads project folders into `library.json` while keeping your launch profiles and pins
- ⚡ `dyson sync --prune` also drops projects whose folder is gone
- ⚡ `dyson sync --refresh-profiles` refreshes detected launch profiles
- ⚡ `dyson validate` exits with `0` if `library.json` is sound
- ⚡ `dyson list [--group <id>]` lists registered projects

Put an empty `.libraryignore` file inside a folder to have `dyson sync` skip it. Keep secrets out of `library.json`.

## Launch Profiles and Moving the Folder

- ⚡ `dyson set-profile --id <group/project> --name <name> --cmd <command> [--args <arg>...] [--cwd <subfolder>] [--url <address>] [--mode console|gui-window|open-folder] [--make-default]` adds or updates how a project starts
- ⚡ `dyson relocate --to <dir> [--dry-run]` moves the whole projects folder on the same drive and leaves a link at the old path

`relocate` updates `library.json`, stops if a program is running from the folder, lists other files that still name the old path, and undoes the move if a step fails.

## Good to Know

- Older launcher names `project-sync` and `antigravity-sync` keep working after installation.
- The projects folder is found from `--root <dir>`, `VIBEMAXXER_PROJECTS_DIR` (or `ANTIGRAVITY_ROOT`), the nearest parent containing `library.json`, or `%USERPROFILE%\Downloads\Projects` (or `Downloads\Antigravity`).
