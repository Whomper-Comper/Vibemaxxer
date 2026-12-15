use crate::model::{CheckStatus, FindingSeverity, RunReport, TargetInfo};

pub fn render_human_report(report: &RunReport, verbose: bool) -> String {
    let mut s = String::new();
    let verdict = if report.overall_ok { "PASS" } else { "FAIL" };
    s.push_str(&format!(
        "vibetest [{verdict}] mode={} root={} ({:.2}s)\n",
        report.mode.as_str(),
        report.root,
        report.duration_ms as f64 / 1000.0
    ));
    s.push_str(&format!(
        "Checks: {} pass | {} warn | {} fail | {} timeout | {} skip | Hygiene findings: {}\n",
        report.totals.passed,
        report.totals.warned,
        report.totals.failed,
        report.totals.timed_out,
        report.totals.skipped,
        report.hygiene_findings.len()
    ));

    if !report.checks.is_empty() {
        s.push('\n');
        for c in &report.checks {
            let secs = c.duration_ms as f64 / 1000.0;
            let detail = if c.summary.is_empty() {
                String::new()
            } else {
                format!(" — {}", c.summary)
            };
            s.push_str(&format!(
                "[{:<7}] {:<28} {:<30} ({:>5.2}s){}\n",
                c.status.badge(),
                c.target,
                c.name,
                secs,
                detail
            ));
            if (verbose || c.status != CheckStatus::Pass) && !c.output_tail.is_empty() {
                for line in &c.output_tail {
                    s.push_str(&format!("    | {line}\n"));
                }
            }
        }
    }

    if !report.hygiene_findings.is_empty() {
        s.push_str("\nHygiene findings:\n");
        for f in &report.hygiene_findings {
            let sev = match f.severity {
                FindingSeverity::Error => "ERR ",
                FindingSeverity::Warn => "WARN",
            };
            let loc = match f.line {
                Some(n) => format!("{}:{}", f.path, n),
                None => f.path.clone(),
            };
            s.push_str(&format!("  [{sev}] ({}) {} — {}\n", f.rule, loc, f.message));
        }
    }

    s
}

pub fn render_detect_human(root: &str, targets: &[TargetInfo]) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "vibetest detect: {} target(s) under {root}\n",
        targets.len()
    ));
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
