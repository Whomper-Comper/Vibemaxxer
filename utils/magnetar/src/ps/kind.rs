//! Tells a project's own programs from the tools that only happen to run in its folder.

use crate::ports::procs::belongs_to_windows;
use crate::ps::names::*;
use crate::short_name;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Can be a project's program.
    Program,
    /// A coding agent or a part of one.
    Agent,
    Editor,
    /// Serves an editor, and everything it starts does, too.
    LanguageServer,
    Browser,
    /// A shell or terminal window somebody types in.
    Terminal,
    /// A shell that runs one command or script.
    ShellCommand,
    /// `cmd /c`. Windows also needs it to start `.cmd` files such as npm and npx.
    CmdCommand,
    Git,
    /// Windows itself, and Magnetar.
    System,
}

/// What is known about a program when it is sorted. Paths have forward slashes.
pub struct Facts<'a> {
    pub pid: u32,
    pub name: &'a str,
    pub exe: Option<&'a str>,
    pub args: &'a [String],
    /// Its file lies in a project's folder.
    pub in_project: bool,
}

pub fn kind_of(facts: &Facts) -> Kind {
    let name = short_name(facts.name).to_lowercase();
    let name = name.as_str();
    let exe = facts.exe.unwrap_or_default().to_lowercase();
    let args: Vec<String> = facts
        .args
        .iter()
        .skip(1)
        .map(|arg| arg.replace('\\', "/").to_lowercase())
        .collect();
    let in_args = |parts: &[&str]| args.iter().any(|arg| contains_any(arg, parts));

    if let Some(shell) = shell(name, &args) {
        return shell;
    }
    if AGENTS.contains(&name)
        || (!facts.in_project && COMMON_WORD_AGENTS.contains(&name))
        || AGENT_PREFIXES.iter().any(|p| name.starts_with(p))
        || contains_any(&exe, AGENT_FOLDERS)
        || in_args(AGENT_PACKAGES)
    {
        return Kind::Agent;
    }
    if LANGUAGE_SERVERS.contains(&name)
        || contains_any(name, LANGUAGE_SERVER_PARTS)
        || contains_any(&exe, EXTENSION_FOLDERS)
        || in_args(EXTENSION_FOLDERS)
        || serves_an_editor(name, &args)
    {
        return Kind::LanguageServer;
    }
    // A project may well have a program called Zed or Arc of its own.
    if !facts.in_project {
        if EDITORS.contains(&name) {
            return Kind::Editor;
        }
        if TERMINALS.contains(&name) {
            return Kind::Terminal;
        }
        let automated = in_args(AUTOMATION) || contains_any(&exe, AUTOMATION);
        if BROWSERS.contains(&name) && !automated {
            return Kind::Browser;
        }
    }
    // The ssh of Git also holds tunnels open, and those are worth seeing.
    let git_tool = contains_any(&exe, GIT_FOLDERS) && name != "ssh";
    if GIT_TOOLS.contains(&name) || name.starts_with("git-") || git_tool {
        return Kind::Git;
    }
    if name == "magnetar" || belongs_to_windows(facts.pid, facts.name, facts.exe) {
        return Kind::System;
    }
    Kind::Program
}

/// A shell either runs a command it was given or waits for somebody to type one.
fn shell(name: &str, args: &[String]) -> Option<Kind> {
    let has = |flags: &[&str]| args.iter().any(|arg| flags.contains(&arg.as_str()));
    let runs_command = match name {
        "cmd" => {
            // Seen both as `/d /s /c "npx ..."` and as `/cnpx`.
            let runs = args.iter().any(|arg| arg.starts_with("/c"));
            return Some(if runs {
                Kind::CmdCommand
            } else {
                Kind::Terminal
            });
        }
        "powershell" | "pwsh" => {
            let command = [
                "-c",
                "-command",
                "-e",
                "-ec",
                "-enc",
                "-encodedcommand",
                "-f",
                "-file",
            ];
            !has(&["-noexit"]) && (has(&command) || args.iter().any(|arg| arg.ends_with(".ps1")))
        }
        name if SHELLS.contains(&name) => has(&["-c"]) || args.iter().any(|a| !a.starts_with('-')),
        _ => return None,
    };
    Some(if runs_command {
        Kind::ShellCommand
    } else {
        Kind::Terminal
    })
}

