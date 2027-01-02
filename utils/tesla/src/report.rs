use crate::model::{CheckKind, CheckOutcome, CheckStatus, FindingSeverity, RunReport, TargetInfo};

pub fn render_human_report(report: &RunReport, verbose: bool) -> String {
    let verdict = if !report.overall_ok {
        "FAIL"
    } else if report.no_checks.is_some() {
        "NO CHECKS"
    } else {
        "PASS"
    };
    let mut s = format!(
        "tesla [{verdict}] {} ({:.2}s)\n",
        headline(report),
        report.duration_ms as f64 / 1000.0
    );

    for c in &report.checks {
        let tail: &[String] = if verbose || c.status != CheckStatus::Pass {
            &c.output_tail
        } else {
            &[]
        };
        let detail = summary_worth_showing(c, tail)
            .map(|summary| format!(" — {summary}"))
            .unwrap_or_default();
        s.push_str(&format!(
            "[{:<7}] {:<28} {:<30} ({:>5.2}s){}\n",
            c.status.badge(),
            c.target,
            c.name,
            c.duration_ms as f64 / 1000.0,
            detail
        ));
        for line in tail {
            s.push_str(&format!("    | {line}\n"));
        }
    }

    for f in &report.hygiene_findings {
        let sev = match f.severity {
            FindingSeverity::Error => "ERR ",
            FindingSeverity::Warn => "WARN",
        };
        let loc = match f.line {
            Some(n) => format!("{}:{}", f.path, n),
            None => f.path.clone(),
        };
        s.push_str(&format!("[{sev}] ({}) {} — {}\n", f.rule, loc, f.message));
    }

    s
}

/// What ran and what came of it, such as `9 passed, 1 failed | hygiene clean`.
fn headline(report: &RunReport) -> String {
    let mut parts = Vec::new();
    if let Some(reason) = &report.no_checks {
        parts.push(if report.overall_ok {
            reason.clone()
        } else {
            format!("no checks: {reason}")
        });
    } else {
        let t = &report.totals;
        let counts: Vec<String> = [
            (t.passed, "passed"),
            (t.warned, "warned"),
            (t.failed, "failed"),
            (t.timed_out, "timed out"),
            (t.skipped, "skipped"),
        ]
        .into_iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| format!("{n} {what}"))
        .collect();
        if !counts.is_empty() {
            parts.push(counts.join(", "));
        }
    }
    if report.hygiene_ran {
        parts.push(match report.hygiene_findings.len() {
            0 => "hygiene clean".to_string(),
            1 => "1 hygiene finding".to_string(),
            n => format!("{n} hygiene findings"),
        });
    }
    parts.join(" | ")
}

/// The summary, unless it only repeats a line of the shown output, or is the last line that a
/// passing build or linter happened to print.
fn summary_worth_showing<'a>(c: &'a CheckOutcome, tail: &[String]) -> Option<&'a str> {
    let text = c.summary.trim_end_matches('…');
    if text.is_empty() || tail.iter().any(|line| line.contains(text)) {
        return None;
    }
    let counts_tests = matches!(c.kind, CheckKind::Test | CheckKind::Custom);
    (c.status != CheckStatus::Pass || counts_tests).then_some(c.summary.as_str())
}

pub fn render_detect_human(targets: &[TargetInfo]) -> String {
    let mut s = format!("tesla detect: {} target(s)\n", targets.len());
    for t in targets {
        s.push_str(&format!(
            "  {:<32} | {:<18} | {} check(s) | {}\n",
            t.rel_path,
            t.stack.as_str(),
            t.checks_planned,
            t.details
        ));
    }
    s
}

pub fn render_json(report: &RunReport, pretty: bool) -> anyhow::Result<String> {
    if pretty {
        Ok(serde_json::to_string_pretty(report)?)
    } else {
        Ok(serde_json::to_string(report)?)
    }
}
