use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use radiant::common::strip_verbatim;
use radiant::map::git::collect_diff_report;
use radiant::map::model::MapOptions;
use radiant::map::render::{render_diff_md, render_map_md};
use radiant::map::scanner::build_repo_map;
use radiant::trail::render::{collect_trail, render_handoff_markdown};
use radiant::watch::model::WatchOptions;
use radiant::watch::scan::watch_repos;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "radiant",
    version,
    about = "Radiant — repo mapper, Git diff summary, parallel multi-repo sentinel & Rule 8 handoff trail CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate a compact repo tree, stack detection, public symbol outline, and Git snapshot
    Map {
        /// Target repository directory
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Output compact JSON instead of Markdown
        #[arg(long)]
        json: bool,
        /// Explicit Markdown output flag (default when --json is not passed)
        #[arg(long)]
        md: bool,
        /// Maximum output line budget in Markdown mode
        #[arg(long, default_value_t = 120)]
        budget: usize,
        /// Maximum directory tree depth
        #[arg(long, default_value_t = 4)]
        depth: usize,
        /// Skip public symbol extraction
        #[arg(long)]
        no_symbols: bool,
        /// Skip Git branch/status/commit summary
        #[arg(long)]
        no_git: bool,
    },
    /// Generate a compact summary of staged, unstaged, untracked, and unpushed Git changes
    Diff {
        /// Target repository directory
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Output compact JSON instead of Markdown
        #[arg(long)]
        json: bool,
        /// Explicit Markdown output flag (default)
        #[arg(long)]
        md: bool,
    },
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
    /// Gather Git state, new TODO/FIXME breadcrumbs, active project ports & Rule 8 Delete-Request triage
    Trail {
        /// Target repository directory
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
        /// Output Markdown handoff skeleton (default)
        #[arg(long)]
        md: bool,
        /// Write rendered Markdown directly to a file (refuses overwrite unless --force)
        #[arg(long)]
        write: Option<PathBuf>,
        /// Overwrite existing --write target file
        #[arg(long)]
        force: bool,
        /// Skip querying Win32 listening ports
        #[arg(long)]
        no_ports: bool,
    },
}

fn main() -> Result<ExitCode> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Map {
            dir,
            json,
            md: _,
            budget,
            depth,
            no_symbols,
            no_git,
        } => {
            let opts = MapOptions {
                budget,
                max_depth: depth,
                include_symbols: !no_symbols,
                include_git: !no_git,
            };
            let map = build_repo_map(&dir, &opts)?;
            if json {
                println!("{}", serde_json::to_string(&map)?);
            } else {
                print!("{}", render_map_md(&map, budget));
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Diff { dir, json, md: _ } => {
            let abs = strip_verbatim(fs::canonicalize(&dir).unwrap_or(dir));
            let diff = collect_diff_report(&abs);
            if json {
                println!("{}", serde_json::to_string(&diff)?);
            } else {
                print!("{}", render_diff_md(&diff));
            }
            Ok(ExitCode::SUCCESS)
        }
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
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!(
                    "Radiant watch: {} repo(s) | {} need attention | {} unpushed commit(s) | {} dirty/untracked file(s)",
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
                Ok(ExitCode::from(1))
            } else {
                Ok(ExitCode::SUCCESS)
            }
        }
        Commands::Trail {
            dir,
            json,
            md: _,
            write,
            force,
            no_ports,
        } => {
            let trail = collect_trail(&dir, !no_ports)?;
            let rendered_md = render_handoff_markdown(&trail);
            if let Some(target) = write {
                if target.exists() && !force {
                    bail!(
                        "Refusing to overwrite existing {} (pass --force to overwrite)",
                        target.display()
                    );
                }
                if let Some(parent) = target.parent()
                    && !parent.as_os_str().is_empty()
                {
                    fs::create_dir_all(parent)?;
                }
                fs::write(&target, &rendered_md)?;
            }
            if json {
                println!("{}", serde_json::to_string(&trail)?);
            } else {
                print!("{rendered_md}");
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}
