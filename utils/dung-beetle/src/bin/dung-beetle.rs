use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use dung_beetle::model::RollOptions;
use dung_beetle::roll::{roll_log, summarize_stats};
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "dung-beetle",
    version,
    about = "Dung Beetle — compacts messy compiler, test, and runtime logs into tight agent-ready balls"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Strip ANSI, fold external stack frames, deduplicate repeats, and extract error blocks
    Roll {
        /// Log file path (omit or pass '-' to read from stdin)
        file: Option<PathBuf>,
        /// Maximum output line budget
        #[arg(long, default_value_t = 80)]
        budget: usize,
        /// Context lines around errors/warnings
        #[arg(long, default_value_t = 2)]
        context: usize,
        /// Keep external stack frames (node_modules, .cargo/registry, site-packages)
        #[arg(long)]
        keep_external: bool,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
    /// Show line, error, warning, and top repeated signature counts without dumping the body
    Stats {
        /// Log file path (omit or pass '-' to read from stdin)
        file: Option<PathBuf>,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
}

fn read_input(file: Option<PathBuf>) -> Result<(String, String)> {
    match file {
        Some(p) if p.to_string_lossy() != "-" => {
            let content =
                fs::read_to_string(&p).with_context(|| format!("Failed to read {}", p.display()))?;
            Ok((p.to_string_lossy().replace('\\', "/"), content))
        }
        _ => {
            let mut buf = String::new();
            io::stdin().read_to_string(&mut buf)?;
            Ok(("stdin".to_string(), buf))
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Roll {
            file,
            budget,
            context,
            keep_external,
            json,
        } => {
            let (src, raw) = read_input(file)?;
            let report = roll_log(
                &src,
                &raw,
                &RollOptions {
                    budget,
                    context,
                    keep_external,
                },
            );
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!(
                    "Dung Beetle [{src}] {} -> {} lines (deduped={}, folded={}, errors={}, warns={})",
                    report.input_lines,
                    report.output_lines,
                    report.deduped_lines,
                    report.folded_frames,
                    report.error_count,
                    report.warn_count
                );
                if !report.project_refs.is_empty() {
                    println!("Refs: {}", report.project_refs.join(", "));
                }
                for l in &report.lines {
                    println!("{l}");
                }
            }
        }
        Commands::Stats { file, json } => {
            let (src, raw) = read_input(file)?;
            let report = summarize_stats(&src, &raw);
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!(
                    "Dung Beetle stats [{src}] lines={} errors={} warns={}",
                    report.input_lines, report.error_count, report.warn_count
                );
                for sig in &report.top_repeated {
                    println!("  [x{}] {}", sig.count, sig.sample);
                }
            }
        }
    }
    Ok(())
}
