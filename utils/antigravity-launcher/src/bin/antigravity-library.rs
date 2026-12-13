#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use antigravity_library::model::resolve_root_and_manifest;
use antigravity_library::ui::AntigravityApp;
use clap::{Parser, ValueEnum};
use eframe::egui;
use std::path::PathBuf;

#[derive(ValueEnum, Debug, Clone, Copy, PartialEq, Eq)]
enum InitialView {
    Library,
    Bots,
}

#[derive(Parser, Debug)]
#[command(
    name = "antigravity-library",
    about = "Antigravity Native Project Launcher & Unified Bot Control Panel"
)]
struct Args {
    /// Override library root directory containing library.json
    #[arg(long)]
    root: Option<PathBuf>,

    /// Initial workspace view to open (library or bots)
    #[arg(long, value_enum, default_value_t = InitialView::Library)]
    view: InitialView,

    /// Optional custom path to bot-panel-config.json
    #[arg(long)]
    bot_config: Option<PathBuf>,
}

fn main() -> eframe::Result {
    let args = Args::parse();
    let (root_dir, manifest_path) = resolve_root_and_manifest(args.root.as_deref());
    let start_in_bots = args.view == InitialView::Bots;
    let bot_config = args.bot_config;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Antigravity Library")
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([860.0, 540.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Antigravity Library",
        options,
        Box::new(move |cc| {
            Ok(Box::new(AntigravityApp::new_with_options(
                cc,
                root_dir,
                manifest_path,
                start_in_bots,
                bot_config,
            )))
        }),
    )
}
