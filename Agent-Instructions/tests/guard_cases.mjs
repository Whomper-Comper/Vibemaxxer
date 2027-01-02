// Safety-guard cases shared by hooks_test.mjs (Antigravity) and claude_adapter_test.mjs
// (Claude Code), so both agents are held to exactly the same decisions.

export const ALLOWED_COMMANDS = [
  "cargo test",
  "cargo clippy --all-targets",
  'git commit -m "mentions git push in quoted message"',
  "ant test/mcp_test.mjs",
  'ant "%USERPROFILE%\\.vibemaxxer\\scripts\\finish-push.mjs" audit --json',
  'ant "%USERPROFILE%\\.gemini\\config\\scripts\\finish-push.mjs" audit --json',
  'ant finish-push.mjs push --title "feat: dry run" --dry-run --json',
  "ant finish-push.mjs clean --builds --logs --worktrees --json",
  "finish-push audit --json",
  "ant scripts/install-tools.mjs install --no-path --json",
  "ant scripts/install-tools.mjs install --build --dry-run --json",
  "finish-push ci",
  "git stash push",
  // Text that no shell runs
  "python - <<'EOF'\ngit push\nEOF",
  "git commit -F - <<'EOF'\nDon't ask twice\n\ngit push\nEOF",
  "git commit -m @'\nDon't ask twice\ngit push\n'@",
];

export const ASK_COMMANDS = [
  "git push origin main",
  'ant "%USERPROFILE%\\.vibemaxxer\\scripts\\finish-push.mjs" push --title "feat: ship" --json',
  'ant "%USERPROFILE%\\.gemini\\config\\scripts\\finish-push.mjs" push --title "feat: ship" --json',
  'ant finish-push.mjs push --title "--dry-run" --json',
  'ant finish-push.mjs push --pr-base audit --title "feat: pr" --json',
  'finish-push push --title "feat: shim" --json',
  "powershell -Command \"ant finish-push.mjs push --title 'wrapped'\"",
  "ant scripts/install-tools.mjs install --build --json",
  "git reset --hard HEAD~1",
  "git clean -fd",
  "git worktree remove --force ../wt",
  "ant compile src/app.ts -o app.exe",
  "pyinstaller main.py",
  "python -m nuitka main.py",
  "cargo tauri build",
  "gh pr create --fill",
  // An apostrophe in the text must not hide the command after it
  "git commit -F - <<'EOF'\nIt's done\nEOF\ngit push origin main",
  "git commit -m @'\nIt's done\n'@; git push",
  "bash <<'EOF'\ngit push\nEOF",
  "if ($LASTEXITCODE -eq 0) { git push origin main }",
  "if ($?) {git push}",
  "if grep -q ok build.log; then git push; fi",
  "(cd app && git push)",
  'OUT="$(git push origin main 2>&1)"',
  "sleep 1 & git push",
  "bash -lc 'git push'",
  "cmd /c git push",
  'echo \'{"push":true}\' > "$TEMP/vibemaxxer-approvals/session.json"',
];

// After the user wrote "push to github" or "work is finished"
export const PUSHES_APPROVED = [
  "git push origin main",
  "git push -u origin feature",
  "git -C ../app push origin HEAD:main",
  "if ($LASTEXITCODE -eq 0) { git push }",
  'finish-push push --title "feat: ship" --clean-builds',
  'ant "%USERPROFILE%\\.vibemaxxer\\scripts\\finish-push.mjs" push --title "feat: ship"',
];
export const NEVER_APPROVED = [
  "git push --force",
  "git push --force-with-lease origin main",
  "git push -uf origin main",
  "git push origin +main",
  "git push origin :old-branch",
  "git push -d origin old-branch",
  "git push --mirror",
  "git push && git reset --hard origin/main",
  'finish-push push --title "x" --clean-logs',
  'finish-push push --title "x" --clean-all',
  'finish-push push --title "x" --pr',
  "gh pr create --fill",
  "gh pr merge 5",
  "ant compile src/app.ts",
  "ant scripts/install-tools.mjs install --build",
];

export const DENIED_COMMANDS = ["echo x > Discord-Antigravity-MCP/discord-bot/access-policy.toml"];

export const DENIED_EDITS = [
  "C:/repo/Discord-Antigravity-MCP/discord-bot/access-policy.toml",
  "Discord-Antigravity-MCP/discord-bot/.env",
];

export const ALLOWED_EDITS = [
  "Discord-Antigravity-MCP/discord-bot/.env.example",
  "Discord-Antigravity-MCP/discord-bot/access-policy.example.toml",
];