/// For example `node .../typescript/lib/tsserver.js` or `deno lsp`.
fn serves_an_editor(name: &str, args: &[String]) -> bool {
    let script = args.iter().find(|arg| !arg.starts_with('-'));
    let file = script.map_or("", |path| path.rsplit('/').next().unwrap_or(path));
    contains_any(file, LANGUAGE_SERVER_PARTS)
        || args
            .iter()
            .take(2)
            .any(|arg| LANGUAGE_SERVER_COMMANDS.contains(&arg.as_str()))
        || (name == "ruff" && args.first().is_some_and(|arg| arg == "server"))
}

fn contains_any(text: &str, parts: &[&str]) -> bool {
    parts.iter().any(|part| text.contains(part))
}

/// Programs without a console that still run scripts. Any other program with windows that was not
/// built in a project is an application with one of its files open.
pub fn runs_scripts_without_console(name: &str) -> bool {
    let name = short_name(name).to_lowercase();
    ["electron", "javaw", "nw", "pythonw", "pyw"].contains(&name.as_str())
}

/// A browser that runs without windows, for tests.
pub fn is_headless(args: &[String]) -> bool {
    args.iter().any(|arg| {
        arg.trim_start_matches('-')
            .to_lowercase()
            .starts_with("headless")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ps::details::split_args;

    fn kind(exe: &str, command_line: &str) -> Kind {
        kind_in(exe, command_line, false)
    }

    fn kind_in(exe: &str, command_line: &str, in_project: bool) -> Kind {
        kind_of(&Facts {
            pid: 1234,
            name: exe.rsplit('/').next().unwrap(),
            exe: Some(exe),
            args: &split_args(command_line),
            in_project,
        })
    }

    #[test]
    fn agents_and_their_parts_are_recognized() {
        let programs = "C:/Users/testuser/AppData/Local/Programs";
        for (exe, line) in [
            ("C:/Users/testuser/.local/bin/claude.exe", "claude --resume"),
            ("C:/Users/testuser/AppData/Local/agy/bin/agy.exe", "agy"),
            (&format!("{programs}/t3code/T3 Code (Beta).exe"), "x"),
            (
                &format!("{programs}/t3code/resources/t3-resource-monitor.exe"),
                "x",
            ),
            (&format!("{programs}/antigravity/Antigravity.exe"), "x"),
            (
                &format!("{programs}/Antigravity IDE/Antigravity IDE.exe"),
                "x",
            ),
            ("D:/x/language_server_windows_x64.exe", "x"),
            (
                "C:/Users/testuser/.t3/tools/cloudflared/cloudflared.exe",
                "x",
            ),
            (
                "C:/Program Files/nodejs/node.exe",
                r#"node "C:\npm\node_modules\@google\gemini-cli\dist\index.js""#,
            ),
        ] {
            assert_eq!(kind(exe, line), Kind::Agent, "{exe} {line}");
        }
        // An agent stays one wherever it is installed; a similar name is not enough.
        assert_eq!(
            kind_in("C:/p/node_modules/x/claude.exe", "claude", true),
            Kind::Agent
        );
        assert_eq!(kind("C:/a/goose.exe", "goose session"), Kind::Agent);
        for own in ["C:/p/claude-settings-finder.exe", "C:/p/goose.exe"] {
            assert_eq!(kind_in(own, "x", true), Kind::Program, "{own}");
        }
    }

    #[test]
    fn editors_browsers_and_their_servers_are_recognized() {
        let node = "C:/Program Files/nodejs/node.exe";
        assert_eq!(kind("C:/a/Code.exe", "code ."), Kind::Editor);
        assert_eq!(kind("C:/a/pycharm64.exe", "x"), Kind::Editor);
        assert_eq!(
            kind_in("C:/p/target/debug/zed.exe", "zed", true),
            Kind::Program
        );
        for (exe, line) in [
            (
                "C:/Users/testuser/.cargo/bin/rust-analyzer.exe",
                "rust-analyzer",
            ),
            (node, "node C:/x/typescript/lib/tsserver.js --stdio"),
            (node, r"node C:\x\pyright-langserver.js --stdio"),
            (
                "C:/Python/python.exe",
                r"python C:\Users\testuser\.vscode\extensions\ms-python\server.py",
            ),
            ("C:/a/deno.exe", "deno lsp"),
            ("C:/a/ruff.exe", "ruff server"),
        ] {
            assert_eq!(kind(exe, line), Kind::LanguageServer, "{exe} {line}");
        }
        assert_eq!(kind("C:/a/ruff.exe", "ruff check server"), Kind::Program);

        let firefox = "C:/Program Files/Mozilla Firefox/firefox.exe";
        assert_eq!(
            kind(firefox, "firefox https://app.example.com"),
            Kind::Browser
        );
        assert_eq!(
            kind(firefox, "firefox --headless --screenshot"),
            Kind::Program
        );
        assert_eq!(
            kind("C:/x/ms-playwright/chromium-1/chrome.exe", "chrome"),
            Kind::Program
        );
    }

    #[test]
    fn a_shell_with_a_command_differs_from_a_terminal() {
        let shell = |line: &str| {
            let name = line.split(' ').next().unwrap();
            kind(&format!("C:/Windows/System32/{name}.exe"), line)
        };
        for line in [
            "cmd",
            "cmd /k title x",
            "powershell",
            "pwsh -NoLogo",
            "bash --login -i",
        ] {
            assert_eq!(shell(line), Kind::Terminal, "{line}");
        }
        assert_eq!(
            shell("powershell -NoExit -Command npm run dev"),
            Kind::Terminal
        );
        for line in [
            "powershell -ExecutionPolicy Bypass -File dev.ps1",
            "pwsh -NoProfile -EncodedCommand AAAA",
            "bash -c ls",
            "sh start.sh",
        ] {
            assert_eq!(shell(line), Kind::ShellCommand, "{line}");
        }
        assert_eq!(shell(r#"cmd /d /s /c "npx vite""#), Kind::CmdCommand);
        assert_eq!(kind("C:/x/WindowsTerminal.exe", "x"), Kind::Terminal);
        assert_eq!(kind("C:/Windows/System32/conhost.exe", "x"), Kind::Terminal);
    }

    #[test]
    fn git_windows_and_ordinary_programs_are_told_apart() {
        for exe in [
            "C:/Program Files/Git/cmd/git.exe",
            "C:/Program Files/Git/usr/bin/tail.exe",
            "C:/Program Files/Git/mingw64/libexec/git-core/git-remote-https.exe",
        ] {
            assert_eq!(kind(exe, "x"), Kind::Git, "{exe}");
        }
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:/Windows".to_string());
        let windows = |exe: &str| kind(&format!("{root}/System32/{exe}"), "x");
        assert_eq!(windows("timeout.exe"), Kind::System);
        assert_eq!(windows("OpenSSH/ssh.exe"), Kind::Program);
        assert_eq!(kind("C:/x/magnetar.exe", "magnetar ps"), Kind::System);
        for exe in [
            "C:/Program Files/Git/usr/bin/ssh.exe",
            "C:/Program Files/nodejs/node.exe",
            "C:/Users/testuser/.ant/bin/ant.exe",
            "C:/Users/testuser/.cargo/bin/cargo.exe",
        ] {
            assert_eq!(kind(exe, "x run dev"), Kind::Program, "{exe}");
        }
    }
}
