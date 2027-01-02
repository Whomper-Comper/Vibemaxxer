---
name: bug-hunt
description: >-
  Find and fix bugs and slow code in a project, then verify. Use for "optimize and
  bughunt" or hardening.
---

# Optimize and Bughunt

Work through to the end without asking about each change. This does not allow a push or an EXE build.

## 1. Before changing anything

- Check `git status` and recent commits, and keep the user's unrelated changes apart from yours.
- Get an overview with `radiant map .`. As needed: `radiant watch --only-alerts`, `pharos env .`, `pharos doctor .`, `magnetar ps`, `magnetar ports list`, and `tesla roll <log>` for long logs.
- Run the checks once to compare with later: `tesla run .`, or the tests of the part in question. On a clean tree, `--changed` has nothing to run.

## 2. What to look for

Defects that matter and can be triggered. No speculative rewrites.

1. **Correctness**: null or empty paths, off-by-one errors, swallowed errors, unhandled rejections, Windows paths and PowerShell 5.1 quoting, invalid state changes.
2. **Concurrency and leaks**: races, unclosed handles, sockets or timers, unbounded caches, child processes or ports left behind.
3. **Security and data**: unchecked input, path traversal, shell injection, leaked secrets, non-atomic writes where corruption matters.
4. **Speed**: O(n²) hot paths, repeated I/O or parsing, blocking calls in async code, excessive allocations. Optimize only clear or measured bottlenecks.

## 3. Fix, verify, report

- Fix root causes, and add or update a test for every confirmed bug.
- Run `tesla run . --mode full --strict` (or the stack's own checks) and read the whole `git diff`.
- Claim a speedup only with real timings from before and after.
- Report briefly: bugs fixed, optimizations with their timings, check results, remaining risks.
