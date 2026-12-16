use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollOptions {
    pub budget: usize,
    pub context: usize,
    pub keep_external: bool,
}

impl Default for RollOptions {
    fn default() -> Self {
        Self {
            budget: 80,
            context: 2,
            keep_external: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollReport {
    pub source: String,
    pub input_lines: usize,
    pub output_lines: usize,
    pub deduped_lines: usize,
    pub folded_frames: usize,
    pub error_count: usize,
    pub warn_count: usize,
    pub project_refs: Vec<String>,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignatureCount {
    pub sample: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogStatsReport {
    pub source: String,
    pub input_lines: usize,
    pub error_count: usize,
    pub warn_count: usize,
    pub top_repeated: Vec<SignatureCount>,
}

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
        } else if c != '\x00' && c != '\r' {
            out.push(c);
        }
    }
    out
}

/// Normalizes volatile tokens (timestamps, hex pointers, durations) strictly for deduplication.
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

pub fn roll_log(source: &str, raw: &str, opts: &RollOptions) -> RollReport {
    let cleaned = clean_log_text(raw);
    roll_cleaned_lines(source, &cleaned, opts)
}

/// Compacts failing check output using external-frame folding, `[×N]` deduplication, and line/byte caps.
pub fn compact_failure_tail(lines: &[String], max_lines: usize, max_bytes: usize) -> Vec<String> {
    if max_lines == 0 || max_bytes == 0 || lines.is_empty() {
        return Vec::new();
    }
    let cleaned: Vec<String> = lines
        .iter()
        .map(|l| strip_ansi(l).trim_end().to_string())
        .filter(|l| !l.trim().is_empty())
        .collect();
    if cleaned.is_empty() {
        return Vec::new();
    }
    let rolled = roll_cleaned_lines(
        "check",
        &cleaned,
        &RollOptions {
            budget: max_lines.max(6),
            context: 2,
            keep_external: false,
        },
    );

    let mut out = Vec::new();
    let mut used = 0usize;
    for line in rolled.lines.into_iter().take(max_lines) {
        let clipped = truncate_chars(&line, 240);
        if used + clipped.len() + 1 > max_bytes && !out.is_empty() {
            break;
        }
        used += clipped.len() + 1;
        out.push(clipped);
    }
    out
}

fn roll_cleaned_lines(source: &str, cleaned: &[String], opts: &RollOptions) -> RollReport {
    let input_lines = cleaned.len();
    if cleaned.is_empty() {
        return RollReport {
            source: source.to_string(),
            input_lines: 0,
            output_lines: 0,
            deduped_lines: 0,
            folded_frames: 0,
            error_count: 0,
            warn_count: 0,
            project_refs: Vec::new(),
            lines: Vec::new(),
        };
    }

    let mut folded_lines = Vec::new();
    let mut folded_frames = 0usize;
    let mut external_run = 0usize;

    for line in cleaned {
        if !opts.keep_external && is_external_frame(line) {
            external_run += 1;
            folded_frames += 1;
        } else {
            if external_run > 0 {
                folded_lines.push(format!(
                    "  ... (folded {external_run} external stack frame(s))"
                ));
                external_run = 0;
            }
            folded_lines.push(line.clone());
        }
    }
    if external_run > 0 {
        folded_lines.push(format!(
            "  ... (folded {external_run} external stack frame(s))"
        ));
    }

    let mut error_flags = vec![false; folded_lines.len()];
    let mut warn_flags = vec![false; folded_lines.len()];
    let mut project_refs_set = BTreeSet::new();
    let mut error_count = 0usize;
    let mut warn_count = 0usize;

    for (idx, line) in folded_lines.iter().enumerate() {
        let sev = classify_line(line);
        if sev == Severity::Error {
            error_flags[idx] = true;
            error_count += 1;
        } else if sev == Severity::Warn {
            warn_flags[idx] = true;
            warn_count += 1;
        }
        if !is_external_frame(line) {
            for r in extract_file_refs(line) {
                if project_refs_set.len() < 24 {
                    project_refs_set.insert(r);
                }
            }
        }
    }

    let any_errors = error_count > 0 || warn_count > 0;
    let mut keep_mask = vec![false; folded_lines.len()];
    if !any_errors || folded_lines.len() <= opts.budget {
        keep_mask.fill(true);
    } else {
        for (idx, (&is_err, &is_warn)) in error_flags.iter().zip(warn_flags.iter()).enumerate() {
            if is_err || is_warn {
                let start = idx.saturating_sub(opts.context);
                let end = (idx + opts.context + 1).min(folded_lines.len());
                for item in &mut keep_mask[start..end] {
                    *item = true;
                }
            }
        }
        let tail_start = folded_lines.len().saturating_sub(5);
        for item in &mut keep_mask[tail_start..] {
            *item = true;
        }
    }

    let kept: Vec<String> = folded_lines
        .into_iter()
        .zip(keep_mask)
        .filter_map(|(l, k)| k.then_some(l))
        .collect();

    let (deduped, deduped_count) = deduplicate_lines(&kept);

    let budget = opts.budget.max(6);
    let mut final_lines = deduped;
    if final_lines.len() > budget {
        let head = (budget * 2) / 3;
        let tail = budget.saturating_sub(head + 1);
        let omitted = final_lines.len().saturating_sub(head + tail);
        let mut trimmed = Vec::with_capacity(budget);
        trimmed.extend_from_slice(&final_lines[..head]);
        trimmed.push(format!(
            "... (omitted {omitted} middle line(s) to fit --budget {budget})"
        ));
        let len = final_lines.len();
        trimmed.extend_from_slice(&final_lines[len - tail..]);
        final_lines = trimmed;
    }

    RollReport {
        source: source.to_string(),
        input_lines,
        output_lines: final_lines.len(),
        deduped_lines: deduped_count,
        folded_frames,
        error_count,
        warn_count,
        project_refs: project_refs_set.into_iter().collect(),
        lines: final_lines,
    }
}

pub fn summarize_stats(source: &str, raw: &str) -> LogStatsReport {
    let cleaned = clean_log_text(raw);
    let mut error_count = 0usize;
    let mut warn_count = 0usize;
    let mut counts: HashMap<String, (String, usize)> = HashMap::new();

    for line in &cleaned {
        match classify_line(line) {
            Severity::Error => error_count += 1,
            Severity::Warn => warn_count += 1,
            Severity::Info => {}
        }
        let key = normalize_for_dedup(line);
        counts
            .entry(key)
            .and_modify(|e| e.1 += 1)
            .or_insert_with(|| (line.clone(), 1));
    }

    let mut repeated: Vec<SignatureCount> = counts
        .into_values()
        .filter(|(_, c)| *c > 1)
        .map(|(sample, count)| SignatureCount { sample, count })
        .collect();
    repeated.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.sample.cmp(&b.sample)));
    repeated.truncate(10);

