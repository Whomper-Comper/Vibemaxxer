use crate::delete::{
    DeleteAction, execute_delete, find_all_selected_groups, prune_deleted_from_output,
};
use crate::engine::find_duplicates;
use crate::model::{
    ScanConfig, ScanMode, ScanOutput, ScanProgress, ScanStage, format_bytes, format_timestamp,
};
use crate::theme::{self, *};
use crate::tidiness::run_tidiness_scan;
use eframe::egui::{self, Align, Color32, Key, RichText, Stroke};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

mod panels;
mod results;
mod scan;
mod selection;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeepRule {
    Oldest,
    Newest,
    ShortestPath,
}

enum ScanEvent {
    Progress(ScanProgress),
    Finished(ScanOutput),
}

struct ActiveScan {
    cancel: Arc<AtomicBool>,
    rx: Receiver<ScanEvent>,
    started: Instant,
}

#[derive(Debug, Clone, Copy)]
struct PendingDeleteModal {
    action: DeleteAction,
    all_copies_groups: usize,
}

pub struct DuplicateCheckerApp {
    mode: ScanMode,
    config: ScanConfig,
    min_size_kib_text: String,
    excludes_csv: String,

    active_scan: Option<ActiveScan>,
    last_progress: Option<ScanProgress>,
    output: Option<ScanOutput>,

    selected: HashSet<PathBuf>,
    collapsed_groups: HashSet<String>,
    filter_text: String,
    focus_filter: bool,

    pending_modal: Option<PendingDeleteModal>,
    banner: Option<(String, bool, Instant)>,
}

impl DuplicateCheckerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_dirs: Vec<PathBuf>) -> Self {
        theme::apply_theme(&cc.egui_ctx);

        let mut config = ScanConfig::default();
        if !initial_dirs.is_empty() {
            config.dirs = initial_dirs;
        } else if let Some(dl) = default_user_dir("Downloads") {
            config.dirs.push(dl);
        }

        Self {
            mode: ScanMode::Duplicates,
            config,
            min_size_kib_text: "8".to_string(),
            excludes_csv: String::new(),
            active_scan: None,
            last_progress: None,
            output: None,
            selected: HashSet::new(),
            collapsed_groups: HashSet::new(),
            filter_text: String::new(),
            focus_filter: false,
            pending_modal: None,
            banner: None,
        }
    }

    fn set_banner(&mut self, msg: impl Into<String>, is_err: bool) {
        self.banner = Some((msg.into(), is_err, Instant::now()));
    }

    fn sync_config_inputs(&mut self) {
        let kib = self
            .min_size_kib_text
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| *v >= 0.0)
            .unwrap_or(8.0);
        self.config.min_size_bytes = (kib * 1024.0).round() as u64;
        self.config.exclude_patterns = self
            .excludes_csv
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
    }
}

impl eframe::App for DuplicateCheckerApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_scan();
        if !ctx.egui_wants_keyboard_input() && ctx.input(|i| i.key_pressed(Key::Slash)) {
            self.focus_filter = true;
        }
        if self.active_scan.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw_top_bar(ui);
        self.draw_bottom_bar(ui);
        self.draw_sidebar(ui);
        self.draw_central(ui);

        let ctx = ui.ctx().clone();
        self.draw_confirm_modal(&ctx);
    }
}

fn default_user_dir(rel: &str) -> Option<PathBuf> {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)?;
    let full = base.join(rel);
    full.is_dir().then_some(full)
}

fn reveal_in_explorer(path: &Path) {
    #[cfg(windows)]
    {
        let _ = Command::new("explorer.exe")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(not(windows))]
    {
        if let Some(parent) = path.parent() {
            let _ = Command::new("xdg-open").arg(parent).spawn();
        }
    }
}
