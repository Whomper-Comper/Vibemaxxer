use anyhow::Result;
use clap::{Parser, Subcommand};
use parm::git::collect_diff_report;
use parm::model::MapOptions;
use parm::render::{render_diff_md, render_map_md};
use parm::scanner::{build_repo_map, strip_verbatim};
use std::fs;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "parm",
    version,
    about = "PARM (Planned for Agents Repo Mapper) — token-efficient repo map, symbol outline, and diff CLI"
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
}

fn main() -> Result<()> {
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
        }
        Commands::Diff { dir, json, md: _ } => {
            let abs = strip_verbatim(fs::canonicalize(&dir).unwrap_or(dir));
            let diff = collect_diff_report(&abs);
            if json {
                println!("{}", serde_json::to_string(&diff)?);
            } else {
                print!("{}", render_diff_md(&diff));
            }
        }
    }
    Ok(())
}
