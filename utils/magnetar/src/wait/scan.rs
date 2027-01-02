//! Finds a text in output that arrives in pieces.

use crate::wait::decode::Decoder;
use std::cmp::Reverse;
use toolkit_core::text::strip_ansi;

/// An unfinished line is not kept longer than this.
const MAX_LINE: usize = 64 * 1024;
/// Characters shown of a line.
const SHOWN: usize = 160;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hit {
    Found,
    /// The line with the text that means failure, shortened.
    Failed(String),
}

/// Compares without regard to case and ignores colour codes.
pub struct Scanner {
    text: String,
    fail: Option<String>,
    decoder: Decoder,
    /// The line that is still being written.
    open: String,
    /// The last finished line that was not blank.
    last: String,
}

impl Scanner {
    pub fn new(text: &str, fail: Option<&str>) -> Self {
        Self {
            text: text.to_lowercase(),
            fail: fail.map(str::to_lowercase),
            decoder: Decoder::default(),
            open: String::new(),
            last: String::new(),
        }
    }

    /// Takes the next bytes. Returns what the first finished line with one of the texts says.
    pub fn feed(&mut self, bytes: &[u8]) -> Option<Hit> {
        for part in self.decoder.decode(bytes).split_inclusive(['\n', '\r']) {
            let line = part.trim_end_matches(['\n', '\r']);
            self.open.push_str(line);
            if line.len() == part.len() {
                break;
            }
            let hit = self.unfinished();
            if !self.open.trim().is_empty() {
                std::mem::swap(&mut self.last, &mut self.open);
            }
            self.open.clear();
            if hit.is_some() {
                return hit;
            }
        }
        if self.open.len() > MAX_LINE && self.unfinished().is_none() {
            let longest = self
                .text
                .len()
                .max(self.fail.as_ref().map_or(0, String::len));
            // Keep enough to find a text that has only partly arrived, with colour codes in it.
            let keep = (longest * 4 + 1024).min(self.open.len());
            let cut = self.open.floor_char_boundary(self.open.len() - keep);
            self.open.drain(..cut);
        }
        None
    }

    /// What the last line says although it is not finished. The rest of it may change the answer.
    pub fn unfinished(&self) -> Option<Hit> {
        let line = strip_ansi(&self.open);
        let lower = line.to_lowercase();
        let find = |text: &str| lower.find(text).map(|at| (at, Reverse(text.len())));
        let found = find(&self.text);
        let failed = self.fail.as_deref().and_then(find);
        // The text that starts first decides, then the longer one: "done with errors" says more
        // than "done".
        match (found, failed) {
            (found, Some(failed)) if found.is_none_or(|found| failed < found) => {
                let at = lower[..failed.0].chars().count();
                Some(Hit::Failed(shorten(&line, at)))
            }
            (Some(_), _) => Some(Hit::Found),
            (None, _) => None,
        }
    }

    /// The last line that is not blank, shortened.
    pub fn last_line(&self) -> Option<String> {
        [&self.open, &self.last]
            .into_iter()
            .map(|line| strip_ansi(line))
            .find(|line| !line.trim().is_empty())
            .map(|line| shorten(&line, 0))
    }
}

