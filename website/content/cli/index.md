---
title: Which Command?
subtitle: Find the right command for what you want to do.
category: Commands
icon: compass
---

The plain output is short and made for agents and people alike. `--json` is for scripts.

| You want to | Command |
| --- | --- |
| Check the whole setup | `vibemaxxer status` |
| Install or update rules, skills, hooks and playbooks | `vibemaxxer sync` |
| Get to know a repository | `radiant map .` |
| See what changed | `radiant diff .` |
| Find unfinished work in all repositories | `radiant watch --only-alerts` |
| Collect the facts for a handoff | `radiant trail .` |
| Test what you changed | `tesla run . --changed` |
| Test everything before a push | `tesla run . --mode full --strict` |
| Find secrets, personal paths and broken links | `tesla hygiene .` |
| Shorten a long log | `tesla roll build.log` |
| Compare `.env` with its example | `pharos env .` |
| Check toolchains and settings | `pharos doctor .` |
| Check the installed agent files | `pharos sync-status` |
| See what every chat loads | `pharos tokens .` |
| Wait for a server, a log line, a file or a program | `magnetar wait port 3000` |
| See programs running from your projects | `magnetar ps` |
| See or free a port | `magnetar ports list`, `magnetar ports kill --port 3000` |
| Find out who holds a folder open | `magnetar locks <path>` |
| Free disk space | `magnetar audit --scope all`, then `magnetar clean` |
| Prepare a project for every agent | `dyson setup` |
| Update the list of projects | `dyson sync`, then `dyson validate` |
| Look at a server | `chompzilla status`, `chompzilla logs <service>` |
| Look into a database | `chompzilla db <file>` |
| Commit and push | `finish-push push --title "..."` |
| Check GitHub Actions | `finish-push ci` |
| Find duplicate files | `czkawka-lite-cli scan dup --dir <folder>` |

::: tip Not Installed Yet?
The Rust commands also run from the repository:
`cargo run --quiet --manifest-path "$env:USERPROFILE\Downloads\Vibecode-QOL\utils\<tool>\Cargo.toml" -- <arguments>`
:::
