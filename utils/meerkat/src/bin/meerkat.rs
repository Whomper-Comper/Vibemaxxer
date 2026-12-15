use clap::{Parser, Subcommand};
use meerkat::model::WatchOptions;
use meerkat::watch::watch_repos;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "meerkat",
    version,
    about = "Meerkat — parallel multi-repo sentinel watching uncommitted edits, unpushed commits & worktrees"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Watch Vibecode-QOL, Downloads\Antigravity, and extra roots for left-behind commits or dirty repos
    Watch {
        /// Extra root or repository path(s) to include
        #[arg(long)]
        root: Vec<PathBuf>,
        /// Override path to library.json
        #[arg(long)]
        library: Option<PathBuf>,
        /// Skip default Vibecode-QOL and Downloads\Antigravity discovery (scan only --root/--library)
        #[arg(long)]
        no_default_roots: bool,
        /// Show only repositories that have alerts
        #[arg(long)]
        only_alerts: bool,
        /// Also measure Rust target/ folder sizes per repository
        #[arg(long)]
        with_sizes: bool,
        /// Exit with code 1 when any repository has alerts
        #[arg(long)]
        fail_on_alerts: bool,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::Watch {
            root,
            library,
            no_default_roots,
            only_alerts,
            with_sizes,
            fail_on_alerts,
            json,
        } => {
            let mut report = watch_repos(&WatchOptions {
                roots: root,
                library_json: library,
                use_default_roots: !no_default_roots,
                with_sizes,
            });
            if only_alerts {
                report.repos.retain(|r| r.attention);
            }

            if json {
                println!(
                    "{}",
                    serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_string())
                );
            } else {
                println!(
                    "Meerkat watch: {} repo(s) | {} need attention | {} unpushed commit(s) | {} dirty/untracked file(s)",
                    report.total_repos,
                    report.attention_count,
                    report.total_unpushed_commits,
                    report.total_dirty_files
                );
                for r in &report.repos {
                    let badge = if r.attention { "ALERT" } else { "CLEAN" };
                    let size_col = r
                        .target_human
                        .as_deref()
                        .map(|s| format!(" | target={s}"))
                        .unwrap_or_default();
                    let detail = if r.alerts.is_empty() {
                        "up to date".to_string()
                    } else {
                        r.alerts.join(", ")
                    };
                    println!(
                        "  [{badge}] {:<26} ({:<10}){size_col} -> {detail}",
                        r.name, r.branch
                    );
                }
            }

            if fail_on_alerts && report.attention_count > 0 {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
    }
}