    LogStatsReport {
        source: source.to_string(),
        input_lines: cleaned.len(),
        error_count,
        warn_count,
        top_repeated: repeated,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Severity {
    Error,
    Warn,
    Info,
}

fn classify_line(line: &str) -> Severity {
    let lc = line.to_ascii_lowercase();
    let trimmed = lc.trim_start();
    if trimmed.starts_with("error")
        || trimmed.contains("error[e")
        || trimmed.contains("panicked at")
        || trimmed.contains("traceback (most recent call last)")
        || trimmed.contains("assertionerror")
        || trimmed.contains("typeerror:")
        || trimmed.contains("referenceerror:")
        || trimmed.contains("fatal")
        || trimmed.contains("failed")
        || trimmed.starts_with("--> ")
        || trimmed.starts_with("file \"")
    {
        return Severity::Error;
    }
    if trimmed.starts_with("warn") || trimmed.contains("[warn]") || trimmed.contains("warning:") {
        return Severity::Warn;
    }
    Severity::Info
}

fn deduplicate_lines(lines: &[String]) -> (Vec<String>, usize) {
    let mut seen_counts: HashMap<String, usize> = HashMap::new();
    let mut order: Vec<(String, String)> = Vec::new();
    let mut deduped_removed = 0usize;

    for line in lines {
        let key = normalize_for_dedup(line);
        if let Some(count) = seen_counts.get_mut(&key) {
            *count += 1;
            deduped_removed += 1;
        } else {
            seen_counts.insert(key.clone(), 1);
            order.push((key, line.clone()));
        }
    }

    let out = order
        .into_iter()
        .map(|(key, sample)| {
            let c = seen_counts.get(&key).copied().unwrap_or(1);
            if c > 1 {
                format!("{sample} [×{c}]")
            } else {
                sample
            }
        })
        .collect();
    (out, deduped_removed)
}

fn extract_file_refs(line: &str) -> Vec<String> {
    let mut refs = Vec::new();
    for token in line.split_whitespace() {
        let clean = token.trim_matches(|c: char| {
            matches!(c, '(' | ')' | '[' | ']' | '"' | '\'' | ',' | ';')
        });
        if clean.starts_with("http://") || clean.starts_with("https://") {
            continue;
        }
        let exts = [".rs:", ".ts:", ".tsx:", ".js:", ".mjs:", ".py:"];
        if exts.iter().any(|ext| clean.contains(ext)) {
            refs.push(clean.to_string());
        }
    }
    refs
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let head: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{head}…")
    }
}
