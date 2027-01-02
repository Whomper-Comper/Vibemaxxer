use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;
use tesla::config::{CONFIG_FILE_NAME, TeslaConfig};
use tesla::discover::{
    DiscoverOptions, ToolAvailability, discover_workspace, strip_verbatim_prefix,
};
use tesla::hygiene::run_hygiene;
use tesla::logs::{RollOptions, roll_log, summarize_stats};
use tesla::model::{RunMode, RunReport};
use tesla::report::{render_detect_human, render_human_report, render_json};
use tesla::runner::{DEFAULT_MAX_TAIL_BYTES, DEFAULT_MAX_TAIL_LINES, RunOptions, execute_checks};

#[derive(Parser, Debug)]
#[command(
    name = "tesla",
    version,
    about = "Tesla — universal, token-efficient multi-stack test runner, static hygiene scanner & log compactor"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(ValueEnum, Debug, Clone, Copy)]
enum ModeArg {
    Quick,
    Standard,
    Full,
}

impl From<ModeArg> for RunMode {
    fn from(m: ModeArg) -> Self {
        match m {
            ModeArg::Quick => RunMode::Quick,
            ModeArg::Standard => RunMode::Standard,
            ModeArg::Full => RunMode::Full,
        }
    }
}

#[derive(Args, Debug)]
struct RunArgs {
    /// Root repository or workspace folder (defaults to current directory)
    #[arg(default_value = ".")]
    path: PathBuf,

    /// Verification depth: quick (syntax/typecheck/hygiene), standard (tests + lint + hygiene), full (+ fmt & no-default-features)
    #[arg(long, value_enum, default_value_t = ModeArg::Standard)]
    mode: ModeArg,

    /// Only these comma-separated stacks: rust,ant,node,python,agent_instructions,custom.
    /// `ant` also covers the Agent-Instructions suites and custom checks that ANT runs
    #[arg(long, value_delimiter = ',')]
    only: Vec<String>,

    /// Skip comma-separated check kinds or IDs (fmt,clippy,lint,test,typecheck,hygiene)
    #[arg(long, value_delimiter = ',')]
    skip: Vec<String>,

    /// Only targets whose relative path (or custom check name) contains this text
    #[arg(long)]
    filter: Option<String>,

    /// Only run targets touched in git status (fast incremental verification)
    #[arg(long)]
    changed: bool,

    /// Per-check timeout in seconds (kills entire Windows Job Object process tree on timeout)
    #[arg(long)]
    timeout: Option<u64>,

    /// Treat warnings (clippy/fmt/hygiene warns) as failures
    #[arg(long)]
    strict: bool,

    /// Stop immediately after the first failing check
    #[arg(long)]
    fail_fast: bool,

    /// Skip static hygiene checks
    #[arg(long)]
    no_hygiene: bool,

    /// JSON for scripts; the plain text says the same in fewer tokens
    #[arg(long)]
    json: bool,

    /// Pretty-print JSON output (implies --json)
    #[arg(long)]
    pretty: bool,

    /// Include raw output tail even for passing checks
    #[arg(long)]
    verbose: bool,

    /// Max output tail lines kept per check (default 25)
    #[arg(long, default_value_t = DEFAULT_MAX_TAIL_LINES)]
    max_lines: usize,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Auto-detect stacks, run hygiene + tests + linters, and print pass/fail summary
    Run(RunArgs),

    /// Discover project targets and planned checks without executing anything
    Detect {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long, value_enum, default_value_t = ModeArg::Standard)]
        mode: ModeArg,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        pretty: bool,
    },

    /// Run only static code-hygiene checks (secrets, personal paths, AGENTS.md cap, links, library.json)
    Hygiene {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        pretty: bool,
    },

    /// Write a starter .tesla.toml config in the target directory
    Init {
        #[arg(default_value = ".")]
        path: PathBuf,
        #[arg(long)]
        force: bool,
    },

    /// Strip ANSI, fold external stack frames, deduplicate repeats & extract error blocks from a log or stdin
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

    /// Show line, error, warning, and top repeated signature counts for a log or stdin
    LogStats {
        /// Log file path (omit or pass '-' to read from stdin)
        file: Option<PathBuf>,
        /// Emit compact JSON
        #[arg(long)]
        json: bool,
    },
}

/// The absolute folder to work on. A mistyped one is an error, not a project without tests.
fn resolve_root(path: &Path) -> Result<PathBuf> {
    if !path.is_dir() {
        anyhow::bail!("not a folder: {}", path.display());
    }
    let abs = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    Ok(strip_verbatim_prefix(abs))
}

fn read_log_input(file: Option<PathBuf>) -> Result<(String, String)> {
    match file {
        Some(p) if p.as_os_str() != "-" => {
            let raw = fs::read_to_string(&p)
                .with_context(|| format!("Failed to read {}", p.display()))?;
            Ok((p.to_string_lossy().replace('\\', "/"), raw))
        }
        _ => {
            let mut raw = String::new();
            io::stdin()
                .read_to_string(&mut raw)
                .context("Failed to read stdin")?;
            Ok(("stdin".to_string(), raw))
        }
    }
}

fn main() -> ExitCode {
    match run_cli() {
        Ok(ok) => {
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("tesla error: {e:#}");
            ExitCode::from(2)
        }
    }
}

