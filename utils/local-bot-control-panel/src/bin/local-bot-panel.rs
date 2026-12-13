#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use clap::Parser;
use eframe::egui;
use local_bot_control_panel::config::{BotStore, default_antigravity_root, resolve_config_path};
use local_bot_control_panel::ui::StandaloneBotPanelApp;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "local-bot-panel",
    about = "Dual-mode Windows Local + Oracle Cloud VM (SSH/PM2) Discord Bot Control Panel"
)]
struct Args {
    /// Path to bot-panel-config.json (or Oracle config.json)
    #[arg(long)]
    config: Option<PathBuf>,

    /// Optional Antigravity Library root folder (used for importing Discord bots from library.json)
    #[arg(long)]
    library_root: Option<PathBuf>,

    /// Optional path to an Oracle Bot Control Panel config.json to import on startup
    #[arg(long)]
    import_oracle: Option<PathBuf>,

    /// Apply imports and save config without launching the GUI window
    #[arg(long)]
    headless: bool,
}

fn main() -> eframe::Result {
    let args = Args::parse();
    let library_root = args.library_root.or_else(|| {
        let def = default_antigravity_root();
        def.is_dir().then_some(def)
    });
    let config_path = resolve_config_path(args.config.as_deref(), library_root.as_deref());

    if let Some(oracle_cfg) = args.import_oracle.as_deref()
        && let Ok(mut store) = BotStore::load_or_init(&config_path)
    {
        if store.import_from_oracle_config(oracle_cfg).is_ok() {
            let _ = store.save_atomic(&config_path);
        }
    }

    if args.headless {
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Local Bot Control Panel")
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Local Bot Control Panel",
        options,
        Box::new(move |cc| {
            Ok(Box::new(StandaloneBotPanelApp::new(
                cc,
                config_path,
                library_root,
            )))
        }),
    )
}
