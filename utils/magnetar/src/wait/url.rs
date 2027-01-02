//! Asks a web server with the curl that comes with Windows, so no TLS library is needed.

use crate::wait::State;
use crate::wait::scan::Scanner;
use anyhow::{Context, Result, bail};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;
use toolkit_core::process::hide_window;

const LONGEST_TRY: Duration = Duration::from_secs(10);
/// The exit code of curl when the time was up.
const NO_ANSWER: i32 = 28;

pub struct Page {
    /// May contain a password, so it is never printed.
    address: String,
    /// The address without user name, password and query.
    shown: String,
    /// A server on this computer.
    local: bool,
    text: Option<String>,
    /// What the last look found out.
    before: Option<String>,
}

impl Page {
    pub fn new(address: &str, text: Option<&str>) -> Result<Self> {
        let Some(parts) = Parts::read(address.trim()) else {
            // The address itself may hold a password, so the message leaves it out.
            bail!("That is not a web address. Use one like http://localhost:3000");
        };
        Ok(Self {
            address: parts.full(),
            shown: parts.shown(),
            local: parts.is_local(),
            text: text.map(str::to_string),
            before: None,
        })
    }

    /// Asks once, for as long as there is time.
    pub fn look(&mut self, left: Duration) -> Result<State> {
        let limit = left.clamp(Duration::from_secs(1), LONGEST_TRY);
        let answer = self.ask(limit)?;
        let (shown, status) = (&self.shown, answer.status);
        // A page that never ends, such as a stream, has answered, too.
        let complete = answer.exit_code == 0 || (200..300).contains(&status);
        let problem = match &self.text {
            _ if !complete || status == 0 => match self.before.take() {
                // The last try can be too short for an answer. The one before says more.
                Some(before) if answer.exit_code == NO_ANSWER && limit < LONGEST_TRY => before,
                _ => problem(answer.exit_code),
            },
            _ if status >= 400 => format!("answers {status}"),
            Some(text) if !answer.has_text => format!("answers {status} without \"{text}\""),
            Some(text) => {
                return Ok(State::Ready(format!(
                    "{shown} answered {status} with \"{text}\""
                )));
            }
            None => return Ok(State::Ready(format!("{shown} answered {status}"))),
        };
        let state = State::Waiting(format!("{shown} {problem}"));
        self.before = Some(problem);
        Ok(state)
    }

    fn ask(&self, limit: Duration) -> Result<Answer> {
        let mut cmd = Command::new(curl_path());
        // `-q` ignores the settings file of curl and has to come first.
        cmd.args(["-q", "-s", "-g", "-L", "--max-redirs", "10"])
            .args(["--proto", "=http,https", "--proto-redir", "=http,https"])
            .arg("--max-time")
            .arg(format!("{:.1}", limit.as_secs_f64()))
            .args(["-w", "%{stderr}%{http_code}"]);
        if self.local {
            // Certificates of local test servers are often self-signed.
            cmd.args(["-k", "--noproxy", "*"]);
        }
        if self.text.is_none() {
            cmd.args(["-o", "NUL"]);
        }
        cmd.args(["--url", &self.address])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = hide_window(&mut cmd)
            .spawn()
            .context("Cannot start curl.exe from the System32 folder of Windows")?;

        // The page is searched as it arrives and never kept, whatever its size.
        let mut scanner = Scanner::new(self.text.as_deref().unwrap_or_default(), None);
        let mut has_text = false;
        let mut page = child.stdout.take().context("curl has no output")?;
        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let n = page.read(&mut buf)?;
            if n == 0 {
                break;
            }
            has_text = has_text || scanner.feed(&buf[..n]).is_some();
        }
        has_text = has_text || scanner.unfinished().is_some();
        let output = child.wait_with_output()?;
        Ok(Answer {
            status: String::from_utf8_lossy(&output.stderr)
                .trim()
                .parse()
                .unwrap_or(0),
            exit_code: output.status.code().unwrap_or(-1),
            has_text,
        })
    }
}

struct Answer {
    /// 0 if the server sent none.
    status: u16,
    exit_code: i32,
    has_text: bool,
}

fn curl_path() -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    PathBuf::from(root).join("System32").join("curl.exe")
}

/// What an exit code of curl means, written to follow the address.
fn problem(exit_code: i32) -> String {
    match exit_code {
        5 | 6 => "has a server name nobody knows".to_string(),
        7 => "refuses the connection".to_string(),
        NO_ANSWER => "does not answer".to_string(),
        35 | 51 | 53 | 58 | 59 | 60 | 77 | 80 | 82 | 83 | 90 | 91 => {
            "has a problem with its certificate".to_string()
        }
        47 => "redirects without end".to_string(),
        52 | 56 => "closes the connection without an answer".to_string(),
        code => format!("cannot be reached (curl error {code})"),
    }
}

