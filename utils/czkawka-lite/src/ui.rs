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

    fn start_scan(&mut self) {
        if self.active_scan.is_some() {
            return;
        }
        self.sync_config_inputs();
        if self.config.dirs.is_empty() {
            self.set_banner("Add at least one folder before scanning.", true);
            return;
        }

        self.selected.clear();
        self.collapsed_groups.clear();
        self.output = None;
        self.last_progress = Some(ScanProgress {
            stage: ScanStage::Walking,
            items_done: 0,
            items_total: 0,
            bytes_done: 0,
            bytes_total: 0,
            message: "Starting scan...".to_string(),
        });

        let mode = self.mode;
        let cfg = self.config.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);
        let (tx, rx) = mpsc::channel();

        thread::spawn(move || {
            let (ptx, prx) = mpsc::channel();
            let tx_prog = tx.clone();
            let forwarder = thread::spawn(move || {
                while let Ok(p) = prx.recv() {
                    if tx_prog.send(ScanEvent::Progress(p)).is_err() {
                        break;
                    }
                }
            });

            let result = match mode {
                ScanMode::Duplicates => find_duplicates(&cfg, &cancel_worker, Some(&ptx)),
                _ => run_tidiness_scan(mode, &cfg, &cancel_worker, Some(&ptx)),
            };
            drop(ptx);
            let _ = forwarder.join();
            let _ = tx.send(ScanEvent::Finished(result));
        });

        self.active_scan = Some(ActiveScan {
            cancel,
            rx,
            started: Instant::now(),
        });
    }

    fn stop_scan(&mut self) {
        if let Some(scan) = &self.active_scan {
            scan.cancel.store(true, Ordering::Relaxed);
            self.set_banner("Stopping scan...", false);
        }
    }

    fn poll_scan(&mut self) {
        let Some(scan) = &self.active_scan else {
            return;
        };
        let mut finished: Option<ScanOutput> = None;
        while let Ok(ev) = scan.rx.try_recv() {
            match ev {
                ScanEvent::Progress(p) => self.last_progress = Some(p),
                ScanEvent::Finished(out) => finished = Some(out),
            }
        }
        if let Some(out) = finished {
            let was_cancelled = scan.cancel.load(Ordering::Relaxed);
            self.active_scan = None;
            if was_cancelled {
                self.set_banner("Scan cancelled.", true);
            } else {
                let summary = match out.mode {
                    ScanMode::Duplicates => format!(
                        "Found {} groups ({} extra files, {} reclaimable) in {:.2}s",
                        out.groups.len(),
                        out.total_duplicate_extra_files(),
                        format_bytes(out.total_wasted_bytes()),
                        out.stats.duration_ms as f64 / 1000.0
                    ),
                    ScanMode::EmptyFolders => {
                        format!("Found {} empty folders.", out.empty_folders.len())
                    }
                    ScanMode::EmptyFiles => {
                        format!("Found {} empty files.", out.empty_files.len())
                    }
                    ScanMode::TempFiles => {
                        format!("Found {} temp / .bak files.", out.temp_files.len())
                    }
                };
                self.set_banner(summary, false);
            }
            self.output = Some(out);
        }
    }

    fn apply_keep_rule(&mut self, rule: KeepRule) {
        let Some(out) = &self.output else {
            return;
        };
        self.selected.clear();
        for group in &out.groups {
            if group.files.len() < 2 {
                continue;
            }
            let keep_idx = match rule {
                KeepRule::Oldest => group
                    .files
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, f)| (f.modified_unix, f.path.as_os_str().len()))
                    .map(|(i, _)| i)
                    .unwrap_or(0),
                KeepRule::Newest => group
                    .files
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, f)| {
                        (f.modified_unix, std::cmp::Reverse(f.path.as_os_str().len()))
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(0),
                KeepRule::ShortestPath => group
                    .files
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, f)| (f.path.as_os_str().len(), f.modified_unix))
                    .map(|(i, _)| i)
                    .unwrap_or(0),
            };
            for (i, rec) in group.files.iter().enumerate() {
                if i != keep_idx {
                    self.selected.insert(rec.path.clone());
                }
            }
        }
    }

    fn select_all_tidiness(&mut self) {
        let Some(out) = &self.output else {
            return;
        };
        self.selected.clear();
        let q = self.filter_text.trim().to_ascii_lowercase();
        let matches_q =
            |p: &Path| q.is_empty() || p.to_string_lossy().to_ascii_lowercase().contains(&q);
        match out.mode {
            ScanMode::EmptyFolders => {
                for p in &out.empty_folders {
                    if matches_q(p) {
                        self.selected.insert(p.clone());
                    }
                }
            }
            ScanMode::EmptyFiles => {
                for r in &out.empty_files {
                    if matches_q(&r.path) {
                        self.selected.insert(r.path.clone());
                    }
                }
            }
            ScanMode::TempFiles => {
                for r in &out.temp_files {
                    if matches_q(&r.path) {
                        self.selected.insert(r.path.clone());
                    }
                }
            }
            ScanMode::Duplicates => {}
        }
    }

    fn selected_bytes(&self) -> u64 {
        let Some(out) = &self.output else {
            return 0;
        };
        match out.mode {
            ScanMode::Duplicates => out
                .groups
                .iter()
                .flat_map(|g| g.files.iter())
                .filter(|f| self.selected.contains(&f.path))
                .map(|f| f.size)
                .sum(),
            ScanMode::EmptyFiles => out
                .empty_files
                .iter()
                .filter(|f| self.selected.contains(&f.path))
                .map(|f| f.size)
                .sum(),
            ScanMode::TempFiles => out
                .temp_files
                .iter()
                .filter(|f| self.selected.contains(&f.path))
                .map(|f| f.size)
                .sum(),
            ScanMode::EmptyFolders => 0,
        }
    }

    fn request_delete(&mut self, action: DeleteAction) {
        if self.selected.is_empty() {
            return;
        }
        let all_copies_groups = self
            .output
            .as_ref()
            .filter(|o| o.mode == ScanMode::Duplicates)
            .map(|o| find_all_selected_groups(&o.groups, &self.selected).len())
            .unwrap_or(0);

        if action == DeleteAction::Permanent || all_copies_groups > 0 {
            self.pending_modal = Some(PendingDeleteModal {
                action,
                all_copies_groups,
            });
        } else {
            self.perform_delete(action);
        }
    }

    fn perform_delete(&mut self, action: DeleteAction) {
        let paths: Vec<PathBuf> = self.selected.iter().cloned().collect();
        let res = execute_delete(&paths, self.mode, action);
        let deleted_set: HashSet<PathBuf> = res.deleted.iter().cloned().collect();
        for p in &deleted_set {
            self.selected.remove(p);
        }
        if let Some(out) = &mut self.output {
            prune_deleted_from_output(out, &deleted_set);
        }
        let verb = if action == DeleteAction::RecycleBin {
            "Moved to Recycle Bin"
        } else {
            "Permanently deleted"
        };
        if res.failed.is_empty() {
            self.set_banner(
                format!(
                    "{verb}: {} item(s) ({})",
                    res.deleted.len(),
                    format_bytes(res.bytes_reclaimed)
                ),
                false,
            );
        } else {
            self.set_banner(
                format!(
                    "{verb}: {} ok, {} failed ({})",
                    res.deleted.len(),
                    res.failed.len(),
                    res.failed[0].1
                ),
                true,
            );
        }
    }

    fn export_json(&mut self) {
        let Some(out) = &self.output else {
            self.set_banner("Run a scan before exporting.", true);
            return;
        };
        let Some(dest) = rfd::FileDialog::new()
            .set_file_name("czkawka-lite-report.json")
            .add_filter("JSON", &["json"])
            .save_file()
        else {
            return;
        };
        match serde_json::to_string_pretty(out)
            .map_err(anyhow::Error::from)
            .and_then(|json| Ok(fs::write(&dest, json)?))
        {
            Ok(()) => self.set_banner(format!("Exported report to {}", dest.display()), false),
            Err(e) => self.set_banner(format!("Export failed: {e}"), true),
        }
    }

    fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("cz_top_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14, 9)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("CZKAWKA LITE")
                            .strong()
                            .size(14.0)
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(8.0);

                    let scanning = self.active_scan.is_some();
                    for mode in [
                        ScanMode::Duplicates,
                        ScanMode::EmptyFolders,
                        ScanMode::EmptyFiles,
                        ScanMode::TempFiles,
                    ] {
                        let active = self.mode == mode;
                        let btn = egui::Button::new(
                            RichText::new(mode.label())
                                .size(11.0)
                                .strong()
                                .color(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                        )
                        .fill(if active { BG_ACTIVE } else { BG_SURFACE })
                        .stroke(Stroke::new(
                            1.0,
                            if active {
                                BORDER_FOCUS
                            } else {
                                BORDER_HAIRLINE
                            },
                        ));
                        if ui.add_enabled(!scanning, btn).clicked() && self.mode != mode {
                            self.mode = mode;
                            self.output = None;
                            self.selected.clear();
                            self.last_progress = None;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let export_btn = egui::Button::new(
                            RichText::new("EXPORT JSON")
                                .size(11.0)
                                .color(TEXT_SECONDARY),
                        );
                        if ui
                            .add_enabled(self.output.is_some() && !scanning, export_btn)
                            .clicked()
                        {
                            self.export_json();
                        }

                        if scanning {
                            let stop_btn = egui::Button::new(
                                RichText::new("■ STOP")
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT_DEL);
                            if ui.add(stop_btn).clicked() {
                                self.stop_scan();
                            }
                        } else {
                            let scan_btn = egui::Button::new(
                                RichText::new("▶ SCAN")
                                    .size(11.5)
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT_SCAN);
                            if ui.add(scan_btn).clicked() {
                                self.start_scan();
                            }
                        }
                    });
                });

                if let Some(scan) = &self.active_scan
                    && let Some(prog) = &self.last_progress
                {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let secs = scan.started.elapsed().as_secs_f32();
                        ui.label(
                            RichText::new(format!(
                                "{} • {} ({secs:.1}s)",
                                prog.stage.label(),
                                prog.message
                            ))
                            .size(11.0)
                            .color(ACCENT_SYS),
                        );
                    });
                    let frac = prog.fraction();
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .desired_height(4.0)
                            .fill(ACCENT_SCAN),
                    );
                }
            });
    }

    fn draw_sidebar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("cz_sidebar")
            .default_size(285.0)
            .min_size(240.0)
            .max_size(380.0)
            .frame(panel_frame(BG_PANEL))
            .show(ui, |ui| {
                let scanning = self.active_scan.is_some();

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("SCAN FOLDERS")
                            .size(11.0)
                            .strong()
                            .color(TEXT_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(!scanning, egui::Button::new("+ ADD"))
                            .clicked()
                            && let Some(folder) = rfd::FileDialog::new().pick_folder()
                        {
                            if !self.config.dirs.contains(&folder) {
                                self.config.dirs.push(folder);
                            }
                        }
                    });
                });

                // Quick-add common user folders
                ui.horizontal_wrapped(|ui| {
                    for (label, dir) in [
                        ("Downloads", default_user_dir("Downloads")),
                        ("Documents", default_user_dir("Documents")),
                        ("Desktop", default_user_dir("Desktop")),
                        (
                            "Projects",
                            Some(toolkit_core::projects::projects_dir()).filter(|p| p.is_dir()),
                        ),
                    ] {
                        if let Some(p) = dir {
                            let already = self.config.dirs.contains(&p);
                            let chip = egui::Button::new(
                                RichText::new(format!("+ {label}"))
                                    .size(10.5)
                                    .color(if already { TEXT_MUTED } else { TEXT_SECONDARY }),
                            );
                            if ui.add_enabled(!scanning && !already, chip).clicked() {
                                self.config.dirs.push(p);
                            }
                        }
                    }
                });

                ui.add_space(4.0);
                let mut remove_idx: Option<usize> = None;
                egui::ScrollArea::vertical()
                    .id_salt("folders_list")
                    .max_height(150.0)
                    .show(ui, |ui| {
                        if self.config.dirs.is_empty() {
                            ui.label(
                                RichText::new("No folders added.")
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                            );
                        }
                        for (idx, dir) in self.config.dirs.iter().enumerate() {
                            card_frame(10)
                                .inner_margin(egui::Margin::symmetric(8, 5))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.add_enabled(
                                            !scanning,
                                            egui::Button::new(RichText::new("×").size(11.0)),
                                        )
                                        .clicked()
                                        .then(|| remove_idx = Some(idx));
                                        ui.label(
                                            RichText::new(dir.to_string_lossy().as_ref())
                                                .size(11.0)
                                                .color(TEXT_PRIMARY),
                                        );
                                    });
                                });
                        }
                    });
                if let Some(idx) = remove_idx {
                    self.config.dirs.remove(idx);
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                ui.label(
                    RichText::new("OPTIONS")
                        .size(11.0)
                        .strong()
                        .color(TEXT_SECONDARY),
                );
                if self.mode == ScanMode::Duplicates {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Min size (KiB):")
                                .size(11.5)
                                .color(TEXT_SECONDARY),
                        );
                        ui.add_enabled(
                            !scanning,
                            egui::TextEdit::singleline(&mut self.min_size_kib_text)
                                .desired_width(64.0),
                        );
                    });
                    ui.horizontal(|ui| {
                        for (lbl, kib) in [
                            ("1B", "0.001"),
                            ("8K", "8"),
                            ("1M", "1024"),
                            ("10M", "10240"),
                        ] {
                            if ui
                                .add_enabled(
                                    !scanning,
                                    egui::Button::new(RichText::new(lbl).size(10.0)),
                                )
                                .clicked()
                            {
                                self.min_size_kib_text = kib.to_string();
                            }
                        }
                    });
                }

                ui.label(
                    RichText::new("Exclude (comma-separated):")
                        .size(11.0)
                        .color(TEXT_SECONDARY),
                );
                ui.add_enabled(
                    !scanning,
                    egui::TextEdit::singleline(&mut self.excludes_csv)
                        .hint_text("*.log, build, dist")
                        .desired_width(f32::INFINITY),
                );

                ui.add_enabled(
                    !scanning,
                    egui::Checkbox::new(
                        &mut self.config.use_default_excludes,
                        "Dev excludes (.git, node_modules, target, .venv)",
                    ),
                );
                ui.add_enabled(
                    !scanning,
                    egui::Checkbox::new(
                        &mut self.config.use_safe_guard,
                        "Safe guard (.libraryignore, runtime DLLs, My Games .bak)",
                    ),
                );
                if self.mode == ScanMode::Duplicates {
                    ui.add_enabled(
                        !scanning,
                        egui::Checkbox::new(
                            &mut self.config.skip_hardlinks,
                            "Skip NTFS hardlinks (file-id)",
                        ),
                    );
                }
                ui.add_enabled(
                    !scanning,
                    egui::Checkbox::new(
                        &mut self.config.skip_reparse_points,
                        "Skip junctions & symlinks",
                    ),
                );

                if let Some(out) = &self.output {
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("SCAN SUMMARY")
                            .size(11.0)
                            .strong()
                            .color(TEXT_SECONDARY),
                    );
                    card_frame(10).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        stat_row(ui, "Files scanned", &out.stats.files_visited.to_string());
                        stat_row(ui, "Dirs walked", &out.stats.dirs_visited.to_string());
                        stat_row(
                            ui,
                            "Hardlinks skipped",
                            &out.stats.skipped_hardlinks.to_string(),
                        );
                        stat_row(ui, "Excluded", &out.stats.skipped_excluded.to_string());
                        stat_row(ui, "Safe-guarded", &out.stats.skipped_protected.to_string());
                        stat_row(
                            ui,
                            "Duration",
                            &format!("{:.2}s", out.stats.duration_ms as f64 / 1000.0),
                        );
                        if out.mode == ScanMode::Duplicates {
                            stat_row(ui, "Duplicate groups", &out.groups.len().to_string());
                            stat_row(ui, "Reclaimable", &format_bytes(out.total_wasted_bytes()));
                        }
                    });
                }
            });
    }

    fn draw_central(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default()
            .frame(panel_frame(BG_CANVAS))
            .show(ui, |ui| {
                // Toolbar
                ui.horizontal(|ui| {
                    let filter_edit = egui::TextEdit::singleline(&mut self.filter_text)
                        .hint_text("Filter path or filename (/)...")
                        .desired_width(240.0);
                    let resp = ui.add(filter_edit);
                    if self.focus_filter {
                        resp.request_focus();
                        self.focus_filter = false;
                    }

                    if self.output.is_some() {
                        if self.mode == ScanMode::Duplicates {
                            if ui.button("Keep Oldest").clicked() {
                                self.apply_keep_rule(KeepRule::Oldest);
                            }
                            if ui.button("Keep Newest").clicked() {
                                self.apply_keep_rule(KeepRule::Newest);
                            }
                            if ui.button("Keep Shortest Path").clicked() {
                                self.apply_keep_rule(KeepRule::ShortestPath);
                            }
                        } else if ui.button("Select All").clicked() {
                            self.select_all_tidiness();
                        }
                        if ui.button("Clear Selection").clicked() {
                            self.selected.clear();
                        }
                    }
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                let Some(out) = self.output.clone() else {
                    ui.centered_and_justified(|ui| {
                        let msg = if self.active_scan.is_some() {
                            "Scanning..."
                        } else {
                            "Select folders on the left and press ▶ SCAN."
                        };
                        ui.label(RichText::new(msg).color(TEXT_MUTED));
                    });
                    return;
                };

                let q = self.filter_text.trim().to_ascii_lowercase();
                egui::ScrollArea::vertical()
                    .id_salt("results_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match out.mode {
                        ScanMode::Duplicates => self.draw_duplicates_list(ui, &out, &q),
                        ScanMode::EmptyFolders => self.draw_path_list(
                            ui,
                            &out.empty_folders,
                            &q,
                            "No empty folders found.",
                        ),
                        ScanMode::EmptyFiles => {
                            self.draw_record_list(ui, &out.empty_files, &q, "No empty files found.")
                        }
                        ScanMode::TempFiles => self.draw_record_list(
                            ui,
                            &out.temp_files,
                            &q,
                            "No temp / .bak files found.",
                        ),
                    });
            });
    }

    fn draw_duplicates_list(&mut self, ui: &mut egui::Ui, out: &ScanOutput, q: &str) {
        if out.groups.is_empty() {
            ui.label(RichText::new("No duplicate files found.").color(TEXT_MUTED));
            return;
        }

        let mut shown = 0usize;
        for (idx, group) in out.groups.iter().enumerate() {
            if !q.is_empty()
                && !group
                    .files
                    .iter()
                    .any(|f| f.path.to_string_lossy().to_ascii_lowercase().contains(q))
            {
                continue;
            }
            shown += 1;
            let collapsed = self.collapsed_groups.contains(&group.hash);
            let checked_in_group = group
                .files
                .iter()
                .filter(|f| self.selected.contains(&f.path))
                .count();
            let all_selected = checked_in_group == group.files.len();

            card_frame(10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let toggle_lbl = if collapsed { "▶" } else { "▼" };
                    if ui.small_button(toggle_lbl).clicked() {
                        if collapsed {
                            self.collapsed_groups.remove(&group.hash);
                        } else {
                            self.collapsed_groups.insert(group.hash.clone());
                        }
                    }
                    ui.label(
                        RichText::new(format!(
                            "Group #{} • {} files • {} each • {} wasted",
                            idx + 1,
                            group.files.len(),
                            format_bytes(group.size),
                            format_bytes(group.wasted_bytes)
                        ))
                        .strong()
                        .size(12.0)
                        .color(TEXT_PRIMARY),
                    );
                    if all_selected {
                        ui.label(
                            RichText::new("ALL COPIES SELECTED")
                                .size(10.5)
                                .strong()
                                .color(ACCENT_ERR),
                        );
                    } else if checked_in_group > 0 {
                        ui.label(
                            RichText::new(format!(
                                "{checked_in_group}/{} selected",
                                group.files.len()
                            ))
                            .size(10.5)
                            .color(ACCENT_SYS),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let short_hash = &group.hash[..group.hash.len().min(12)];
                        ui.label(
                            RichText::new(format!("blake3:{short_hash}"))
                                .monospace()
                                .size(10.5)
                                .color(TEXT_MUTED),
                        );
                    });
                });

                if !collapsed {
                    ui.add_space(4.0);
                    for rec in &group.files {
                        let mut is_sel = self.selected.contains(&rec.path);
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut is_sel, "").changed() {
                                if is_sel {
                                    self.selected.insert(rec.path.clone());
                                } else {
                                    self.selected.remove(&rec.path);
                                }
                            }
                            if ui.small_button("OPEN").clicked() {
                                reveal_in_explorer(&rec.path);
                            }
                            ui.label(
                                RichText::new(format_timestamp(rec.modified_unix))
                                    .monospace()
                                    .size(11.0)
                                    .color(TEXT_SECONDARY),
                            );
                            ui.label(
                                RichText::new(rec.path.to_string_lossy().as_ref())
                                    .size(11.5)
                                    .color(if is_sel { ACCENT_WARN } else { TEXT_PRIMARY }),
                            );
                        });
                    }
                }
            });
            ui.add_space(4.0);
        }

        if shown == 0 {
            ui.label(RichText::new("No groups match your filter.").color(TEXT_MUTED));
        }
    }

    fn draw_path_list(&mut self, ui: &mut egui::Ui, paths: &[PathBuf], q: &str, empty_msg: &str) {
        if paths.is_empty() {
            ui.label(RichText::new(empty_msg).color(TEXT_MUTED));
            return;
        }
        for path in paths {
            let s = path.to_string_lossy();
            if !q.is_empty() && !s.to_ascii_lowercase().contains(q) {
                continue;
            }
            let mut is_sel = self.selected.contains(path);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut is_sel, "").changed() {
                    if is_sel {
                        self.selected.insert(path.clone());
                    } else {
                        self.selected.remove(path);
                    }
                }
                if ui.small_button("OPEN").clicked() {
                    reveal_in_explorer(path);
                }
                ui.label(RichText::new(s.as_ref()).size(11.5).color(TEXT_PRIMARY));
            });
        }
    }

    fn draw_record_list(
        &mut self,
        ui: &mut egui::Ui,
        records: &[crate::model::FileRecord],
        q: &str,
        empty_msg: &str,
    ) {
        if records.is_empty() {
            ui.label(RichText::new(empty_msg).color(TEXT_MUTED));
            return;
        }
        for rec in records {
            let s = rec.path.to_string_lossy();
            if !q.is_empty() && !s.to_ascii_lowercase().contains(q) {
                continue;
            }
            let mut is_sel = self.selected.contains(&rec.path);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut is_sel, "").changed() {
                    if is_sel {
                        self.selected.insert(rec.path.clone());
                    } else {
                        self.selected.remove(&rec.path);
                    }
                }
                if ui.small_button("OPEN").clicked() {
                    reveal_in_explorer(&rec.path);
                }
                ui.label(
                    RichText::new(format!("{:>9}", format_bytes(rec.size)))
                        .monospace()
                        .size(11.0)
                        .color(ACCENT_SYS),
                );
                ui.label(
                    RichText::new(format_timestamp(rec.modified_unix))
                        .monospace()
                        .size(11.0)
                        .color(TEXT_SECONDARY),
                );
                ui.label(RichText::new(s.as_ref()).size(11.5).color(TEXT_PRIMARY));
            });
        }
    }

    fn draw_bottom_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("cz_bottom_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                    .inner_margin(egui::Margin::symmetric(14, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some((msg, is_err, _)) = &self.banner {
                        ui.label(RichText::new(msg).size(11.5).color(if *is_err {
                            ACCENT_ERR
                        } else {
                            TEXT_SECONDARY
                        }));
                    } else {
                        ui.label(
                            RichText::new(
                                "Safe default: moves deleted items to Windows Recycle Bin.",
                            )
                            .size(11.5)
                            .color(TEXT_MUTED),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let sel_count = self.selected.len();
                        let sel_bytes = self.selected_bytes();

                        let perm_btn =
                            egui::Button::new(RichText::new("PERMANENT DELETE").size(11.0).color(
                                if sel_count > 0 {
                                    ACCENT_ERR
                                } else {
                                    TEXT_MUTED
                                },
                            ));
                        if ui.add_enabled(sel_count > 0, perm_btn).clicked() {
                            self.request_delete(DeleteAction::Permanent);
                        }

                        let bin_btn = egui::Button::new(
                            RichText::new(format!(
                                "MOVE TO RECYCLE BIN ({sel_count} • {})",
                                format_bytes(sel_bytes)
                            ))
                            .size(11.0)
                            .strong()
                            .color(Color32::WHITE),
                        )
                        .fill(if sel_count > 0 {
                            ACCENT_DEL
                        } else {
                            BG_SURFACE
                        });
                        if ui.add_enabled(sel_count > 0, bin_btn).clicked() {
                            self.request_delete(DeleteAction::RecycleBin);
                        }
                    });
                });
            });
    }

    fn draw_confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(modal) = self.pending_modal else {
            return;
        };
        let sel_count = self.selected.len();
        let sel_bytes = self.selected_bytes();
        let mut close = false;

        egui::Window::new("Confirm Deletion")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if modal.all_copies_groups > 0 {
                    ui.label(
                        RichText::new(format!(
                            "WARNING: {} duplicate group(s) have ALL copies selected!",
                            modal.all_copies_groups
                        ))
                        .strong()
                        .color(ACCENT_ERR),
                    );
                    ui.label("Deleting all copies in a group cannot be undone if permanent.");
                    ui.add_space(6.0);
                }

                let action_desc = match modal.action {
                    DeleteAction::RecycleBin => "Move to Windows Recycle Bin",
                    DeleteAction::Permanent => "PERMANENTLY DELETE (bypasses Recycle Bin)",
                };
                ui.label(format!(
                    "{action_desc}: {sel_count} item(s) totaling {}?",
                    format_bytes(sel_bytes)
                ));
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    let confirm_btn =
                        egui::Button::new(RichText::new("Confirm Delete").color(Color32::WHITE))
                            .fill(ACCENT_DEL);
                    if ui.add(confirm_btn).clicked() {
                        self.perform_delete(modal.action);
                        close = true;
                    }
                    if modal.all_copies_groups > 0
                        && ui.button("Auto-Keep Oldest Instead").clicked()
                    {
                        self.apply_keep_rule(KeepRule::Oldest);
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });

        if close {
            self.pending_modal = None;
        }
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

fn stat_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.0).color(TEXT_SECONDARY));
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .monospace()
                    .size(11.0)
                    .color(TEXT_PRIMARY),
            );
        });
    });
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
