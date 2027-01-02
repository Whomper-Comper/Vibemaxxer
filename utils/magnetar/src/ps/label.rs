//! A short name for a running program, such as `npm run dev` or `python bot.py`.

use crate::short_name;
use toolkit_core::paths::norm_slashes;

/// Programs whose first argument says what they really run.
const RUNTIMES: &[&str] = &[
    "ant", "bun", "deno", "dotnet", "electron", "java", "javaw", "node", "perl", "php", "py",
    "python", "pythonw", "pyw", "ruby", "tsx",
];

/// Options of these programs that are followed by a value.
const OPTIONS_WITH_VALUE: &[&str] = &[
    "--conditions",
    "--env-file",
    "--import",
    "--loader",
    "--require",
    "-C",
    "-W",
    "-X",
    "-classpath",
    "-cp",
    "-r",
];

const LONGEST: usize = 60;

/// Only file names and plain words are shown. Everything else on a command line can be a password,
/// a token or an address, so it stays out of chats and logs.
pub fn label(name: &str, args: &[String], folder: &str) -> String {
    let program = short_name(name);
    let is_runtime = RUNTIMES.contains(&program.to_lowercase().as_str());
    let mut rest = args.iter().skip(1).map(String::as_str).peekable();

    let mut words = vec![program.to_string()];
    while let Some(arg) = rest.next_if(|arg| is_runtime && arg.starts_with('-')) {
        match arg {
            // `python -m http.server`
            "-m" => {
                if let Some(module) = rest.next_if(|m| is_plain(m, ".")) {
                    words.push(format!("-m {module}"));
                }
                break;
            }
            // Code on the command line
            "-c" | "-e" | "-p" | "--eval" | "--print" => return format!("{program} {arg} ..."),
            option if OPTIONS_WITH_VALUE.contains(&option) => {
                rest.next();
            }
            _ => {}
        }
    }
    if words.len() == 1
        && let Some(script) = rest.peek().and_then(|arg| script(arg, folder))
    {
        rest.next();
        match script {
            // The package says more than the program that runs it.
            Script::Package(name) => words = vec![name],
            Script::File(path) => words.push(path),
        }
    }
    while let Some(word) = rest.next_if(|arg| words.len() < 4 && is_plain(arg, ":")) {
        words.push(word.to_string());
    }
    cut(&words.join(" "))
}

enum Script {
    Package(String),
    File(String),
}

/// What to call the file in an argument: its path in the project, its name if it lies elsewhere,
/// or the npm package it belongs to.
fn script(arg: &str, folder: &str) -> Option<Script> {
    let path = norm_slashes(std::path::Path::new(arg));
    if let Some((_, inside)) = path.rsplit_once("node_modules/") {
        let mut parts = inside.split('/').filter(|p| !p.is_empty() && *p != "..");
        let first = parts.next()?;
        let file = inside.rsplit('/').next()?;
        return Some(Script::Package(match first {
            // `node_modules/.bin/vite`
            ".bin" => short_name(parts.next()?).to_string(),
            "npm" if file.starts_with("npx") => "npx".to_string(),
            scope if scope.starts_with('@') => format!("{scope}/{}", parts.next()?),
            package => package.to_string(),
        }));
    }
    let known_type = path.rsplit_once('.').is_some_and(|(stem, ending)| {
        let ending = ending.to_lowercase();
        !stem.is_empty() && SCRIPT_TYPES.contains(&ending.as_str())
    });
    // Without a known ending only a path of plain words, such as `bin/www`.
    if path.contains("://") || !(known_type || (path.contains('/') && is_plain(&path, "./"))) {
        return None;
    }
    let absolute = path.starts_with('/') || path.get(1..2) == Some(":");
    let inside = path
        .get(..folder.len())
        .filter(|start| start.eq_ignore_ascii_case(folder))
        .and_then(|_| path[folder.len()..].strip_prefix('/'));
    Some(Script::File(match inside {
        Some(inside) => inside.to_string(),
        None if absolute || path.starts_with("../") => path.rsplit('/').next()?.to_string(),
        None => path.trim_start_matches("./").to_string(),
    }))
}