fn run_cli() -> Result<bool> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Run(args) => {
            let started = Instant::now();
            let root = resolve_root(&args.path)?;
            let config = TeslaConfig::load_or_default(&root)?;
            let tools = ToolAvailability::detect();
            let mode: RunMode = args.mode.into();

            let skip_hygiene = args.no_hygiene
                || !config.hygiene.enabled
                || args.skip.iter().any(|s| s.eq_ignore_ascii_case("hygiene"))
                || config
                    .skip_checks
                    .iter()
                    .any(|s| s.eq_ignore_ascii_case("hygiene"));

            let discover_opts = DiscoverOptions {
                mode,
                only_stacks: args.only,
                skip_kinds: args.skip,
                path_filter: args.filter,
                changed_only: args.changed,
                timeout_override: args.timeout,
                strict: args.strict,
            };
            let plan = discover_workspace(&root, &config, &discover_opts, &tools)?;

            let run_opts = RunOptions {
                verbose: args.verbose,
                strict: args.strict,
                fail_fast: args.fail_fast,
                max_tail_lines: args.max_lines,
                max_tail_bytes: DEFAULT_MAX_TAIL_BYTES,
            };
            let (hygiene_findings, checks) = std::thread::scope(|scope| {
                let hygiene =
                    (!skip_hygiene).then(|| scope.spawn(|| run_hygiene(&root, &config.hygiene)));
                let checks = execute_checks(&plan.checks, run_opts);
                let findings = hygiene.map(|h| h.join().expect("hygiene scan panicked"));
                (findings.unwrap_or_default(), checks)
            });

            let mut report = RunReport {
                root: root.to_string_lossy().to_string(),
                mode,
                duration_ms: started.elapsed().as_millis() as u64,
                overall_ok: true,
                no_checks: plan.no_checks,
                totals: Default::default(),
                targets: plan.targets,
                checks,
                hygiene_findings,
                hygiene_ran: !skip_hygiene,
            };
            report.recompute(args.strict);

            if args.json || args.pretty {
                println!("{}", render_json(&report, args.pretty)?);
            } else {
                print!("{}", render_human_report(&report, args.verbose));
            }
            Ok(report.overall_ok)
        }
        Commands::Detect {
            path,
            mode,
            json,
            pretty,
        } => {
            let root = resolve_root(&path)?;
            let config = TeslaConfig::load_or_default(&root)?;
            let tools = ToolAvailability::detect();
            let plan = discover_workspace(
                &root,
                &config,
                &DiscoverOptions {
                    mode: mode.into(),
                    ..Default::default()
                },
                &tools,
            )?;
            if json || pretty {
                let out = if pretty {
                    serde_json::to_string_pretty(&plan.targets)?
                } else {
                    serde_json::to_string(&plan.targets)?
                };
                println!("{out}");
            } else {
                print!("{}", render_detect_human(&plan.targets));
            }
            Ok(true)
        }
        Commands::Hygiene {
            path,
            strict,
            json,
            pretty,
        } => {
            let started = Instant::now();
            let root = resolve_root(&path)?;
            let config = TeslaConfig::load_or_default(&root)?;
            let findings = run_hygiene(&root, &config.hygiene);
            let mut report = RunReport {
                root: root.to_string_lossy().to_string(),
                mode: RunMode::Quick,
                duration_ms: started.elapsed().as_millis() as u64,
                overall_ok: true,
                no_checks: (!config.hygiene.enabled)
                    .then(|| "hygiene is turned off in the config file".to_string()),
                totals: Default::default(),
                targets: Vec::new(),
                checks: Vec::new(),
                hygiene_findings: findings,
                hygiene_ran: config.hygiene.enabled,
            };
            report.recompute(strict);
            if json || pretty {
                println!("{}", render_json(&report, pretty)?);
            } else {
                print!("{}", render_human_report(&report, false));
            }
            Ok(report.overall_ok)
        }
        Commands::Init { path, force } => {
            let dest = path.join(CONFIG_FILE_NAME);
            if dest.exists() && !force {
                anyhow::bail!(
                    "{} already exists (pass --force to overwrite).",
                    dest.display()
                );
            }
            fs::write(&dest, TeslaConfig::sample_toml())?;
            println!("Created {}", dest.display());
            Ok(true)
        }
        Commands::Roll {
            file,
            budget,
            context,
            keep_external,
            json,
        } => {
            let (source, raw) = read_log_input(file)?;
            let report = roll_log(
                &source,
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
                    "tesla roll ({}) | {} -> {} lines | {} err, {} warn | deduped {}, folded {} frames",
                    report.source,
                    report.input_lines,
                    report.output_lines,
                    report.error_count,
                    report.warn_count,
                    report.deduped_lines,
                    report.folded_frames
                );
                if !report.project_refs.is_empty() {
                    println!("Refs: {}", report.project_refs.join(", "));
                }
                for line in &report.lines {
                    println!("{line}");
                }
            }
            Ok(true)
        }
        Commands::LogStats { file, json } => {
            let (source, raw) = read_log_input(file)?;
            let report = summarize_stats(&source, &raw);
            if json {
                println!("{}", serde_json::to_string(&report)?);
            } else {
                println!(
                    "tesla log-stats ({}) | {} lines | {} err, {} warn",
                    report.source, report.input_lines, report.error_count, report.warn_count
                );
                for item in &report.top_repeated {
                    println!("  [×{}] {}", item.count, item.sample);
                }
            }
            Ok(true)
        }
    }
}
