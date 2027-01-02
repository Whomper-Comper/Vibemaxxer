---
title: Tesla
subtitle: Tests and linters for any project, a scan for secrets and broken links, and shorter logs.
category: Commands
icon: shield-check
---

Tesla finds out by itself what a repository contains: Rust, ANT, Node or pnpm, Python, and checks of your own from `.tesla.toml`.

## Test a Project

- ⚡ `tesla run . --changed` checks only what changed, and what depends on it
- ⚡ `tesla run . --mode full --strict` checks everything, with formatting, and treats warnings as errors
- ⚡ `tesla run . --only ant` runs one kind of check: `rust`, `ant`, `node`, `python`, `agent_instructions` or `custom`
- ⚡ `tesla detect .` lists what would run
- ⚡ `tesla init .` writes a starter `.tesla.toml`

```text
tesla [PASS] 9 passed | hygiene clean (41.20s)
```

`NO CHECKS` instead of `PASS` means that nothing ran, for example because nothing changed. Only failed checks show their output, shortened to what matters.

## Scan for Problems

- ⚡ `tesla hygiene .` finds secrets, personal paths, broken links in Markdown files and mistakes in `library.json`

Write `tesla:ignore` in a line to leave it out.

## Shorten a Log

- ⚡ `tesla roll build.log --budget 60` cuts a log down to its errors and folds repeated lines
- ⚡ `tesla log-stats build.log` counts errors and warnings and lists the most frequent lines

Both also read from a pipe.

## Good to Know

- Light checks run beside one cargo command at a time, so a laptop stays usable. Compiling has its own, longer time limit.
- Programs that hang are ended together with everything they started.
- Tesla refuses to build EXEs.
- Exit codes: `0` passed, `1` failed, `2` wrong usage. A kind of check that does not exist here is wrong usage, and Tesla names the ones it found.
