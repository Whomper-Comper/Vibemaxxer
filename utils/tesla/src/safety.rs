use std::path::Path;

const DIRECT_EXE_BUILDERS: &[&str] = &[
    "pyinstaller",
    "nuitka",
    "cxfreeze",
    "auto-py-to-exe",
    "electron-builder",
    "iscc",
    "makensis",
    "wix",
    "candle",
    "light",
];

/// The command without its folder and extension, in lower case.
pub(crate) fn normalize_cmd_name(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
    let base = Path::new(trimmed)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(trimmed)
        .to_ascii_lowercase();
    for ext in [".exe", ".cmd", ".bat", ".ps1", ".com"] {
        if let Some(stripped) = base.strip_suffix(ext) {
            return stripped.to_string();
        }
    }
    base
}

/// Checks whether a command + args pair would trigger a Rule 3 release EXE / installer build.
/// Returns `Some(reason)` when blocked.
pub fn forbidden_exe_builder_reason(program: &str, args: &[String]) -> Option<String> {
    let cmd = normalize_cmd_name(program);
    let lower_args: Vec<String> = args.iter().map(|a| a.trim().to_ascii_lowercase()).collect();

    if DIRECT_EXE_BUILDERS.contains(&cmd.as_str()) {
        return Some(format!(
            "Rule 3 guard: `{cmd}` builds a release EXE/installer and is blocked in automated tests"
        ));
    }

    if cmd == "ant" {
        if let Some(first) = lower_args.iter().find(|a| !a.starts_with('-'))
            && first == "compile"
        {
            return Some("Rule 3 guard: `ant compile` builds a standalone EXE".to_string());
        }
        if let Some(pos) = lower_args.iter().position(|a| a == "x" || a == "exec") {
            let rest: Vec<String> = args[pos + 1..].to_vec();
            let mut idx = 0;
            while idx < rest.len() {
                let a = rest[idx].to_ascii_lowercase();
                if a == "-p" || a == "--package" {
                    idx += 2;
                    continue;
                }
                if a.starts_with('-') {
                    idx += 1;
                    continue;
                }
                return forbidden_exe_builder_reason(&rest[idx], &rest[idx + 1..]);
            }
        }
    }

    if cmd == "cargo" {
        let sub = lower_args.first().map(String::as_str).unwrap_or("");
        let sub2 = lower_args.get(1).map(String::as_str).unwrap_or("");
        if sub == "tauri" && sub2 == "build" {
            return Some("Rule 3 guard: `cargo tauri build` emits an EXE/installer".to_string());
        }
        if sub == "build" && lower_args.iter().any(|a| a == "--release" || a == "-r") {
            return Some(
                "Rule 3 guard: `cargo build --release` builds release executables".to_string(),
            );
        }
    }

    if cmd == "tauri" && lower_args.first().map(String::as_str) == Some("build") {
        return Some("Rule 3 guard: `tauri build` emits an EXE/installer".to_string());
    }

    if cmd == "electron-forge"
        && matches!(
            lower_args.first().map(String::as_str),
            Some("make" | "package")
        )
    {
        return Some(
            "Rule 3 guard: `electron-forge` packaging builds an EXE/installer".to_string(),
        );
    }

    if matches!(cmd.as_str(), "python" | "python3" | "py")
        && let Some(m_idx) = lower_args.iter().position(|a| a == "-m")
        && let Some(module) = lower_args.get(m_idx + 1)
        && matches!(module.as_str(), "pyinstaller" | "nuitka" | "cx_freeze")
    {
        return Some(format!(
            "Rule 3 guard: `{cmd} -m {module}` builds a standalone EXE"
        ));
    }

    if matches!(cmd.as_str(), "npx" | "bunx" | "pnpx")
        && let Some(first_idx) = lower_args.iter().position(|a| !a.starts_with('-'))
    {
        return forbidden_exe_builder_reason(&args[first_idx], &args[first_idx + 1..]);
    }

    if matches!(cmd.as_str(), "cmd" | "powershell" | "pwsh" | "bash" | "sh") {
        for (idx, flag) in lower_args.iter().enumerate() {
            if matches!(flag.as_str(), "/c" | "-c" | "-command" | "-cmd")
                && let Some(body) = args.get(idx + 1)
                && let Some(reason) = script_body_has_exe_builder(body)
            {
                return Some(reason);
            }
        }
    }

    None
}

/// Inspects a shell / package.json script string for forbidden Rule 3 EXE/installer builders.
pub fn script_body_has_exe_builder(body: &str) -> Option<String> {
    for raw_seg in body.split([';', '|', '\n', '\r']) {
        for sub_seg in raw_seg.split("&&") {
            let tokens: Vec<String> = sub_seg
                .split_whitespace()
                .map(|s| s.trim_matches('"').trim_matches('\'').to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if let Some((first, rest)) = tokens.split_first()
                && let Some(reason) = forbidden_exe_builder_reason(first, rest)
            {
                return Some(reason);
            }
        }
    }
    None
}