/// The part of a line around the character `at`, short enough to print.
fn shorten(line: &str, at: usize) -> String {
    let total = line.chars().count();
    if total <= SHOWN {
        return line.trim().to_string();
    }
    let start = at.saturating_sub(SHOWN / 4).min(total - SHOWN);
    let part: String = line.chars().skip(start).take(SHOWN).collect();
    let before = if start > 0 { "..." } else { "" };
    let after = if start + SHOWN < total { "..." } else { "" };
    format!("{before}{}{after}", part.trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wait::decode::tests::utf16;

    /// What the scanner says after reading `log` in pieces of `size` bytes.
    fn scan(log: &[u8], size: usize, text: &str, fail: Option<&str>) -> Option<Hit> {
        let mut scanner = Scanner::new(text, fail);
        log.chunks(size)
            .find_map(|part| scanner.feed(part))
            .or_else(|| scanner.unfinished())
    }

    fn failed(line: &str) -> Option<Hit> {
        Some(Hit::Failed(line.to_string()))
    }

    #[test]
    fn the_answer_is_the_same_however_the_log_arrives() {
        let ready = "building...\r\nServidor PRONTO — 🚀 listening on 3000\r\nmore\r\n";
        let broken = "building...\r\nserver.ts(4): Error TS2304\r\nlistening on 3000\r\n";
        let encodings: [fn(&str) -> Vec<u8>; 3] = [
            |s| s.as_bytes().to_vec(),
            |s| utf16(s, false),
            |s| utf16(s, true),
        ];
        for encode in encodings {
            let (ready, broken) = (encode(ready), encode(broken));
            for size in 1..=ready.len().max(broken.len()) {
                let scan = |log: &[u8]| scan(log, size, "Listening On", Some("error ts"));
                assert_eq!(scan(&ready), Some(Hit::Found), "pieces of {size}");
                assert_eq!(scan(&broken), failed("server.ts(4): Error TS2304"));
            }
        }
    }

    #[test]
    fn the_text_that_comes_first_decides() {
        let both = |log: &str| scan(log.as_bytes(), 1000, "ready", Some("error"));
        assert_eq!(both("ready\nerror: x\n"), Some(Hit::Found));
        assert_eq!(both("error: x\nready\n"), failed("error: x"));
        assert_eq!(both("ready, error\n"), Some(Hit::Found));
        assert_eq!(both("error, not ready\n"), failed("error, not ready"));
        assert_eq!(both("nothing yet\n"), None);

        // The same place: the longer text says more.
        let log = b"Build done with errors\n";
        assert_eq!(
            scan(log, 7, "done", Some("done with errors")),
            failed("Build done with errors")
        );
        assert_eq!(
            scan(b"0 errors\n", 3, "0 errors", Some("error")),
            Some(Hit::Found)
        );
    }

    #[test]
    fn an_unfinished_line_is_reported_separately() {
        let mut scanner = Scanner::new("done", Some("done with errors"));
        assert_eq!(scanner.feed(b"Build done"), None);
        assert_eq!(scanner.unfinished(), Some(Hit::Found));
        assert_eq!(scanner.feed(b" with errors"), None);
        assert_eq!(scanner.unfinished(), failed("Build done with errors"));
        assert_eq!(scanner.feed(b"\n"), failed("Build done with errors"));
    }

    #[test]
    fn colours_and_progress_lines_do_not_hide_the_text() {
        let vite = b"\x1b[32m\x1b[1mVITE\x1b[22m v7\x1b[39m  ready in \x1b[1m340\x1b[22m ms\n";
        assert_eq!(
            scan(vite, 3, "vite v7  ready in 340 ms", None),
            Some(Hit::Found)
        );
        let progress = b"10%\r50%\r100% complete";
        assert_eq!(scan(progress, 4, "100% complete", None), Some(Hit::Found));
    }

    #[test]
    fn a_line_without_an_end_stays_small_and_is_still_searched() {
        let mut scanner = Scanner::new("needle", None);
        for _ in 0..40 {
            assert_eq!(scanner.feed(&[b'x'; 10_000]), None);
            assert!(scanner.open.len() <= MAX_LINE + 10_000);
        }
        scanner.feed(b"nee");
        assert_eq!(scanner.unfinished(), None);
        scanner.feed(b"dle");
        assert_eq!(scanner.unfinished(), Some(Hit::Found));
    }

    #[test]
    fn long_lines_are_cut_around_the_text() {
        let line = format!("{} ERROR: disk full {}\n", "a".repeat(500), "b".repeat(500));
        let Some(Hit::Failed(shown)) = scan(line.as_bytes(), 64, "ok", Some("error")) else {
            panic!("no hit");
        };
        assert!(shown.contains("ERROR: disk full"), "{shown}");
        assert!(shown.starts_with("...") && shown.ends_with("..."));
        assert!(shown.len() <= SHOWN + 6);
    }

    #[test]
    fn the_last_line_skips_blank_ones() {
        let mut scanner = Scanner::new("ready", None);
        assert_eq!(scanner.last_line(), None);
        scanner.feed(b"  Compiling app v1.0\r\n\r\n");
        assert_eq!(scanner.last_line().as_deref(), Some("Compiling app v1.0"));
        scanner.feed(b"Linking");
        assert_eq!(scanner.last_line().as_deref(), Some("Linking"));
    }
}
