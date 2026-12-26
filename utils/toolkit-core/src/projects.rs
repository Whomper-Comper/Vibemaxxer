//! Finds the shared projects folder the same way for every Vibemaxxer tool.
//!
//! Order: `VIBEMAXXER_PROJECTS_DIR`, `ANTIGRAVITY_ROOT` (older name), then
//! `Downloads\Projects`, then the previous default `Downloads\Antigravity`.

use std::ffi::OsString;
use std::path::PathBuf;

pub const LIBRARY_FILE: &str = "library.json";
const ENV_VARS: [&str; 2] = ["VIBEMAXXER_PROJECTS_DIR", "ANTIGRAVITY_ROOT"];

/// The folder named by an environment variable, whether or not it exists.
pub fn from_env() -> Option<PathBuf> {
    from_env_with(&|name| std::env::var_os(name))
}

/// The projects folder. It may not exist yet on a new computer.
pub fn projects_dir() -> PathBuf {
    resolve(&|name| std::env::var_os(name))
}

/// `library.json` in the projects folder, if there is one.
pub fn library_json() -> Option<PathBuf> {
    Some(projects_dir().join(LIBRARY_FILE)).filter(|p| p.is_file())
}

fn from_env_with(env: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    ENV_VARS
        .iter()
        .filter_map(|name| env(name))
        .find(|v| !v.to_string_lossy().trim().is_empty())
        .map(|v| PathBuf::from(expand(v.to_string_lossy().trim(), env)))
}

/// Replaces `%NAME%` as Windows does. Values read from a `.env` file still contain it.
/// Unknown names stay as they are.
fn expand(value: &str, env: &dyn Fn(&str) -> Option<OsString>) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some(start) = rest.find('%') {
        let after = &rest[start + 1..];
        let known = after
            .find('%')
            .and_then(|end| Some((end, env(&after[..end]).filter(|_| end > 0)?)));
        out.push_str(&rest[..start]);
        match known {
            Some((end, v)) => {
                out.push_str(&v.to_string_lossy());
                rest = &after[end + 1..];
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}

fn resolve(env: &dyn Fn(&str) -> Option<OsString>) -> PathBuf {
    if let Some(dir) = from_env_with(env) {
        return dir;
    }
    let Some(home) = env("USERPROFILE").or_else(|| env("HOME")) else {
        return PathBuf::from("Projects");
    };
    let downloads = PathBuf::from(home).join("Downloads");
    let candidates = [downloads.join("Projects"), downloads.join("Antigravity")];
    // A folder with a library wins over an unrelated folder that happens to share the name.
    candidates
        .iter()
        .find(|p| p.join(LIBRARY_FILE).is_file())
        .or_else(|| candidates.iter().find(|p| p.is_dir()))
        .unwrap_or(&candidates[0])
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn lookup(vars: &[(&str, &str)]) -> PathBuf {
        resolve(&|name| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| OsString::from(v))
        })
    }

    #[test]
    fn environment_wins_in_order_and_blank_values_are_ignored() {
        let home = ("USERPROFILE", "C:/nowhere");
        let new = ("VIBEMAXXER_PROJECTS_DIR", "D:/new");
        let old = ("ANTIGRAVITY_ROOT", "D:/old");
        assert_eq!(lookup(&[home, old, new]), PathBuf::from("D:/new"));
        assert_eq!(lookup(&[home, old]), PathBuf::from("D:/old"));
        assert_eq!(
            lookup(&[home, ("VIBEMAXXER_PROJECTS_DIR", "  "), old]),
            PathBuf::from("D:/old")
        );
    }

    #[test]
    fn percent_variables_from_env_files_are_expanded() {
        let home = ("USERPROFILE", "C:/Users/testuser");
        for (value, want) in [
            (
                "%USERPROFILE%/Downloads/Projects",
                "C:/Users/testuser/Downloads/Projects",
            ),
            ("D:/100%/x", "D:/100%/x"),
            ("%NOPE%/%USERPROFILE%", "%NOPE%/C:/Users/testuser"),
            ("%%", "%%"),
        ] {
            assert_eq!(
                lookup(&[home, ("VIBEMAXXER_PROJECTS_DIR", value)]),
                PathBuf::from(want)
            );
        }
    }

    #[test]
    fn default_folder_prefers_the_new_name_but_follows_the_library() {
        let tmp = tempfile::tempdir().unwrap();
        let downloads = tmp.path().join("Downloads");
        let (new, old) = (downloads.join("Projects"), downloads.join("Antigravity"));
        let find = || lookup(&[("USERPROFILE", tmp.path().to_str().unwrap())]);

        assert_eq!(find(), new, "nothing exists yet");
        fs::create_dir_all(&old).unwrap();
        assert_eq!(find(), old, "only the previous folder exists");
        fs::create_dir_all(&new).unwrap();
        assert_eq!(find(), new);
        fs::write(old.join(LIBRARY_FILE), "{}").unwrap();
        assert_eq!(find(), old, "the unrelated new folder has no library");
        fs::write(new.join(LIBRARY_FILE), "{}").unwrap();
        assert_eq!(find(), new);
    }
}
