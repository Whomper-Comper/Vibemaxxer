#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use clap::Parser;
use czkawka_lite::ui::DuplicateCheckerApp;
use eframe::egui;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "czkawka-lite",
    about = "Cut-down pure-Rust duplicate file checker GUI (Rule 15 pure-black egui)"
)]
struct Args {
    /// Initial directory (or directories) to scan
    #[arg(long = "dir", value_name = "PATH")]
    dirs: Vec<PathBuf>,
}

fn main() -> eframe::Result {
    let args = Args::parse();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Czkawka Lite — Duplicate File Checker")
            .with_inner_size([1180.0, 740.0])
            .with_min_inner_size([860.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Czkawka Lite",
        options,
        Box::new(move |cc| Ok(Box::new(DuplicateCheckerApp::new(cc, args.dirs)))),
    )
}
