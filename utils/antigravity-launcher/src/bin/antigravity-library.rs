#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use antigravity_library::model::resolve_root_and_manifest;
use antigravity_library::ui::AntigravityApp;
use clap::Parser;
use eframe::egui;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "antigravity-library", about = "Antigravity Native Project Launcher")]
struct Args {
    #[arg(long)]
    root: Option<PathBuf>,
}

fn main() -> eframe::Result {
    let args = Args::parse();
    let (root_dir, manifest_path) = resolve_root_and_manifest(args.root.as_deref());

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Antigravity Library")
            .with_inner_size([1180.0, 740.0])
            .with_min_inner_size([840.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Antigravity Library",
        options,
        Box::new(move |cc| Ok(Box::new(AntigravityApp::new(cc, root_dir, manifest_path)))),
    )
}
