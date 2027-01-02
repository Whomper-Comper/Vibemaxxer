use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use project_library::model::{
    LaunchMode, LaunchProfile, LibraryManifest, resolve_root_and_manifest,
};
use project_library::relocate::relocate;
use project_library::scanner::{SyncOptions, sync_library};
use project_library::setup::{FileStatus, SetupReport, setup};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "dyson",
    about = "Keep library.json in step with your projects folder, and prepare projects for coding agents"
)]
struct Cli {
    #[arg(long)]
    root: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ModeArg {
    Console,
    GuiWindow,
    OpenFolder,
}

impl From<ModeArg> for LaunchMode {
    fn from(m: ModeArg) -> Self {
        match m {
            ModeArg::Console => LaunchMode::Console,
            ModeArg::GuiWindow => LaunchMode::GuiWindow,
            ModeArg::OpenFolder => LaunchMode::OpenFolder,
        }
    }
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Scan group/project folders and update library.json without erasing custom profiles
    Sync {
        #[arg(long)]
        prune: bool,
        #[arg(long)]
        refresh_profiles: bool,
        #[arg(long)]
        dry_run: bool,
    },
    /// Validate library.json schema, IDs, and folder existence
    Validate,
    /// Move the whole projects folder, leaving a link at the old path
    Relocate {
        /// New folder; it must not exist yet and must be on the same drive
        #[arg(long)]
        to: PathBuf,
        /// Check everything and show what would change, without moving
        #[arg(long)]
        dry_run: bool,
    },
    /// Add the files coding agents need to a project: AGENTS.md, CLAUDE.md and t3.json
    Setup {
        /// The project (default: the current folder)
        #[arg(default_value = ".")]
        folder: PathBuf,
        /// Show what would be added, without writing
        #[arg(long)]
        dry_run: bool,
        /// Print the file contents and the T3 Code actions as JSON, for scripts
        #[arg(long)]
        json: bool,
    },
    /// List projects in library.json
    List {
        #[arg(long)]
        group: Option<String>,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        pretty: bool,
    },
    /// Add or update a launch profile on an existing entry
    SetProfile {
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        cmd: String,
        #[arg(long)]
        args: Vec<String>,
        #[arg(long)]
        cwd: Option<String>,
        #[arg(long)]
        url: Option<String>,
        #[arg(long, value_enum, default_value_t = ModeArg::Console)]
        mode: ModeArg,
        #[arg(long)]
        make_default: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let (root_dir, manifest_path) = resolve_root_and_manifest(cli.root.as_deref());

    match cli.command {
        Commands::Sync {
            prune,
            refresh_profiles,
            dry_run,
        } => {
            let mut manifest = LibraryManifest::load_or_init(&root_dir)?;
            manifest.settings.root_dir = root_dir.to_string_lossy().to_string();
            let report = sync_library(
                &mut manifest,
                SyncOptions {
                    prune,
                    refresh_profiles,
                    dry_run,
                },
            )?;
            if !dry_run {
                manifest.save_atomic(&manifest_path)?;
            }
            println!(
                "Sync {}: +{} added, {} updated, {} missing, {} pruned, {} unchanged",
                if dry_run { "(dry-run)" } else { "complete" },
                report.added.len(),
                report.updated.len(),
                report.marked_missing.len(),
                report.pruned.len(),
                report.untouched
            );
            for id in &report.added {
                println!("  + {id}");
            }
            for id in &report.updated {
                println!("  ~ {id}");
            }
            for id in &report.marked_missing {
                println!("  ! missing: {id}");
            }
            for id in &report.pruned {
                println!("  - pruned: {id}");
            }
        }
        Commands::Validate => {
            let manifest = LibraryManifest::load(&manifest_path)?;
            let errs = manifest.validate(&root_dir);
            if errs.is_empty() {
                println!(
                    "OK: {} ({} entries across {} groups)",
                    manifest_path.display(),
                    manifest.entries.len(),
                    manifest.groups.len()
                );
                for note in manifest.notes(&root_dir) {
                    println!("Note: {note}");
                }
            } else {
                for e in &errs {
                    eprintln!("ERR: {e}");
                }
                anyhow::bail!("Validation failed with {} error(s)", errs.len());
            }
        }
        Commands::Relocate { to, dry_run } => {
            let report = relocate(&root_dir, &to, dry_run)?;
            println!(
                "{} {} -> {}",
                if dry_run { "Would move" } else { "Moved" },
                report.from.display(),
                report.to.display()
            );
            println!("Paths updated in library.json: {}", report.library_paths);
            println!("The old path stays as a link to the new folder.");
            if !report.mentions.is_empty() {
                println!("These files still name the old path (they work through the link):");
                for p in &report.mentions {
                    println!("  {}", p.display());
                }
            }
        }
        Commands::Setup {
            folder,
            dry_run,
            json,
        } => {
            let library = LibraryManifest::load_or_init(&root_dir)?;
            let report = setup(&folder, &library, &root_dir, dry_run)?;
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                print_setup(&report);
            }
        }
        Commands::List {
            group,
            json,
            pretty,
        } => {
            let manifest = LibraryManifest::load(&manifest_path)?;
            let filtered: Vec<_> = manifest
                .entries
                .iter()
                .filter(|e| group.as_ref().map(|g| &e.group == g).unwrap_or(true))
                .collect();
            if pretty {
                println!("{}", serde_json::to_string_pretty(&filtered)?);
            } else if json {
                println!("{}", serde_json::to_string(&filtered)?);
            } else {
                for e in filtered {
                    let status = if e.missing {
                        " [MISSING]"
                    } else if e.archived {
                        " [ARCHIVE]"
                    } else {
                        ""
                    };
                    println!("{:<36} | {:<18} | {}{}", e.id, e.runtime, e.name, status);
                }
            }
        }
        Commands::SetProfile {
            id,
            name,
            cmd,
            args,
            cwd,
            url,
            mode,
            make_default,
        } => {
            let mut manifest = LibraryManifest::load(&manifest_path)?;
            let entry = manifest
                .entries
                .iter_mut()
                .find(|e| e.id == id)
                .with_context(|| {
                    format!("Entry '{id}' not found in {}", manifest_path.display())
                })?;

            let profile = LaunchProfile {
                name: name.clone(),
                command: cmd,
                args,
                cwd_subpath: cwd,
                url,
                mode: mode.into(),
                env: BTreeMap::new(),
            };

            if let Some(pos) = entry.profiles.iter().position(|p| p.name == name) {
                entry.profiles[pos] = profile;
                if make_default {
                    entry.default_profile = pos;
                }
            } else {
                entry.profiles.push(profile);
                if make_default {
                    entry.default_profile = entry.profiles.len() - 1;
                }
            }
            manifest.save_atomic(&manifest_path)?;
            println!("Updated profile '{name}' on '{id}'.");
        }
    }

    Ok(())
}

fn print_setup(report: &SetupReport) {
    println!("{} ({})", report.name, report.folder.display());
    for file in &report.files {
        let status = match file.status {
            FileStatus::Written => "written",
            FileStatus::Planned => "would be written",
            FileStatus::Kept => "kept",
            FileStatus::NotNeeded => "not needed: nothing to run or test was found",
        };
        println!("  {:<9}  {status}", file.name);
    }
    if report.dry_run {
        for script in &report.scripts {
            println!("  action     {}: {}", script.name, script.command);
        }
    }
    for note in &report.notes {
        println!("  note       {note}");
    }
    if report.dry_run {
        let missing = report.files.iter().any(|f| f.status == FileStatus::Planned);
        println!(
            "{}",
            if missing {
                "Nothing was written. Run it again without --dry-run."
            } else {
                "Nothing is missing."
            }
        );
    } else if !report.scripts.is_empty() {
        println!(
            "In T3 Code, open the project's action menu and import the actions under \"From t3.json\"."
        );
    }
}