/// A web address, taken apart.
struct Parts<'a> {
    scheme: &'a str,
    /// User name and password with the `@` that follows them.
    user: &'a str,
    host: &'a str,
    /// With the colon.
    port: &'a str,
    /// Path, query and fragment.
    rest: &'a str,
}

impl<'a> Parts<'a> {
    fn read(address: &'a str) -> Option<Self> {
        let (scheme, after) = address.split_once("://").unwrap_or(("http", address));
        if !["http", "https"].contains(&scheme.to_ascii_lowercase().as_str()) {
            return None;
        }
        let (server, rest) = after.split_at(after.find(['/', '?', '#']).unwrap_or(after.len()));
        let (user, server) = server.split_at(server.rfind('@').map_or(0, |at| at + 1));
        // The colons inside `[::1]` are part of the host.
        let end = server.rfind(']').map_or(0, |at| at + 1);
        let (host, port) =
            server.split_at(server[end..].find(':').map_or(server.len(), |at| end + at));
        let port_is_valid = match port.strip_prefix(':') {
            // Also catches a password with a slash in it, which would end up here.
            Some(number) => number.parse::<u16>().is_ok_and(|n| n > 0),
            None => true,
        };
        let host_is_valid = !host.is_empty()
            && !host.contains(|c: char| {
                c.is_whitespace() || c.is_control() || "\\<>\"^`{|}".contains(c)
            });
        (host_is_valid && port_is_valid).then_some(Self {
            scheme,
            user,
            host,
            port,
            rest,
        })
    }

    fn full(&self) -> String {
        // Servers print 0.0.0.0 for "every address", but nobody can connect to that.
        let host = if self.host == "0.0.0.0" {
            "127.0.0.1"
        } else {
            self.host
        };
        format!(
            "{}://{}{host}{}{}",
            self.scheme, self.user, self.port, self.rest
        )
    }

    fn shown(&self) -> String {
        let end = self.rest.find(['?', '#']).unwrap_or(self.rest.len());
        let path = if &self.rest[..end] == "/" {
            ""
        } else {
            &self.rest[..end]
        };
        // A query may hold a token.
        let more = if self.rest[end..].starts_with('?') {
            "?..."
        } else {
            ""
        };
        format!("{}://{}{}{path}{more}", self.scheme, self.host, self.port)
    }

    fn is_local(&self) -> bool {
        let host = self.host.to_ascii_lowercase();
        host == "localhost"
            || host.ends_with(".localhost")
            || host.starts_with("127.")
            || host == "0.0.0.0"
            || host == "[::1]"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(address: &str) -> Page {
        Page::new(address, None).unwrap()
    }

    #[test]
    fn user_password_and_query_are_never_shown() {
        for (address, shown) in [
            ("http://localhost:3000", "http://localhost:3000"),
            ("http://localhost:3000/", "http://localhost:3000"),
            ("localhost:3000/health", "http://localhost:3000/health"),
            (
                "https://bob:s3cret@app.example.com/x",
                "https://app.example.com/x",
            ),
            (
                "https://bob:p@ss@app.example.com",
                "https://app.example.com",
            ),
            (
                "https://token@app.example.com:8443/a/b",
                "https://app.example.com:8443/a/b",
            ),
            (
                "https://app.example.com/a?token=s3cret#x",
                "https://app.example.com/a?...",
            ),
            ("http://[::1]:5173/#/login", "http://[::1]:5173"),
            (
                "http://localhost:5173/@vite/client",
                "http://localhost:5173/@vite/client",
            ),
        ] {
            assert_eq!(page(address).shown, shown, "{address}");
        }
    }

    #[test]
    fn the_password_still_reaches_the_server() {
        assert_eq!(
            page("https://bob:s3cret@app.example.com/x?a=1").address,
            "https://bob:s3cret@app.example.com/x?a=1"
        );
        assert_eq!(page("0.0.0.0:8000/a").address, "http://127.0.0.1:8000/a");
    }

    #[test]
    fn a_wrong_address_is_refused_without_repeating_it() {
        for address in [
            "",
            "ftp://app.example.com",
            "file:///C:/secret.txt",
            "http://",
            "http://:3000",
            "http://localhost:port",
            "http://localhost:99999",
            "http://two words",
            // A slash in a password has to be written as %2F.
            "http://bob:s3cret/x@app.example.com",
        ] {
            let error = Page::new(address, None).err().expect(address).to_string();
            assert!(!error.contains("s3cret"), "{error}");
            assert!(error.contains("http://localhost:3000"), "{error}");
        }
    }

    #[test]
    fn only_this_computer_counts_as_local() {
        for address in [
            "localhost",
            "http://127.0.0.1:1",
            "https://[::1]:1",
            "http://app.localhost",
        ] {
            assert!(page(address).local, "{address}");
        }
        for address in ["http://localhost.example.com", "http://192.0.2.10:3000"] {
            assert!(!page(address).local, "{address}");
        }
    }
}
