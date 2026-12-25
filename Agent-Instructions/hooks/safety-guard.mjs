import fs from "node:fs";
import path from "node:path";

const PROTECTED_WRITE_REASON =
  "Immutable Policy Guard: Agents cannot modify `access-policy.toml` or `discord-bot/.env`. Only the user edits these files.";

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

// Splits a shell command line into segments separated by unquoted ; | && || \n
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

function inspectFinishPushArgs(scriptArgs) {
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
  if (isReadOnlyFlag || sub === "audit" || sub === "clean" || sub === "help") {
    return null;
  }
  return "Rule 2 Guard: `finish-push.mjs push` commits and pushes to GitHub and requires explicit user authorization.";
}

function checkSegment(tokens, depth = 0) {
  if (!tokens.length || depth > 2) return null;

  let idx = 0;
  // Skip leading PowerShell call operators (& or .) and VAR=val assignments
  while (idx < tokens.length) {
    const v = tokens[idx].value;
    if (!tokens[idx].quoted && (v === "&" || v === "." || /^[A-Za-z_][A-Za-z0-9_]*=/.test(v))) {
      idx++;
      continue;
    }
    break;
  }
  if (idx >= tokens.length) return null;

  const cmd = normalizeCmdName(tokens[idx].value);
  const rest = tokens.slice(idx + 1);
  const lowerArgs = rest.map((t) => t.value.toLowerCase());

  // Unwrap shell invocations (cmd /c "...", powershell -Command "...", bash -c "...")
  if (cmd === "cmd" || cmd === "powershell" || cmd === "pwsh" || cmd === "bash" || cmd === "sh") {
    for (let i = 0; i < rest.length - 1; i++) {
      const f = lowerArgs[i];
      if (f === "/c" || f === "-c" || f === "-command" || f === "-cmd") {
        const nested = inspectCommandLine(rest[i + 1].value, depth + 1);
        if (nested) return nested;
      }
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

    if (sub === "push") {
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
    if ((a0 === "pr" && a1 === "merge") || (a0 === "release" && a1 === "create") || (a0 === "repo" && a1 === "delete")) {
      return `Rule 2 Guard: \`gh ${a0} ${a1}\` modifies remote GitHub state and requires explicit confirmation.`;
    }
  }

  // Rule 2: finish-push.mjs helper & finish-push shim (force_ask on push; allow audit, clean, help, and --dry-run)
  if (cmd === "finish-push") {
    const reason = inspectFinishPushArgs(lowerArgs);
    if (reason) return reason;
  }

  if (cmd === "ant" || cmd === "node" || cmd === "bun" || cmd === "deno") {
    const finishIdx = rest.findIndex((t) => {
      const base = normalizeCmdName(t.value);
      return base === "finish-push.mjs" || base === "finish-push.ts" || base === "finish-push";
    });
    if (finishIdx >= 0) {
      const reason = inspectFinishPushArgs(lowerArgs.slice(finishIdx + 1));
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
            const nested = inspectCommandLine(execRest[ei + 1].value, depth + 1);
            if (nested) return nested;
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
        const nested = checkSegment(execRest.slice(ei), depth + 1);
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
      const nested = checkSegment(rest.slice(firstNonFlagIdx), depth + 1);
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

function inspectCommandLine(commandLine, depth = 0) {
  if (!commandLine || typeof commandLine !== "string") return null;
  const lc = commandLine.toLowerCase();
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
  const segments = splitSegments(commandLine);
  for (const seg of segments) {
    const reason = checkSegment(seg, depth);
    if (reason) return { decision: "force_ask", reason };
  }
  return null;
}

// Decides on one tool call. Pure function, so agent adapters can call it without
// starting another process.
export function decide(payload) {
  const toolName = String(payload?.toolCall?.name || "").toLowerCase();
  const args = payload?.toolCall?.args || {};

  if (toolName === "write_file" || toolName === "edit_file") {
    const targetPath = args.Path ?? args.path ?? args.TargetFile ?? "";
    if (isProtectedPolicyTarget(targetPath)) {
      return { decision: "deny", reason: PROTECTED_WRITE_REASON };
    }
    return { decision: "allow" };
  }

  const cmdLine = args.CommandLine ?? args.commandLine ?? args.command ?? "";
  return inspectCommandLine(cmdLine) || { decision: "allow" };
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
