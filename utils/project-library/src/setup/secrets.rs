//! Recognizes values that must not be copied into files that may end up in a repository.

/// True when a variable's name or value suggests a secret. A wrong yes costs the user one
/// variable; a wrong no could publish a password.
pub fn is_secret(name: &str, value: &str) -> bool {
    let value = value.trim();
    let switch = ["", "0", "1", "true", "false", "on", "off", "yes", "no"];
    !switch.contains(&value.to_ascii_lowercase().as_str())
        && (secret_name(name, value) || secret_value(value))
}

/// True when a command line holds a secret: `--token abc`, or inside any argument.
pub fn in_args(args: &[String]) -> bool {
    args.iter().any(|a| is_secret("", a))
        || args
            .windows(2)
            .any(|p| p[0].starts_with("--") && !p[1].starts_with('-') && is_secret(&p[0], &p[1]))
}

fn secret_name(name: &str, value: &str) -> bool {
    const INSIDE: &str = "password passwd passphrase secret credential webhook";
    const WHOLE: &str = "pass pwd auth pat pin cookie session private dsn jwt bearer";
    let name = name.to_lowercase();
    // MAX_TOKENS=4096 is a limit, not a token.
    let number = value.parse::<f64>().is_ok();
    INSIDE.split(' ').any(|w| name.contains(w))
        || name.split(|c: char| !c.is_alphanumeric()).any(|word| {
            WHOLE.split(' ').any(|w| w == word)
                || word.ends_with("key")
                || word.ends_with("token")
                || !number && (word.ends_with("keys") || word.ends_with("tokens"))
        })
}

fn secret_value(value: &str) -> bool {
    // https://user:password@host
    let login = value.split_once("://").is_some_and(|(_, rest)| {
        let host = rest.split(['/', '?', '#']).next();
        host.is_some_and(|h| h.contains('@'))
    });
    // --token=abc, ?token=abc, Password=abc;
    let mut pairs = value
        .split(['?', '&', ';', ' '])
        .filter_map(|p| p.split_once('='));
    // A long mix of letters and digits is a generated value, not a word.
    let mut runs = value.split(|c: char| !c.is_ascii_alphanumeric());
    login
        || pairs.any(|(name, value)| !value.is_empty() && secret_name(name, value))
        || runs.any(|run| {
            run.len() >= 20
                && run.contains(|c: char| c.is_ascii_digit())
                && run.contains(|c: char| c.is_ascii_alphabetic())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_told_from_ordinary_settings() {
        for (name, value) in [
            ("DISCORD_TOKEN", "x"),
            ("openaiApiKey", "x"),
            ("DB_PASSWORD", "123456"),
            ("AWS_ACCESS_KEY_ID", "x"),
            ("URL", "postgres://app:hunter2@db.example.com/x"),
            ("URL", "https://app.example.com/?token=abc"),
            ("X", "ghp_a1B2c3D4e5F6g7H8i9J0k1"),
        ] {
            assert!(is_secret(name, value), "{name}");
        }
        for (name, value) in [
            ("PORT", "4100"),
            ("MAX_TOKENS", "4096"),
            ("TOKENIZERS_PARALLELISM", "false"),
            ("AUTH_ENABLED", "true"),
            ("DATABASE_URL", "sqlite:./dev.db"),
            ("API", "http://127.0.0.1:8090/admin?page=2"),
            ("TARGET", "x86_64-pc-windows-msvc"),
        ] {
            assert!(!is_secret(name, value), "{name}={value}");
        }
    }

    #[test]
    fn secrets_in_arguments_are_found() {
        let found = |line: &str| in_args(&line.split(' ').map(String::from).collect::<Vec<_>>());
        assert!(found("serve --api-key abc"));
        assert!(found("serve --token=abc"));
        assert!(!found("run --release -- --app --max-tokens 50"));
        assert!(!found("-ExecutionPolicy Bypass -File start.ps1"));
    }
}
