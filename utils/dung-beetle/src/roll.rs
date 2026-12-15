use crate::clean::{clean_log_text, is_external_frame, normalize_for_dedup};
use crate::model::{LogStatsReport, RollOptions, RollReport, SignatureCount};
use std::collections::{BTreeSet, HashMap};

pub fn roll_log(source: &str, raw: &str, opts: &RollOptions) -> RollReport {
    let cleaned = clean_log_text(raw);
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

    // 1. Fold external stack frames unless --keep-external
    let mut folded_lines = Vec::new();
    let mut folded_frames = 0usize;
    let mut external_run = 0usize;

    for line in &cleaned {
        if !opts.keep_external && is_external_frame(line) {
            external_run += 1;
            folded_frames += 1;
        } else {
            if external_run > 0 {
                folded_lines.push(format!("  ... (folded {external_run} external stack frame(s))"));
                external_run = 0;
            }
            folded_lines.push(line.clone());
        }
    }
    if external_run > 0 {
        folded_lines.push(format!("  ... (folded {external_run} external stack frame(s))"));
    }

    // 2. Count severities & extract project file:line refs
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

    // 3. Select relevant indices (error blocks +/- context, or all lines if tiny / no errors)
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
        // Keep last few lines (final summary / exit status)
        let tail_start = folded_lines.len().saturating_sub(5);
        for item in &mut keep_mask[tail_start..] {
            *item = true;
        }
    }

    // 4. Deduplicate contiguous & repeated lines within kept slice
    let kept: Vec<String> = folded_lines
        .into_iter()
        .zip(keep_mask)
        .filter_map(|(l, k)| k.then_some(l))
        .collect();

    let (deduped, deduped_count) = deduplicate_lines(&kept);

    // 5. Enforce strict line budget (keeping head errors + tail summary if oversized)
    let budget = opts.budget.max(6);
    let mut final_lines = deduped;
    if final_lines.len() > budget {
        let head = (budget * 2) / 3;
        let tail = budget.saturating_sub(head + 1);
        let omitted = final_lines.len().saturating_sub(head + tail);
        let mut trimmed = Vec::with_capacity(budget);
        trimmed.extend_from_slice(&final_lines[..head]);
        trimmed.push(format!("... (omitted {omitted} middle line(s) to fit --budget {budget})"));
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
        let clean = token
            .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '"' | '\'' | ',' | ';'));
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
