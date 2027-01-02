// Command line help and options. Part of ../finish-push.mjs.

export function usageText() {
  return `Usage:
  ant finish-push.mjs <audit|push|ci|clean> [options]

Subcommands:
  audit                      Read-only status, hygiene check, and build/log/worktree cleanup audit.
  push                       Pre-check, stage, commit with title/summary, push, and cleanup audit.
  ci                         Wait for GitHub Actions runs on a commit (exit 0 pass, 1 fail, 3 pending/none).
  clean                      Delete user-approved categories (--builds, --logs, --worktrees, --all).

Push Options:
  --repo <dir>               Target repository directory (default: cwd)
  --title <text>             Commit title / GitHub change name (required when committing changes)
  --body <text>              Commit description paragraph (repeatable)
  --bullet <text>            Change bullet formatted as "- <text>" (repeatable; PS 5.1 friendly)
  --message-file <path>      Read full UTF-8 commit message from file (line 1 = title, rest = body)
  --path <p>                 Stage only specific path(s) (repeatable; default stages all non-ignored)
  --paths <a,b,...>          Comma-separated paths to stage
  --no-stage                 Commit only already-staged changes
  --remote <name>            Remote name (default: tracked upstream remote or origin)
  --branch <name>            Branch to push (default: current branch)
  --skip-hygiene             Skip external Tesla hygiene (built-in secret blocklist still runs)
  --strict-hygiene           Fail push on hygiene warnings as well as errors
  --strict-email             Fail push if git user.email is not a @users.noreply.github.com address
  --test                     Run prebuilt tesla run --changed --json before committing/pushing
  --pr                       Create (or link existing) GitHub PR via gh CLI on feature branches
  --pr-base <branch>         Target base branch for --pr (optional; defaults to repo default)
  --pr-draft                 Open the --pr pull request as a draft
  --clean-builds             Opt-in post-push surgical build cleanup (only if requested upfront)
  --clean-logs               Opt-in post-push untracked log cleanup (only if requested upfront)
  --clean-worktrees          Opt-in post-push clean worktree cleanup (only if requested upfront)
  --clean-all                Shorthand for --clean-builds --clean-logs --clean-worktrees
  --dry-run, -n              Preview without mutating Git or disk
  --json                     Emit compact JSON to stdout

CI Options:
  --commit <sha>             Commit SHA or ref to check (default: HEAD)
  --timeout <seconds>        Max wait in positive integer seconds (default: 110)
  --repo <dir>               Target repository directory (default: cwd)
  --remote <name>            Remote name (default: tracked upstream remote or origin)
  --json                     Emit compact JSON to stdout

Clean Options:
  --repo <dir>               Target repository directory (default: cwd)
  --builds                   Clean Rust target/debug + release intermediates + untracked build caches
  --logs                     Clean untracked *.log and temp log files inside the repo
  --worktrees                Remove verified-clean, remote-pushed secondary worktrees + prune
  --all                      Shorthand for --builds --logs --worktrees
  --dry-run, -n              Preview exact deletions without modifying disk
  --json                     Emit compact JSON to stdout`;
}

export function parseArgs(argv) {
  const opts = {
    subcommand: "",
    repo: process.cwd(),
    title: "",
    bodies: [],
    bullets: [],
    messageFile: "",
    paths: [],
    noStage: false,
    remote: "",
    branch: "",
    commit: "",
    timeoutSecs: 110,
    skipHygiene: false,
    strictHygiene: false,
    strictEmail: false,
    runTests: false,
    createPr: false,
    prBase: "",
    prDraft: false,
    cleanBuilds: false,
    cleanLogs: false,
    cleanWorktrees: false,
    dryRun: false,
    json: false,
    help: false,
  };

  const valueFlags = new Set([
    "--repo",
    "--title",
    "--body",
    "--bullet",
    "--message-file",
    "--path",
    "--paths",
    "--remote",
    "--branch",
    "--commit",
    "--timeout",
    "--pr-base",
  ]);

  const raw = argv.slice(2);
  for (let i = 0; i < raw.length; i++) {
    let token = raw[i];
    let inlineVal = null;
    if (token.startsWith("--") && token.includes("=")) {
      const eq = token.indexOf("=");
      inlineVal = token.slice(eq + 1);
      token = token.slice(0, eq);
    }

    const nextVal = () => {
      if (inlineVal !== null) return inlineVal;
      if (i + 1 >= raw.length) {
        throw new Error(`Missing value for flag: ${token}`);
      }
      return raw[++i];
    };

    if (token === "--help" || token === "-h") {
      opts.help = true;
    } else if (token === "--dry-run" || token === "-n") {
      opts.dryRun = true;
    } else if (token === "--json") {
      opts.json = true;
    } else if (token === "--no-stage") {
      opts.noStage = true;
    } else if (token === "--skip-hygiene") {
      opts.skipHygiene = true;
    } else if (token === "--strict-hygiene") {
      opts.strictHygiene = true;
    } else if (token === "--strict-email") {
      opts.strictEmail = true;
    } else if (token === "--test") {
      opts.runTests = true;
    } else if (token === "--pr") {
      opts.createPr = true;
    } else if (token === "--pr-draft") {
      opts.prDraft = true;
    } else if (token === "--builds" || token === "--clean-builds") {
      opts.cleanBuilds = true;
    } else if (token === "--logs" || token === "--clean-logs") {
      opts.cleanLogs = true;
    } else if (token === "--worktrees" || token === "--clean-worktrees") {
      opts.cleanWorktrees = true;
    } else if (token === "--all" || token === "--clean-all") {
      opts.cleanBuilds = true;
      opts.cleanLogs = true;
      opts.cleanWorktrees = true;
    } else if (valueFlags.has(token)) {
      const val = nextVal();
      if (token === "--repo") opts.repo = val;
      else if (token === "--title") opts.title = val;
      else if (token === "--body") opts.bodies.push(val);
      else if (token === "--bullet") opts.bullets.push(val);
      else if (token === "--message-file") opts.messageFile = val;
      else if (token === "--path") opts.paths.push(val);
      else if (token === "--paths") {
        for (const p of val.split(",").map((s) => s.trim()).filter(Boolean)) {
          opts.paths.push(p);
        }
      } else if (token === "--remote") opts.remote = val;
      else if (token === "--branch") opts.branch = val;
      else if (token === "--commit") opts.commit = val;
      else if (token === "--timeout") {
        if (!/^\d+$/.test(val.trim())) {
          throw new Error(`Invalid --timeout value '${val}': must be a positive integer number of seconds.`);
        }
        const parsed = Number(val.trim());
        if (!Number.isSafeInteger(parsed) || parsed <= 0) {
          throw new Error(`Invalid --timeout value '${val}': must be a positive integer number of seconds.`);
        }
        opts.timeoutSecs = parsed;
      } else if (token === "--pr-base") opts.prBase = val;
    } else if (token.startsWith("-")) {
      throw new Error(`Unknown flag: ${token}`);
    } else if (!opts.subcommand) {
      opts.subcommand = token.toLowerCase();
    } else {
      throw new Error(`Unexpected positional argument: ${token}`);
    }
  }

  return opts;
}
