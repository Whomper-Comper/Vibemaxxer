/// Strips ANSI escape sequences (CSI/OSC) and resolves carriage-return `\r` progress overwrites.
pub fn clean_log_text(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw_line in raw.split('\n') {
        let no_lf = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let after_cr = no_lf.rsplit('\r').next().unwrap_or(no_lf);
        let clean = strip_ansi(after_cr).trim_end().to_string();
        if !clean.trim().is_empty() {
            out.push(clean);
        }
    }
    out
}

pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    for ch in chars.by_ref() {
                        if ('@'..='~').contains(&ch) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(ch) = chars.next() {
                        if ch == '\x07' {
                            break;
                        }
                        if ch == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
        } else if c != '\x00' {
            out.push(c);
        }
    }
    out
}

/// Normalizes volatile tokens (timestamps, hex pointers, PIDs, durations) strictly for deduplication.
pub fn normalize_for_dedup(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut i = 0usize;
    let bytes = line.as_bytes();
    while i < bytes.len() {
        let rest = &line[i..];
        if rest.starts_with("0x") || rest.starts_with("0X") {
            let len = rest[2..]
                .bytes()
                .take_while(|b| b.is_ascii_hexdigit())
                .count();
            if len > 0 {
                out.push_str("<HEX>");
                i += 2 + len;
                continue;
            }
        }
        // Collapse ISO timestamps / HH:MM:SS.mmm and plain numbers when preceded by common timing/id cues
        if bytes[i].is_ascii_digit() {
            let num_len = rest
                .bytes()
                .take_while(|b| {
                    b.is_ascii_digit()
                        || *b == b'-'
                        || *b == b':'
                        || *b == b'.'
                        || *b == b'T'
                        || *b == b'Z'
                })
                .count();
            let token = &rest[..num_len];
            if (token.contains(':') && token.len() >= 5)
                || (token.contains('-') && token.len() >= 10)
            {
                out.push_str("<TS>");
                i += num_len;
                continue;
            }
            // Collapse ms/s timings like 123ms or 4.5s
            if let Some(after) = rest[num_len..].get(..2)
                && (after.eq_ignore_ascii_case("ms") || after.starts_with("s "))
                && token.bytes().all(|b| b.is_ascii_digit() || b == b'.')
            {
                out.push_str("<NUM>");
                i += num_len;
                continue;
            }
        }
        let ch = rest.chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out.trim().to_string()
}

pub fn is_external_frame(line: &str) -> bool {
    let lc = line.to_ascii_lowercase();
    let trimmed = lc.trim_start();
    let looks_like_frame = trimmed.starts_with("at ")
        || trimmed.starts_with("file \"")
        || trimmed.contains(".rs:")
        || trimmed.contains("src/");
    if !looks_like_frame {
        return false;
    }
    lc.contains("node_modules")
        || lc.contains(".cargo/registry")
        || lc.contains(".cargo\\registry")
        || lc.contains("/rustc/")
        || lc.contains("\\rustc\\")
        || lc.contains("site-packages")
        || lc.contains("<frozen")
        || lc.contains("node:internal")
}
