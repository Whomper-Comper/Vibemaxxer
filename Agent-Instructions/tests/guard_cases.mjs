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
