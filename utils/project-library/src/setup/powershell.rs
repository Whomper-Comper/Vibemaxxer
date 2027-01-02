//! Writes a launch profile as one line for T3 Code, which types it into PowerShell (7, or
//! Windows PowerShell 5.1) in the project's folder. The next action may run in the same
//! terminal, so the line puts the folder and the variables back.

use crate::model::LaunchProfile;
use crate::relocate::{find_spelling, spellings};
use std::path::{Path, PathBuf};

/// Folders written as variables, so a line fits every checkout and hides the user's name.
type Known = [(PathBuf, &'static str)];

pub fn known_folders(
    profile: &LaunchProfile,
    project: &Path,
    home: Option<&Path>,
) -> Vec<(PathBuf, &'static str)> {
    let mut known = vec![(folder(profile, project), "$PWD")];
    known.extend(home.map(|h| (h.to_path_buf(), "$env:USERPROFILE")));
    known
}

/// The profile's folder below the project, if it has one.
pub fn subfolder(profile: &LaunchProfile) -> Option<String> {
    let sub = profile.cwd_subpath.as_deref()?.trim().replace('/', "\\");
    let sub = sub.trim_start_matches(".\\").trim_end_matches('\\');
    (!sub.is_empty() && sub != ".").then(|| sub.to_string())
}

pub fn folder(profile: &LaunchProfile, project: &Path) -> PathBuf {
    subfolder(profile).map_or(project.to_path_buf(), |s| project.join(s))
}

/// False for the rare profile without a safe short form. PowerShell 5.1 drops empty arguments
/// and inner double quotes, and a closing backslash swallows the quote it adds.
pub fn can_write(profile: &LaunchProfile) -> bool {
    let damaged = |a: &String| {
        a.is_empty() || a.contains('"') || (a.ends_with('\\') && a.contains(char::is_whitespace))
    };
    let odd_name = |n: &String| !n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    !profile.args.iter().any(damaged)
        && !profile.env.keys().any(odd_name)
        && !(profile.args.iter().chain(profile.env.values())).any(|t| t.contains(char::is_control))
        // Push-Location takes brackets for a search pattern.
        && !subfolder(profile).is_some_and(|s| s.contains(['[', ']']))
}

/// The whole line: folder, variables and program.
pub fn line(profile: &LaunchProfile, known: &Known) -> String {
    let run = invocation(profile, known);
    let (mut before, mut steps, mut after) = (Vec::new(), Vec::new(), Vec::new());
    if !profile.env.is_empty() {
        let names: Vec<String> = profile.env.keys().map(|n| format!("$env:{n}")).collect();
        let names = names.join(", ");
        before.push(format!("$old = {names}"));
        after.push(format!("{names} = $old"));
    }
    if let Some(sub) = subfolder(profile) {
        before.push(format!("Push-Location {}", word(&sub, known)));
        after.push("Pop-Location".to_string());
    }
    if before.is_empty() {
        return run;
    }
    for (name, value) in &profile.env {
        steps.push(format!("$env:{name} = {}", quoted(value, known)));
    }
    steps.push(run);
    format!(
        "{}; try {{ {} }} finally {{ {} }}",
        before.join("; "),
        steps.join("; "),
        after.join("; ")
    )
}

/// Only the program and its arguments, to be run in the profile's folder.
pub fn invocation(profile: &LaunchProfile, known: &Known) -> String {
    let command = profile.command.trim().replace('/', "\\");
    let command = command.trim_start_matches(".\\");
    // PowerShell runs a program from the current folder only with `.\`.
    let here = Path::new(command).is_relative()
        && !command.starts_with("..")
        && (command.contains('\\')
            || Path::new(command).extension().is_some() && known[0].0.join(command).is_file());
    let program = if here {
        format!(".\\{command}")
    } else {
        command.to_string()
    };

    let written = word(&program, known);
    let mut out = match written == program && !program.starts_with(|c: char| c.is_ascii_digit()) {
        true => written,
        false => format!("& {}", quoted(&program, known)),
    };
    for arg in &profile.args {
        out.push(' ');
        out.push_str(&word(arg, known));
    }
    out
}

/// An argument: as it is where PowerShell reads it literally, quoted otherwise.
fn word(text: &str, known: &Known) -> String {
    let plain = text.starts_with(|c: char| c.is_ascii_alphanumeric() || "-_./\\".contains(c))
        && (text.chars()).all(|c| c.is_ascii_alphanumeric() || "-_./\\:=+".contains(c))
        // PowerShell splits `-Dname.x=1` and `-name:x` in two.
        && !(text.starts_with('-') && text.contains(['.', ':']));
    match quoted(text, known) {
        quoted if plain && quoted.starts_with('\'') => text.to_string(),
        quoted => quoted,
    }
}

/// A PowerShell string: '...', or "..." when a known folder becomes a variable.
fn quoted(text: &str, known: &Known) -> String {
    // PowerShell takes typographic quotes for plain ones.
    let single = |c: char| matches!(c, '\'' | '\u{2018}'..='\u{201b}');
    let special = |c: char| matches!(c, '`' | '$' | '"' | '\u{201c}'..='\u{201e}');
    let escape = |text: &str, special: &dyn Fn(char) -> bool, mark: Option<char>| -> String {
        (text.chars())
            .flat_map(|c| [special(c).then(|| mark.unwrap_or(c)), Some(c)])
            .flatten()
            .collect()
    };
    let mut out = String::new();
    let mut rest = text;
    while let Some((at, len, name)) = next_folder(rest, known) {
        out += &escape(&rest[..at], &special, Some('`'));
        out += name;
        rest = &rest[at + len..];
    }
    if out.is_empty() {
        format!("'{}'", escape(text, &single, None))
    } else {
        format!("\"{out}{}\"", escape(rest, &special, Some('`')))
    }
}

/// The first known folder in `text`, the longest one if several start there.
fn next_folder(text: &str, known: &Known) -> Option<(usize, usize, &'static str)> {
    let found = known.iter().flat_map(|(path, name)| {
        spellings(path).map(|(s, _)| Some((find_spelling(text, &s)?, s.len(), *name)))
    });
    found
        .flatten()
        .min_by_key(|(at, len, _)| (*at, usize::MAX - len))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(command: &str, args: &[&str]) -> LaunchProfile {
        LaunchProfile {
            command: command.to_string(),
            args: args.iter().map(|a| a.to_string()).collect(),
            ..Default::default()
        }
    }

    fn written(profile: &LaunchProfile) -> String {
        let home = Path::new(r"C:\Users\testuser");
        let known = known_folders(profile, Path::new(r"D:\work\demo app"), Some(home));
        line(profile, &known)
    }

    #[test]
    fn plain_words_stay_readable_and_everything_else_is_quoted() {
        for (command, args, want) in [
            ("npm.cmd", vec!["run", "dev"], "npm.cmd run dev"),
            (
                "cargo",
                vec!["run", "--", "--port=80"],
                "cargo run -- --port=80",
            ),
            ("dist/app.exe", vec![], r".\dist\app.exe"),
            (
                "node",
                vec!["it's", "$x", "a,b", "~", "-Da.b=1", "-c:x", "l\u{2019}eau"],
                "node 'it''s' '$x' 'a,b' '~' '-Da.b=1' '-c:x' 'l\u{2019}\u{2019}eau'",
            ),
            (
                r"C:\Program Files\App\app.exe",
                vec!["a b"],
                r"& 'C:\Program Files\App\app.exe' 'a b'",
            ),
        ] {
            assert_eq!(written(&profile(command, &args)), want);
        }
    }

    #[test]
    fn the_users_folder_and_the_checkout_become_variables() {
        let args = [
            "c:/users/TESTUSER/data $1",
            r"--root=D:\work\demo app\sub",
            r"C:\Users\testuser2", // tesla:ignore
        ];
        assert_eq!(
            written(&profile(r"C:\Users\testuser\Python 3\python.exe", &args)),
            "& \"$env:USERPROFILE\\Python 3\\python.exe\" \"$env:USERPROFILE/data `$1\" \
             \"--root=$PWD\\sub\" C:\\Users\\testuser2"
        );
    }

    #[test]
    fn folder_and_variables_are_put_back() {
        let mut p = profile("ant", &["dev"]);
        p.cwd_subpath = Some("web site/".to_string());
        assert_eq!(
            written(&p),
            "Push-Location 'web site'; try { ant dev } finally { Pop-Location }"
        );
        p.env.insert("PORT".to_string(), "4100".to_string());
        let out = r"D:\work\demo app\web site\out";
        p.env.insert("OUT".to_string(), out.to_string());
        assert_eq!(
            written(&p),
            "$old = $env:OUT, $env:PORT; Push-Location 'web site'; try { \
             $env:OUT = \"$PWD\\out\"; $env:PORT = '4100'; ant dev } finally { \
             $env:OUT, $env:PORT = $old; Pop-Location }"
        );
    }

    #[test]
    fn profiles_without_a_safe_form_are_recognized() {
        assert!(can_write(&profile("node", &["a b", r"C:\dir\", "it's"])));
        for arg in ["", r#"say "hi""#, r"C:\my dir\", "two\nlines"] {
            assert!(!can_write(&profile("node", &[arg])), "{arg:?}");
        }
        let mut p = profile("ant", &[]);
        p.cwd_subpath = Some("app [old]".to_string());
        assert!(!can_write(&p));
    }
}