const SCRIPT_TYPES: &[&str] = &[
    "bat", "cjs", "cmd", "conf", "cts", "dll", "exe", "html", "jar", "js", "json", "jsx", "lua",
    "mjs", "mts", "php", "pl", "ps1", "py", "pyw", "pyz", "rb", "sh", "toml", "ts", "tsx", "yaml",
    "yml",
];

/// Lower-case letters with a few separators, such as `dev`, `start:web` or `http.server`.
fn is_plain(word: &str, extra: &str) -> bool {
    word.len() <= 24
        && word.starts_with(|c: char| c.is_ascii_lowercase() || c == '.')
        && word
            .chars()
            .all(|c| c.is_ascii_lowercase() || c == '-' || c == '_' || extra.contains(c))
}

fn cut(text: &str) -> String {
    if text.chars().count() <= LONGEST {
        return text.to_string();
    }
    let start: String = text.chars().take(LONGEST - 3).collect();
    format!("{start}...")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ps::details::split_args;

    fn show(line: &str) -> String {
        let args = split_args(line);
        let name = args[0].rsplit(['/', '\\']).next().unwrap().to_string();
        label(&name, &args, "C:/My Projects/shop")
    }

    #[test]
    fn a_program_is_called_what_people_call_it() {
        for (line, want) in [
            ("ant.exe dev.ts", "ant dev.ts"),
            ("node --inspect ./server.js --port 3000", "node server.js"),
            (
                r#"node "C:\My Projects\shop\src\app.js""#,
                "node src/app.js",
            ),
            (
                r#"node "c:\my projects\SHOP\src\app.js""#,
                "node src/app.js",
            ),
            (r"node C:\Users\testuser\tools\serve.mjs", "node serve.mjs"),
            (r"node ..\other\run.js", "node run.js"),
            (
                r#""C:\Program Files\nodejs\node.exe" "C:\Program Files\nodejs\node_modules\npm\bin\npm-cli.js" run dev"#,
                "npm run dev",
            ),
            (
                r"node C:\x\node_modules\npm\bin\npx-cli.js vite",
                "npx vite",
            ),
            (
                r#"node "C:\My Projects\shop\node_modules\.bin\\..\vite\bin\vite.js" --host"#,
                "vite",
            ),
            (
                "node node_modules/@angular/cli/bin/ng.js serve",
                "@angular/cli serve",
            ),
            ("python -u -m http.server 8000", "python -m http.server"),
            ("python -X dev bot.py", "python bot.py"),
            (
                "python manage.py runserver 0.0.0.0:8000",
                "python manage.py runserver",
            ),
            ("java -Xmx1g -jar target/app.jar", "java target/app.jar"),
            ("node bin/www", "node bin/www"),
            ("cargo.exe run -p shop", "cargo run"),
            ("shop.exe", "shop"),
            ("ssh.exe -N -L 5432:localhost:5432 me@192.0.2.10", "ssh"),
        ] {
            assert_eq!(show(line), want, "{line}");
        }
    }

    #[test]
    fn nothing_that_could_be_secret_is_shown() {
        for line in [
            "shop.exe --token hunter",
            "shop.exe -p hunter",
            "node server.js --password=hunter",
            "node server.js -p hunter",
            "python bot.py MTIzhunter.abc.def",
            "python bot.py hunter2",
            "psql.exe postgres://me:hunter@db.example.com/shop",
            "node postgres://me:hunter@db.example.com/shop.js",
            "shop.exe aGVsbG8/hunter+x/Zm9v=",
            "node -e console.log('hunter')",
            r#"python -c "x='hunter'""#,
        ] {
            let shown = show(line);
            assert!(!shown.contains("hunter"), "{line}: {shown}");
            assert!(!shown.contains("example.com"), "{line}: {shown}");
        }
    }

    #[test]
    fn long_names_are_cut() {
        let line = format!("node {}/index.js", "very-long-folder-name/".repeat(6));
        let shown = show(&line);
        assert_eq!(shown.len(), LONGEST);
        assert!(shown.ends_with("..."));
    }
}
