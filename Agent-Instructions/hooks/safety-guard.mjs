// Asks before an agent pushes, destroys work or builds an EXE, and protects policy files.
// A push or pull request the user just asked for is let through (see user-approval.mjs).

import fs from "node:fs";
import path from "node:path";
import { APPROVAL_FOLDER, approvals } from "./user-approval.mjs";

const PROTECTED_WRITE_REASON =
  "Immutable Policy Guard: Agents cannot modify `access-policy.toml` or `discord-bot/.env`. Only the user edits these files.";

const APPROVAL_REASON = "Rule 2 Guard: only the user's own message can approve a push, so agents must leave these notes alone.";

function emit(obj) {
  process.stdout.write(JSON.stringify(obj) + "\n");
}

function normalizeCmdName(raw) {
  if (!raw) return "";
  const cleaned = raw.replace(/^["']|["']$/g, "");
  const parts = cleaned.split(/[\\/]/);
  const base = (parts[parts.length - 1] || "").toLowerCase();
  return base.replace(/\.(exe|cmd|bat|ps1|com)$/i, "");
}

const HEREDOC = /(?<!<)<<(-?)\s*(?:\\|(["']))?([A-Za-z_][\w-]*)\2?/g;
const RUN_BY_SHELL = /\b(?:bash|sh|zsh|dash|ksh|cmd|powershell|pwsh|ssh|eval|iex|invoke-expression)\b|\.(?:ps1|bat)\b/i;

// Removes the text of heredocs and PowerShell here-strings: it is data, and an apostrophe in
// it would otherwise hide every command that follows. Text that a shell runs, or that is
// written to a script, stays and is checked like any command.
function withoutInlineText(input) {
  const lines = input.split(/\r?\n/);
  const kept = [];
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const open = line.match(/@(["'])\s*$/);
    if (open) {
      const end = lines.findIndex((l, j) => j > i && l.trimStart().startsWith(`${open[1]}@`));
      if (end > 0 && !RUN_BY_SHELL.test(line) && !RUN_BY_SHELL.test(lines[end])) {
        lines[end] = `${line.slice(0, open.index)}''${lines[end].trimStart().slice(2)}`;
        i = end - 1;
        continue;
      }
    }
    kept.push(line);
    if (RUN_BY_SHELL.test(line)) continue;
    for (const [, dash, , word] of line.matchAll(HEREDOC)) {
      const end = lines.findIndex((l, j) => j > i && (dash ? l.replace(/^\t+/, "") : l) === word);
      if (end > 0) i = end;
    }
  }
  return kept.join("\n");
}

// Splits a shell command line into segments separated by unquoted ; | & { && || \n
// and returns tokens with quote metadata so quoted text (like commit messages)
// does not cause false positives.
function splitSegments(input) {
  const segments = [];
  let current = [];
  let buf = "";
  let inSingle = false;
  let inDouble = false;
  let tokenQuoted = false;
  let hasToken = false;

  const pushToken = () => {
    if (hasToken) {
      current.push({ value: buf, quoted: tokenQuoted });
      buf = "";
      tokenQuoted = false;
      hasToken = false;
    }
  };

  const pushSegment = () => {
    pushToken();
    if (current.length > 0) {
      segments.push(current);
      current = [];
    }
  };

  for (let i = 0; i < input.length; i++) {
    const ch = input[i];
    const next = input[i + 1];

    if (inSingle) {
      if (ch === "'" && next === "'") {
        buf += "'";
        i++;
      } else if (ch === "'") {
        inSingle = false;
      } else {
        buf += ch;
      }
      continue;
    }

    if (inDouble) {
      if ((ch === "`" || ch === "\\") && next === '"') {
        buf += '"';
        i++;
      } else if (ch === '"') {
        inDouble = false;
      } else {
        buf += ch;
      }
      continue;
    }

    if (ch === "'") {
      inSingle = true;
      tokenQuoted = true;
      hasToken = true;
      continue;
    }
    if (ch === '"') {
      inDouble = true;
      tokenQuoted = true;
      hasToken = true;
      continue;
    }

    if (ch === ";" || ch === "\n" || ch === "\r") {
      pushSegment();
      continue;
    }
    if (ch === "|" && next === "|") {
      pushSegment();
      i++;
      continue;
    }
    if (ch === "|") {
      pushSegment();
      continue;
    }
    if (ch === "&" && next === "&") {
      pushSegment();
      i++;
      continue;
    }
    // A block (`if (...) { git push }`), or `&` between two commands. At the start of a
    // command `&` is PowerShell's call operator, and `${x}` is a variable.
    if (!hasToken && (ch === "{" || (ch === "&" && current.length > 0 && /\s|^$/.test(next ?? "")))) {
      pushSegment();
      continue;
    }

    if (/\s/.test(ch)) {
      pushToken();
      continue;
    }

    buf += ch;
    hasToken = true;
  }

  pushSegment();
  return segments;
}

function inspectFinishPushArgs(scriptArgs, approved) {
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
    "--pr-base",
  ]);
  let sub = "";
  let isReadOnlyFlag = false;
  for (let i = 0; i < scriptArgs.length; i++) {
    const a = scriptArgs[i];
    if (valueFlags.has(a)) {
      i++;
      continue;
    }
    if (a === "--dry-run" || a === "-n" || a === "--help" || a === "-h") {
      isReadOnlyFlag = true;
      continue;
    }
    if (a.startsWith("-")) continue;
    if (!sub) sub = a;
  }
  if (isReadOnlyFlag || ["audit", "ci", "clean", "help"].includes(sub)) return null;
  // Approving a push does not approve deleting logs or worktrees.
  const extra = scriptArgs.some((a) => /^--(?:clean-)?(?:logs|worktrees|all)$/.test(a)) || (scriptArgs.includes("--pr") && !approved.pr);
  if (approved.push && !extra) return null;
  return "Rule 2 Guard: `finish-push.mjs push` commits and pushes to GitHub and requires explicit user authorization.";
}

// Words that can stand in front of a command.
const BEFORE_COMMAND = new Set(["", "&", ".", "if", "elif", "then", "else", "do", "while", "until", "time", "exec", "command", "sudo", "nohup", "env", "xargs"]);

/** A push that only adds commits. Forcing, deleting and mirroring need their own yes. */
const addsOnly = (args) => !args.some((a) => /^(?:--(?:force|delete|mirror|prune)|-[a-z]*[df]|\+|:.)/.test(a));

/** Returns why this command needs the user, or null. */
function checkSegment(tokens, approved, depth = 0) {
  if (!tokens.length || depth > 2) return null;

  let idx = 0;
  let first = "";
  for (; idx < tokens.length; idx++) {
    const { value, quoted } = tokens[idx];
    const captured = value.match(/^[A-Za-z_]\w*=\$\(([\s\S]+)\)$/); // OUT="$(git push)"
    if (captured) return inspectCommandLine(captured[1], approved, depth + 1)?.reason ?? null;
    first = quoted ? value : value.replace(/^(?:[A-Za-z_]\w*=(?=\$\())?(?:\$?\(|!)+/, "");
    if (quoted || !(BEFORE_COMMAND.has(first.toLowerCase()) || /^[A-Za-z_]\w*=/.test(first))) break;
  }
  if (idx >= tokens.length) return null;

  const cmd = normalizeCmdName(first);
  const rest = tokens.slice(idx + 1);
  const lowerArgs = rest.map((t) => (t.quoted ? t.value : t.value.replace(/[)}]+$/, "")).toLowerCase());

  // Unwrap shell invocations (cmd /c ..., powershell -Command "...", bash -lc "...")
  if (["cmd", "powershell", "pwsh", "bash", "sh"].includes(cmd)) {
    const at = lowerArgs.findIndex((f) => /^(?:\/[ck]|-command|-cmd|-[a-z]*c)$/.test(f));
    if (at >= 0 && at < rest.length - 1) {
      // cmd and PowerShell run the whole rest of the line, bash only the next argument.
      const script = cmd.endsWith("sh") && cmd !== "pwsh" ? rest[at + 1].value : rest.slice(at + 1).map((t) => t.value).join(" ");
      const nested = inspectCommandLine(script, approved, depth + 1);
      if (nested) return nested.reason;
    }
  }

  // Rule 2: Git push & destructive Git commands
  if (cmd === "git") {
    // Skip git global flags (-C <dir>, -c k=v, --git-dir=..., --work-tree=..., --no-pager)
    let gi = 0;
    while (gi < rest.length) {
      const a = lowerArgs[gi];
      if (a === "-c" || a === "--git-dir" || a === "--work-tree" || a === "--namespace") {
        gi += 2;
        continue;
      }
      if (a.startsWith("-")) {
        gi++;
        continue;
      }
      break;
    }
    const sub = lowerArgs[gi] || "";
    const subArgs = lowerArgs.slice(gi + 1);

    if (sub === "push" && !(approved.push && addsOnly(subArgs))) {
      return "Rule 2 Guard: `git push` requires explicit user authorization to push to GitHub.";
    }
    if (sub === "reset" && subArgs.includes("--hard")) {
      return "Rule 2 Guard: `git reset --hard` is destructive and requires explicit user confirmation.";
    }
    if (sub === "clean" && subArgs.some((a) => /^-[a-z]*f/.test(a) || a === "--force")) {
      return "Rule 2 Guard: `git clean -f` permanently deletes untracked files and requires confirmation.";
    }
    if ((sub === "checkout" && subArgs.includes("--") && subArgs.includes(".")) || (sub === "restore" && subArgs.includes("."))) {
      return "Rule 2 Guard: Discarding all working-tree changes requires explicit confirmation.";
    }
    if (sub === "worktree" && subArgs[0] === "remove" && subArgs.some((a) => a === "-f" || a === "--force")) {
      return "Rule 2 Guard: `git worktree remove --force` can discard uncommitted files and requires confirmation.";
    }
  }

  // Rule 2: GitHub CLI mutating/publishing commands
  if (cmd === "gh") {
    const a0 = lowerArgs[0] || "";
    const a1 = lowerArgs[1] || "";
    const opensPr = a0 === "pr" && a1 === "create" && !approved.pr;
    if (opensPr || (a0 === "pr" && a1 === "merge") || (a0 === "release" && a1 === "create") || (a0 === "repo" && a1 === "delete")) {
      return `Rule 2 Guard: \`gh ${a0} ${a1}\` modifies remote GitHub state and requires explicit confirmation.`;
    }
  }

  // Rule 2: finish-push.mjs helper & finish-push shim (force_ask on push; allow audit, ci, clean, help, and --dry-run)
  if (cmd === "finish-push") {
    const reason = inspectFinishPushArgs(lowerArgs, approved);
    if (reason) return reason;
  }

  if (cmd === "ant" || cmd === "node" || cmd === "bun" || cmd === "deno") {
    const finishIdx = rest.findIndex((t) => {
      const base = normalizeCmdName(t.value);
      return base === "finish-push.mjs" || base === "finish-push.ts" || base === "finish-push";
    });
    if (finishIdx >= 0) {
      const reason = inspectFinishPushArgs(lowerArgs.slice(finishIdx + 1), approved);
      if (reason) return reason;
    }

    // Rule 3: install-tools.mjs --build compiles release .exe binaries
    const installIdx = rest.findIndex((t) => {
      const base = normalizeCmdName(t.value);
      return base === "install-tools.mjs" || base === "install-tools";
    });
    if (installIdx >= 0) {
      const instArgs = lowerArgs.slice(installIdx + 1);
      if (
        instArgs.includes("--build") &&
        !instArgs.includes("--dry-run") &&
        !instArgs.includes("-n")
      ) {
        return "Rule 3 Guard: `install-tools.mjs --build` compiles release EXE binaries and requires explicit build authorization.";
      }
    }
  }

  // Rule 3: ANT standalone binary compilation
  if (cmd === "ant") {
    const firstNonFlag = lowerArgs.find((a) => !a.startsWith("-")) || "";
    if (firstNonFlag === "compile") {
      return "Rule 3 Guard: `ant compile` builds a standalone EXE and requires explicit user build authorization.";
    }
    if (firstNonFlag === "x" || firstNonFlag === "exec") {
      const execIdx = lowerArgs.indexOf(firstNonFlag);
      const execRest = rest.slice(execIdx + 1);
      // Skip flags (-p <spec>, --ant, etc.)
      let ei = 0;
      while (ei < execRest.length) {
        const v = execRest[ei].value.toLowerCase();
        if (v === "-p" || v === "--package") {
          ei += 2;
          continue;
        }
        if (v === "-c" || v === "--call") {
          if (execRest[ei + 1]) {
            const nested = inspectCommandLine(execRest[ei + 1].value, approved, depth + 1);
            if (nested) return nested.reason;
          }
          break;
        }
        if (v.startsWith("-")) {
          ei++;
          continue;
        }
        break;
      }
      if (ei < execRest.length) {
        const nested = checkSegment(execRest.slice(ei), approved, depth + 1);
        if (nested) return nested;
      }
    }
  }

  // Rule 3: Python / Node / Rust / Windows EXE & installer builders
  const directExeBuilders = new Set([
    "pyinstaller",
    "nuitka",
    "cxfreeze",
    "auto-py-to-exe",
    "electron-builder",
    "iscc",
    "makensis",
    "wix",
    "candle",
    "light"
  ]);
  if (directExeBuilders.has(cmd)) {
    return `Rule 3 Guard: \`${cmd}\` builds an EXE/installer and requires explicit user build authorization.`;
  }

  if (cmd === "electron-forge" && (lowerArgs[0] === "make" || lowerArgs[0] === "package")) {
    return "Rule 3 Guard: `electron-forge` packaging builds an executable/installer and requires explicit confirmation.";
  }

  if ((cmd === "python" || cmd === "python3" || cmd === "py") && lowerArgs.includes("-m")) {
    const mIdx = lowerArgs.indexOf("-m");
    const mod = lowerArgs[mIdx + 1] || "";
    if (mod === "pyinstaller" || mod === "nuitka" || mod === "cx_freeze") {
      return `Rule 3 Guard: \`${cmd} -m ${mod}\` builds an EXE and requires explicit user build authorization.`;
    }
  }

  if ((cmd === "npx" || cmd === "bunx" || cmd === "pnpx") && rest.length > 0) {
    const firstNonFlagIdx = rest.findIndex((t) => !t.value.startsWith("-"));
    if (firstNonFlagIdx >= 0) {
      const nested = checkSegment(rest.slice(firstNonFlagIdx), approved, depth + 1);
      if (nested) return nested;
    }
  }

  if ((cmd === "cargo" && lowerArgs[0] === "tauri" && lowerArgs[1] === "build") || (cmd === "tauri" && lowerArgs[0] === "build")) {
    return "Rule 3 Guard: Tauri release build produces an EXE/installer and requires explicit confirmation.";
  }

  return null;
}

function isProtectedPolicyTarget(rawPath) {
  if (!rawPath || typeof rawPath !== "string") return false;
  const norm = rawPath.replace(/\\/g, "/").toLowerCase();
  if (norm.endsWith("/access-policy.toml") || norm === "access-policy.toml") return true;
  if (norm.includes("discord-antigravity-mcp/discord-bot/.env") && !norm.endsWith(".example")) return true;
  return false;
}

function inspectCommandLine(commandLine, approved, depth = 0) {
  if (!commandLine || typeof commandLine !== "string") return null;
  const commands = withoutInlineText(commandLine);
  const lc = commands.toLowerCase();
  if (
    lc.includes("access-policy.toml") ||
    (lc.includes("discord-antigravity-mcp") && lc.includes(".env") && !lc.includes(".env.example"))
  ) {
    // Allow read-only inspection/tests; deny mutating shell redirections or file-write commands targeting policy/env
    const redirectedIntoProtected = /(?:^|[^2&])>{1,2}\s*["']?[^|;&]*(?:access-policy\.toml|discord-bot[\\/]\.env(?:\s|["']|$))/.test(lc);
    const writeCmd = /\b(set-content|add-content|out-file|copy-item|move-item|remove-item|del|rm|mv|cp|ren|rename-item|truncate|sed\s+-i|tee)\b/.test(lc);
    if (redirectedIntoProtected || writeCmd) {
      return {
        decision: "deny",
        reason: "Immutable Policy Guard: agents are blocked from modifying `access-policy.toml` or `discord-bot/.env`."
      };
    }
  }
  if (lc.includes(APPROVAL_FOLDER)) return { decision: "force_ask", reason: APPROVAL_REASON };
  for (const seg of splitSegments(commands)) {
    const reason = checkSegment(seg, approved, depth);
    if (reason) return { decision: "force_ask", reason };
  }
  return null;
}

/** T3 Code's pull request tools change GitHub without a command line. */
function inspectPullRequestTool(toolName, approved) {
  const [, action] = toolName.match(/(?:^|_)pull_request_(create|merge)$/) || [];
  if (action === "merge") return "Rule 2 Guard: merging a pull request changes GitHub and requires explicit user authorization.";
  if (action === "create" && !approved.pr) return "Rule 2 Guard: this pushes the branch and opens a pull request, which requires explicit user authorization.";
  return null;
}

// Decides on one tool call. Pure function, so agent adapters can call it without
// starting another process.
export function decide(payload) {
  const args = payload?.toolCall?.args || {};
  const calledName = String(payload?.toolCall?.name || "").toLowerCase();
  const toolName = calledName === "call_mcp_tool" ? String(args.ToolName || "").toLowerCase() : calledName;
  // Antigravity sends the user's message with every call; the Claude Code adapter sends
  // what it noted when the message arrived.
  const approved = payload?.approvals ?? approvals(payload?.lastUserInput);

  if (toolName === "write_file" || toolName === "edit_file") {
    const targetPath = String(args.Path ?? args.path ?? args.TargetFile ?? "");
    if (isProtectedPolicyTarget(targetPath)) return { decision: "deny", reason: PROTECTED_WRITE_REASON };
    if (targetPath.toLowerCase().includes(APPROVAL_FOLDER)) return { decision: "force_ask", reason: APPROVAL_REASON };
    return { decision: "allow" };
  }

  const pullRequest = inspectPullRequestTool(toolName, approved);
  if (pullRequest) return { decision: "force_ask", reason: pullRequest };
  const cmdLine = args.CommandLine ?? args.commandLine ?? args.command ?? "";
  return inspectCommandLine(cmdLine, approved) || { decision: "allow" };
}

function main() {
  try {
    const raw = fs.readFileSync(0, "utf8").trim();
    emit(raw ? decide(JSON.parse(raw)) : { decision: "allow" });
  } catch {
    // Never break tool execution on malformed hook input
    emit({ decision: "allow" });
  }
}

// Compare names, not full paths: a link or different path spelling must never turn the guard off.
if (path.basename(process.argv[1] || "").toLowerCase() === "safety-guard.mjs") main();
