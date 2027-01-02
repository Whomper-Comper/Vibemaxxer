//! Names and places that tell what a program is. All in lower case, without `.exe`, and with
//! forward slashes.

pub const AGENTS: &[&str] = &[
    "agy",
    "antigravity",
    "claude",
    "codex",
    "cursor-agent",
    "opencode",
    "t3code",
];

/// Agents with names that a project's own program could have as well.
pub const COMMON_WORD_AGENTS: &[&str] = &[
    "aider", "amp", "copilot", "crush", "droid", "gemini", "goose", "qwen",
];

/// For versions such as `T3 Code (Beta)`, `Antigravity IDE` and `language_server_windows_x64`,
/// which runs the tools of Antigravity.
pub const AGENT_PREFIXES: &[&str] = &["antigravity ", "t3 code", "language_server"];

/// Folders of agents; helpers in them have names of their own.
pub const AGENT_FOLDERS: &[&str] = &[
    "/.t3/tools/",
    "/programs/antigravity ide/",
    "/programs/antigravity/",
    "/programs/t3code/",
];

/// Agents that run on Node or Bun.
pub const AGENT_PACKAGES: &[&str] = &[
    "/@anthropic-ai/claude-code/",
    "/@github/copilot/",
    "/@google/gemini-cli/",
    "/@openai/codex/",
    "/@sourcegraph/amp/",
    "/node_modules/t3/",
    "/opencode-ai/",
];

pub const EDITORS: &[&str] = &[
    "clion64",
    "code",
    "code - insiders",
    "cursor",
    "datagrip64",
    "devenv",
    "emacs",
    "goland64",
    "gvim",
    "hx",
    "idea64",
    "kiro",
    "micro",
    "nano",
    "notepad",
    "notepad++",
    "nvim",
    "phpstorm64",
    "positron",
    "pycharm64",
    "rider64",
    "rubymine64",
    "rustrover64",
    "studio64",
    "sublime_text",
    "trae",
    "vim",
    "vscodium",
    "webstorm64",
    "windsurf",
    "zed",
];

pub const LANGUAGE_SERVERS: &[&str] = &[
    "ccls",
    "clangd",
    "gopls",
    "marksman",
    "omnisharp",
    "pylsp",
    "pyright",
    "texlab",
    "zls",
];

/// Parts of the names of language servers and of the scripts that start them.
pub const LANGUAGE_SERVER_PARTS: &[&str] = &[
    "eslintserver",
    "jdt.ls",
    "langserver",
    "language-server",
    "languageserver",
    "lsp_server",
    "rust-analyzer",
    "tsserver",
];

pub const LANGUAGE_SERVER_COMMANDS: &[&str] = &["--lsp", "lsp", "lsp-proxy"];

/// Where editors keep extensions, which bring their own servers.
pub const EXTENSION_FOLDERS: &[&str] = &[
    "/.antigravity-ide/extensions/",
    "/.antigravity/extensions/",
    "/.cursor/extensions/",
    "/.vscode-insiders/extensions/",
    "/.vscode/extensions/",
    "/.windsurf/extensions/",
];

pub const BROWSERS: &[&str] = &[
    "arc",
    "brave",
    "chrome",
    "chromium",
    "firefox",
    "iexplore",
    "librewolf",
    "msedge",
    "opera",
    "vivaldi",
    "waterfox",
    "zen",
];

/// A browser with one of these is driven by a test or a script, not by a person.
pub const AUTOMATION: &[&str] = &[
    "enable-automation",
    "headless",
    "marionette",
    "playwright",
    "puppeteer",
    "remote-debugging",
];

pub const TERMINALS: &[&str] = &[
    "alacritty",
    "conemu",
    "conemu64",
    "conemuc",
    "conemuc64",
    "conhost",
    "hyper",
    "mintty",
    "openconsole",
    "powershell_ise",
    "tabby",
    "warp",
    "wezterm",
    "wezterm-gui",
    "windowsterminal",
    "winpty-agent",
    "wsl",
    "wslhost",
    "wt",
];

pub const SHELLS: &[&str] = &[
    "ash", "bash", "busybox", "dash", "elvish", "fish", "nu", "sh", "xonsh", "zsh",
];

pub const GIT_TOOLS: &[&str] = &["gh", "git", "gitui", "glab", "lazygit", "scalar", "tig"];
pub const GIT_FOLDERS: &[&str] = &["/git/bin/", "/git/cmd/", "/git/mingw", "/git/usr/"];
