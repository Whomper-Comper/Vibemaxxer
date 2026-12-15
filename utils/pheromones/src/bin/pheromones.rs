use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use pheromones::render::{collect_trail, render_handoff_markdown};
use std::fs;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "pheromones",
    version,
    about = "Pheromones — guides AI agents with Git state, TODO breadcrumbs, active ports & Rule 8 handoff triage"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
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

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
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
        }
    }
    Ok(())
}
