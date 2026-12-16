use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use czkawka_lite::engine::find_duplicates;
use czkawka_lite::model::{ScanConfig, ScanMode, ScanOutput, format_bytes, format_timestamp};
use czkawka_lite::tidiness::run_tidiness_scan;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

#[derive(Parser, Debug)]
#[command(
    name = "czkawka-lite-cli",
    about = "Read-only cut-down Czkawka duplicate & tidiness scanner (never deletes files)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Run a strictly read-only scan
    Scan {
        #[arg(value_enum)]
        mode: CliScanMode,

        /// Directory to scan (repeatable)
        #[arg(long = "dir", required = true, value_name = "PATH")]
        dirs: Vec<PathBuf>,

        /// Exclude pattern or folder name (repeatable)
        #[arg(long = "exclude", value_name = "PATTERN")]
        excludes: Vec<String>,

        /// Minimum file size in bytes (duplicates mode only; default 8192)
        #[arg(long, default_value_t = 8192)]
        min_size: u64,

        /// Disable default dev excludes (.git, node_modules, target, .venv, AppData)
        #[arg(long)]
        no_default_excludes: bool,

        /// Disable false-positive safe guard (.libraryignore, runtime DLLs, My Games .bak)
        #[arg(long)]
        no_safe_guard: bool,

        /// Include NTFS hardlinks instead of deduplicating them
        #[arg(long)]
        include_hardlinks: bool,

        /// Follow/include symlinks and Windows junctions (reparse points)
        #[arg(long)]
        include_reparse_points: bool,

        /// Output compact JSON instead of human-readable report
        #[arg(long)]
        json: bool,

        /// Pretty-print JSON output (implies --json)
        #[arg(long)]
        pretty: bool,

        /// Write output to a file path as well as stdout
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,
    },
}

#[derive(ValueEnum, Debug, Clone, Copy)]
enum CliScanMode {
    Dup,
    EmptyFolders,
    EmptyFiles,
    Temp,
}

impl From<CliScanMode> for ScanMode {
    fn from(value: CliScanMode) -> Self {
        match value {
            CliScanMode::Dup => ScanMode::Duplicates,
            CliScanMode::EmptyFolders => ScanMode::EmptyFolders,
            CliScanMode::EmptyFiles => ScanMode::EmptyFiles,
            CliScanMode::Temp => ScanMode::TempFiles,
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Scan {
            mode,
            dirs,
            excludes,
            min_size,
            no_default_excludes,
            no_safe_guard,
            include_hardlinks,
            include_reparse_points,
            json,
            pretty,
            out,
        } => {
            let scan_mode: ScanMode = mode.into();
            let config = ScanConfig {
                dirs,
                exclude_patterns: excludes,
                min_size_bytes: min_size,
                use_default_excludes: !no_default_excludes,
                use_safe_guard: !no_safe_guard,
                skip_hardlinks: !include_hardlinks,
                skip_reparse_points: !include_reparse_points,
            };
            let cancel = Arc::new(AtomicBool::new(false));
            let result = match scan_mode {
                ScanMode::Duplicates => find_duplicates(&config, &cancel, None),
                _ => run_tidiness_scan(scan_mode, &config, &cancel, None),
            };

            let rendered = if pretty {
                serde_json::to_string_pretty(&result)?
            } else if json {
                serde_json::to_string(&result)?
            } else {
                format_human_report(&result)
            };

            if let Some(out_path) = out {
                if let Some(parent) = out_path.parent()
                    && !parent.as_os_str().is_empty()
                {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&out_path, &rendered)?;
            }
            println!("{rendered}");
        }
    }
    Ok(())
}

fn format_human_report(out: &ScanOutput) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "=== czkawka-lite {} report ({:.2}s) ===\n",
        out.mode.label(),
        out.stats.duration_ms as f64 / 1000.0
    ));
    s.push_str(&format!(
        "Visited: {} files, {} dirs | Skipped: {} hardlinks, {} excluded, {} safe-guarded\n\n",
        out.stats.files_visited,
        out.stats.dirs_visited,
        out.stats.skipped_hardlinks,
        out.stats.skipped_excluded,
        out.stats.skipped_protected
    ));

    match out.mode {
        ScanMode::Duplicates => {
            s.push_str(&format!(
                "Groups: {} | Extra files: {} | Reclaimable: {}\n\n",
                out.groups.len(),
                out.total_duplicate_extra_files(),
                format_bytes(out.total_wasted_bytes())
            ));
            for (idx, g) in out.groups.iter().enumerate() {
                s.push_str(&format!(
                    "--- Group {} ({} files, {} each, {} wasted, blake3:{}) ---\n",
                    idx + 1,
                    g.files.len(),
                    format_bytes(g.size),
                    format_bytes(g.wasted_bytes),
                    &g.hash[..g.hash.len().min(16)]
                ));
                for f in &g.files {
                    s.push_str(&format!(
                        "  [{}] {}\n",
                        format_timestamp(f.modified_unix),
                        f.path.display()
                    ));
                }
                s.push('\n');
            }
        }
        ScanMode::EmptyFolders => {
            s.push_str(&format!("Empty folders: {}\n", out.empty_folders.len()));
            for p in &out.empty_folders {
                s.push_str(&format!("  {}\n", p.display()));
            }
        }
        ScanMode::EmptyFiles => {
            s.push_str(&format!("Empty files: {}\n", out.empty_files.len()));
            for f in &out.empty_files {
                s.push_str(&format!("  {}\n", f.path.display()));
            }
        }
        ScanMode::TempFiles => {
            s.push_str(&format!("Temp / .bak files: {}\n", out.temp_files.len()));
            for f in &out.temp_files {
                s.push_str(&format!(
                    "  [{:>9}] [{}] {}\n",
                    format_bytes(f.size),
                    format_timestamp(f.modified_unix),
                    f.path.display()
                ));
            }
        }
    }

    if !out.stats.errors.is_empty() {
        s.push_str(&format!("\nErrors ({}):\n", out.stats.errors.len()));
        for e in out.stats.errors.iter().take(20) {
            s.push_str(&format!("  {e}\n"));
        }
    }

    s
}
