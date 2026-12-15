use dung_beetle::model::RollOptions;
use dung_beetle::roll::{roll_log, summarize_stats};

#[test]
fn strips_ansi_dedups_folds_external_frames_and_respects_budget() {
    let mut log = String::new();
    log.push_str("\x1b[32mStarting build...\x1b[0m\n");
    for i in 0..25 {
        log.push_str(&format!("2026-12-14T10:00:{i:02}Z INFO heartbeat 0x7ff{i:02x}\n"));
    }
    log.push_str("\x1b[31merror[E0308]: mismatched types\x1b[0m\n");
    log.push_str("  --> src/main.rs:42:9\n");
    log.push_str("    at handler (C:/app/src/server.ts:19:5)\n");
    log.push_str("    at router (C:/app/node_modules/pkg/index.js:10:1)\n");
    log.push_str("    at next (C:/app/node_modules/pkg/next.js:22:3)\n");
    for i in 0..10 {
        log.push_str(&format!("ERROR connection failed addr=0xabc{i}\n"));
    }

    let report = roll_log(
        "build.log",
        &log,
        &RollOptions {
            budget: 15,
            context: 1,
            keep_external: false,
        },
    );

    assert!(report.output_lines <= 15);
    assert!(report.folded_frames >= 2);
    assert!(report.deduped_lines >= 9);
    assert!(report.error_count >= 11);
    assert!(report.lines.iter().all(|l| !l.contains('\x1b')));
    assert!(report.lines.iter().any(|l| l.contains("folded 2 external")));
    assert!(report.project_refs.iter().any(|r| r.contains("src/main.rs:42:9")));
    assert!(report.project_refs.iter().any(|r| r.contains("server.ts:19:5")));
}

#[test]
fn stats_reports_top_repeated_lines() {
    let raw = "INFO ok\nERROR timeout 12ms\nERROR timeout 45ms\nERROR timeout 89ms\n";
    let stats = summarize_stats("test.log", raw);
    assert_eq!(stats.input_lines, 4);
    assert_eq!(stats.error_count, 3);
    assert_eq!(stats.top_repeated.len(), 1);
    assert_eq!(stats.top_repeated[0].count, 3);
}
