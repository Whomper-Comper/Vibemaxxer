---
name: universal-test
description: >-
  Test a repo with Tesla (Rust, ANT, Node, Python): tests, linters, secrets, links. Also
  shortens long logs.
---

# Testing with Tesla

```powershell
tesla run . --changed                # everyday check: only what changed
tesla run . --filter utils/          # one folder, or one stack: --only rust,ant
tesla run . --mode quick             # syntax, types and hygiene
tesla run . --mode full --strict     # before a push or when finishing something big: adds formatting, warnings fail
tesla hygiene .                      # only secrets, personal paths, rules size, links, library.json
tesla detect .                       # lists what `run` would check
tesla roll build.log --budget 60     # cuts a long log down to its errors (also reads a pipe)
tesla log-stats build.log            # counts errors and warnings, lists the most repeated lines
```

- **`NO CHECKS`** means nothing ran, for example `--changed` on a clean tree. Never report it as passed.
- **Exit codes**: 0 passed or nothing to run, 1 failed, 2 wrong usage. An unknown stack, or an `--only` or `--filter` that matches nothing, is wrong usage; the message names the stacks that were found.
- `--only ant` covers everything ANT runs, including Agent-Instructions and custom checks.
- Failed checks already show a shortened log. Use `--verbose` only when you need the raw one.
- Skip Tesla for questions, planning and small text edits.
- Tesla refuses to build EXEs.
- Not installed? `cargo run --quiet --manifest-path "$env:USERPROFILE\Downloads\Vibecode-QOL\utils\tesla\Cargo.toml" -- run .`

**Waiting for a server or a log**: use `magnetar wait port 3000`, `magnetar wait url http://localhost:3000` or `magnetar wait log dev.log "ready" --fail "error:"`, not a loop with `sleep`. Exit 0: ready, 1: failed, 3: timed out (`--timeout`, default 110 seconds).

## Tests worth writing

1. Real behaviour and edge cases: error paths, Windows paths and quoting, data that survives saving and loading, command line flags. Not trivial getters.
2. Temporary folders (`tempfile`, `os.tmpdir()`), and child processes that always end (Job Objects, cleanup), so that no test changes the computer or leaves programs running.
3. No real secrets or user names: `YOUR_USER`, `testuser`, `192.0.2.x`, or `// tesla:ignore` on the line.
4. `tesla init .` only if a repo needs its own checks or `ignore_paths` in `.tesla.toml`.
