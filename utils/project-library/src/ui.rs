use crate::model::{
    AppEntry, LaunchMode, LaunchProfile, LibraryManifest, LibrarySettings, RunStats, now_iso,
};
use crate::runner::{
    LogStream, ProcessManager, ProcessStatus, open_folder, open_terminal, open_url_in_browser,
    profile_summary,
};
use crate::scanner::{SyncOptions, read_git_branch, sync_library};
use crate::theme::{self, *};
use eframe::egui::{self, Align, Color32, CornerRadius, Id, Key, RichText, Stroke, Vec2};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LibraryFilter {
    All,
    Running,
    Pinned,
    Archive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceView {
    Library,
    #[cfg(feature = "bot-panel")]
    BotPanel,
}

struct EditModalState {
    is_new: bool,
    original_id: Option<String>,
    id: String,
    name: String,
    group: String,
    relative_path: String,
    description: String,
    runtime: String,
    tags_csv: String,
    pinned: bool,
    archived: bool,
    default_profile: usize,
    profiles: Vec<ProfileDraft>,
    error: Option<String>,
}

struct ProfileDraft {
    name: String,
    command: String,
    args_line: String,
    cwd_subpath: String,
    url: String,
    mode: LaunchMode,
}

impl From<&LaunchProfile> for ProfileDraft {
    fn from(p: &LaunchProfile) -> Self {
        Self {
            name: p.name.clone(),
            command: p.command.clone(),
            args_line: p.args.join(" "),
            cwd_subpath: p.cwd_subpath.clone().unwrap_or_default(),
            url: p.url.clone().unwrap_or_default(),
            mode: p.mode.clone(),
        }
    }
}

pub struct LibraryApp {
    root_dir: PathBuf,
    manifest_path: PathBuf,
    manifest: LibraryManifest,
    last_manifest_mtime: Option<SystemTime>,
    last_mtime_check: Instant,

    view: WorkspaceView,
    #[cfg(feature = "bot-panel")]
    bot_panel: local_bot_control_panel::BotPanelState,

    procs: ProcessManager,
    selected_id: Option<String>,
    search: String,
    focus_search: bool,
    filter: LibraryFilter,
    collapsed_groups: HashSet<String>,
    branch_cache: HashMap<String, Option<String>>,

    console_errors_only: bool,
    banner_message: Option<(String, bool, Instant)>,

    edit_modal: Option<EditModalState>,
    settings_modal: Option<LibrarySettings>,
    confirm_close_modal: bool,
    allow_close_now: bool,
}

impl LibraryApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        root_dir: PathBuf,
        manifest_path: PathBuf,
    ) -> Self {
        Self::new_with_options(cc, root_dir, manifest_path, false, None)
    }

    pub fn new_with_options(
        cc: &eframe::CreationContext<'_>,
        root_dir: PathBuf,
        manifest_path: PathBuf,
        start_in_bots: bool,
        bot_config_override: Option<PathBuf>,
    ) -> Self {
        theme::apply_theme(&cc.egui_ctx);

        let mut manifest = LibraryManifest::load_or_init(&root_dir).unwrap_or_default();
        manifest.settings.root_dir = root_dir.to_string_lossy().to_string();
        if !manifest_path.is_file() {
            let _ = sync_library(&mut manifest, SyncOptions::default());
            let _ = manifest.save_atomic(&manifest_path);
        }

        let selected_id = manifest
            .entries
            .iter()
            .find(|e| !e.archived && !e.missing)
            .or_else(|| manifest.entries.first())
            .map(|e| e.id.clone());

        let mtime = fs::metadata(&manifest_path).and_then(|m| m.modified()).ok();

        #[cfg(feature = "bot-panel")]
        let (view, bot_panel) = {
            let cfg_path = local_bot_control_panel::resolve_config_path(
                bot_config_override.as_deref(),
                Some(&root_dir),
            );
            let panel =
                local_bot_control_panel::BotPanelState::new(cfg_path, Some(root_dir.clone()));
            let initial_view = if start_in_bots {
                WorkspaceView::BotPanel
            } else {
                WorkspaceView::Library
            };
            (initial_view, panel)
        };
        #[cfg(not(feature = "bot-panel"))]
        let view = {
            let _ = (start_in_bots, bot_config_override);
            WorkspaceView::Library
        };

        let mut app = Self {
            root_dir,
            manifest_path,
            manifest,
            last_manifest_mtime: mtime,
            last_mtime_check: Instant::now(),
            view,
            #[cfg(feature = "bot-panel")]
            bot_panel,
            procs: ProcessManager::new(),
            selected_id,
            search: String::new(),
            focus_search: false,
            filter: LibraryFilter::All,
            collapsed_groups: HashSet::new(),
            branch_cache: HashMap::new(),
            console_errors_only: false,
            banner_message: None,
            edit_modal: None,
            settings_modal: None,
            confirm_close_modal: false,
            allow_close_now: false,
        };
        app.refresh_branch_cache();
        app
    }

    fn total_running_count(&self) -> usize {
        #[cfg(feature = "bot-panel")]
        {
            self.procs.running_count() + self.bot_panel.running_local_count()
        }
        #[cfg(not(feature = "bot-panel"))]
        {
            self.procs.running_count()
        }
    }

    fn stop_everything(&mut self) {
        self.procs.stop_all();
        #[cfg(feature = "bot-panel")]
        self.bot_panel.stop_all_local();
    }

    fn set_banner(&mut self, msg: impl Into<String>, is_error: bool) {
        self.banner_message = Some((msg.into(), is_error, Instant::now()));
    }

    fn save_manifest(&mut self) {
        match self.manifest.save_atomic(&self.manifest_path) {
            Ok(()) => {
                self.last_manifest_mtime = fs::metadata(&self.manifest_path)
                    .and_then(|m| m.modified())
                    .ok();
            }
            Err(e) => self.set_banner(format!("Failed to save library.json: {e}"), true),
        }
    }

    fn run_sync(&mut self, prune: bool) {
        match sync_library(
            &mut self.manifest,
            SyncOptions {
                prune,
                refresh_profiles: false,
                dry_run: false,
            },
        ) {
            Ok(report) => {
                self.save_manifest();
                self.refresh_branch_cache();
                self.set_banner(
                    format!(
                        "Synced: +{} added, {} updated, {} missing",
                        report.added.len(),
                        report.updated.len(),
                        report.marked_missing.len()
                    ),
                    false,
                );
            }
            Err(e) => self.set_banner(format!("Sync failed: {e}"), true),
        }
    }

    fn refresh_branch_cache(&mut self) {
        self.branch_cache.clear();
        for entry in &self.manifest.entries {
            let dir = entry.resolve_dir(&self.root_dir);
            self.branch_cache
                .insert(entry.id.clone(), read_git_branch(&dir));
        }
    }

    fn maybe_hot_reload(&mut self) {
        if !self.manifest.settings.auto_reload_manifest {
            return;
        }
        if self.last_mtime_check.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.last_mtime_check = Instant::now();
        let Ok(meta) = fs::metadata(&self.manifest_path) else {
            return;
        };
        let Ok(mtime) = meta.modified() else {
            return;
        };
        if self.last_manifest_mtime != Some(mtime) {
            match LibraryManifest::load(&self.manifest_path) {
                Ok(mut loaded) => {
                    loaded.settings.root_dir = self.root_dir.to_string_lossy().to_string();
                    self.manifest = loaded;
                    self.last_manifest_mtime = Some(mtime);
                    self.refresh_branch_cache();
                    self.set_banner("Reloaded library.json from disk", false);
                }
                Err(e) => {
                    self.last_manifest_mtime = Some(mtime);
                    self.set_banner(format!("Manifest reload error: {e}"), true);
                }
            }
        }
    }

    fn visible_ids(&self) -> Vec<String> {
        let q = self.search.trim().to_ascii_lowercase();
        self.manifest
            .entries
            .iter()
            .filter(|e| match self.filter {
                LibraryFilter::All => self.manifest.settings.show_archived || !e.archived,
                LibraryFilter::Running => self.procs.is_running(&e.id),
                LibraryFilter::Pinned => e.pinned,
                LibraryFilter::Archive => e.archived,
            })
            .filter(|e| {
                if q.is_empty() {
                    return true;
                }
                e.name.to_ascii_lowercase().contains(&q)
                    || e.id.to_ascii_lowercase().contains(&q)
                    || e.runtime.to_ascii_lowercase().contains(&q)
                    || e.description.to_ascii_lowercase().contains(&q)
                    || e.tags.iter().any(|t| t.to_ascii_lowercase().contains(&q))
            })
            .map(|e| e.id.clone())
            .collect()
    }

    fn launch_selected(&mut self) {
        let Some(id) = self.selected_id.clone() else {
            return;
        };
        let Some(idx) = self.manifest.entries.iter().position(|e| e.id == id) else {
            return;
        };
        let app = self.manifest.entries[idx].clone();
        let prof_idx = app.default_profile;
        match self.procs.launch(&app, prof_idx, &self.root_dir) {
            Ok(()) => {
                self.manifest.entries[idx].stats.run_count += 1;
                self.manifest.entries[idx].stats.last_run_at = Some(now_iso());
                self.save_manifest();
            }
            Err(e) => {
                self.procs
                    .push_system_log(&id, format!("[launcher] ERROR: {e}"));
                self.set_banner(format!("Launch failed: {e}"), true);
            }
        }
    }

    fn stop_selected(&mut self) {
        if let Some(id) = self.selected_id.clone()
            && let Err(e) = self.procs.stop(&id)
        {
            self.set_banner(format!("Stop failed: {e}"), true);
        }
    }

    fn restart_selected(&mut self) {
        self.stop_selected();
        self.launch_selected();
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.view != WorkspaceView::Library
            || self.edit_modal.is_some()
            || self.settings_modal.is_some()
            || self.confirm_close_modal
        {
            return;
        }
        let wants_kb = ctx.egui_wants_keyboard_input();

        if ctx.input(|i| i.key_pressed(Key::F5)) {
            self.run_sync(false);
        }
        if !wants_kb && ctx.input(|i| i.key_pressed(Key::Slash)) {
            self.focus_search = true;
        }
        if !wants_kb && ctx.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp))
        {
            let down = ctx.input(|i| i.key_pressed(Key::ArrowDown));
            let visible = self.visible_ids();
            if !visible.is_empty() {
                let cur = self
                    .selected_id
                    .as_ref()
                    .and_then(|id| visible.iter().position(|x| x == id));
                let next = match (cur, down) {
                    (Some(i), true) => (i + 1) % visible.len(),
                    (Some(i), false) => (i + visible.len() - 1) % visible.len(),
                    (None, _) => 0,
                };
                self.selected_id = Some(visible[next].clone());
            }
        }
        if !wants_kb && ctx.input(|i| i.key_pressed(Key::Enter)) {
            if let Some(id) = &self.selected_id {
                if self.procs.is_running(id) {
                    self.stop_selected();
                } else {
                    self.launch_selected();
                }
            }
        }
    }

    fn handle_close_intercept(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close_now {
            if self.total_running_count() > 0 {
                if self.manifest.settings.stop_on_exit {
                    self.confirm_close_modal = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
        }
    }

    fn draw_top_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("top_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14, 9)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("PROJECT LIBRARY")
                            .strong()
                            .size(14.0)
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(6.0);

                    // Unified Workspace Switcher (Library | Bot Panel)
                    let lib_active = self.view == WorkspaceView::Library;
                    let lib_running = self.procs.running_count();
                    let lib_label = if lib_running > 0 {
                        format!("LIBRARY ({lib_running})")
                    } else {
                        "LIBRARY".to_string()
                    };
                    let lib_btn =
                        egui::Button::new(RichText::new(lib_label).size(11.0).strong().color(
                            if lib_active {
                                TEXT_PRIMARY
                            } else {
                                TEXT_SECONDARY
                            },
                        ))
                        .fill(if lib_active { BG_ACTIVE } else { BG_SURFACE })
                        .stroke(Stroke::new(
                            1.0,
                            if lib_active {
                                TEXT_PRIMARY
                            } else {
                                BORDER_HAIRLINE
                            },
                        ))
                        .corner_radius(CornerRadius::same(2));
                    if ui.add(lib_btn).clicked() {
                        self.view = WorkspaceView::Library;
                    }

                    #[cfg(feature = "bot-panel")]
                    {
                        let bots_active = self.view == WorkspaceView::BotPanel;
                        let bots_running = self.bot_panel.running_local_count();
                        let bots_label = if bots_running > 0 {
                            format!("BOT PANEL ({bots_running})")
                        } else {
                            "BOT PANEL".to_string()
                        };
                        let bots_btn =
                            egui::Button::new(RichText::new(bots_label).size(11.0).strong().color(
                                if bots_active {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_SECONDARY
                                },
                            ))
                            .fill(if bots_active { BG_ACTIVE } else { BG_SURFACE })
                            .stroke(Stroke::new(
                                1.0,
                                if bots_active {
                                    TEXT_PRIMARY
                                } else {
                                    BORDER_HAIRLINE
                                },
                            ))
                            .corner_radius(CornerRadius::same(2));
                        if ui
                            .add(bots_btn)
                            .on_hover_text("Manage local Windows & Oracle VM Discord bots")
                            .clicked()
                        {
                            self.view = WorkspaceView::BotPanel;
                        }
                    }

                    if self.view == WorkspaceView::Library {
                        ui.add_space(10.0);

                        let search_resp = ui.add(
                            egui::TextEdit::singleline(&mut self.search)
                                .id(Id::unique("library_search_input"))
                                .desired_width(210.0)
                                .hint_text("Search apps, tags, runtime  (/)"),
                        );
                        if self.focus_search {
                            search_resp.request_focus();
                            self.focus_search = false;
                        }
                        if !self.search.is_empty() && ui.small_button("×").clicked() {
                            self.search.clear();
                        }

                        ui.add_space(6.0);
                        for (f, label) in [
                            (LibraryFilter::All, "ALL"),
                            (LibraryFilter::Running, "RUNNING"),
                            (LibraryFilter::Pinned, "PINNED"),
                            (LibraryFilter::Archive, "ARCHIVE"),
                        ] {
                            let active = self.filter == f;
                            let btn = egui::Button::new(
                                RichText::new(label).size(11.0).color(if active {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_SECONDARY
                                }),
                            )
                            .fill(if active { BG_ACTIVE } else { BG_SURFACE })
                            .stroke(Stroke::new(
                                1.0,
                                if active {
                                    BORDER_FOCUS
                                } else {
                                    BORDER_HAIRLINE
                                },
                            ))
                            .corner_radius(CornerRadius::same(2));
                            if ui.add(btn).clicked() {
                                self.filter = f;
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("SETTINGS").clicked() {
                                self.settings_modal = Some(self.manifest.settings.clone());
                            }
                            if ui.button("+ ADD").clicked() {
                                self.open_new_modal();
                            }
                            if ui
                                .button("SYNC")
                                .on_hover_text("Scan folders and sync library.json (F5)")
                                .clicked()
                            {
                                self.run_sync(false);
                            }
                        });
                    } else {
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("SETTINGS").clicked() {
                                self.settings_modal = Some(self.manifest.settings.clone());
                            }
                        });
                    }
                });
            });
    }

    fn draw_bottom_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("bottom_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let apps_running = self.procs.running_count();
                    #[cfg(feature = "bot-panel")]
                    let bots_running = self.bot_panel.running_local_count();
                    #[cfg(not(feature = "bot-panel"))]
                    let bots_running = 0usize;

                    let total = self.manifest.entries.iter().filter(|e| !e.archived).count();
                    let status_color = if apps_running + bots_running > 0 {
                        ACCENT_PLAY
                    } else {
                        TEXT_MUTED
                    };
                    let status_text = if cfg!(feature = "bot-panel") {
                        format!("● {apps_running} apps · {bots_running} bots running")
                    } else {
                        format!("● {apps_running} running")
                    };
                    ui.label(RichText::new(status_text).size(11.5).color(status_color));
                    ui.label(RichText::new(" | ").size(11.5).color(BORDER_CONTROL));
                    ui.label(
                        RichText::new(format!("{total} active projects"))
                            .size(11.5)
                            .color(TEXT_SECONDARY),
                    );

                    if let Some((msg, is_err, when)) = &self.banner_message {
                        if when.elapsed() < Duration::from_secs(6) {
                            ui.label(RichText::new(" | ").size(11.5).color(BORDER_CONTROL));
                            ui.label(RichText::new(msg).size(11.5).color(if *is_err {
                                ACCENT_ERR
                            } else {
                                ACCENT_SYS
                            }));
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let hint = if self.view == WorkspaceView::Library {
                            "/ Search  ·  ↑↓ Navigate  ·  Enter Play/Stop  ·  F5 Sync"
                        } else {
                            "Unified Local Windows + Oracle SSH Bot Control Panel"
                        };
                        ui.label(RichText::new(hint).size(11.0).color(TEXT_MUTED));
                    });
                });
            });
    }

    fn draw_sidebar(&mut self, ui: &mut egui::Ui) {
        let visible_set: HashSet<String> = self.visible_ids().into_iter().collect();
        let groups = self.manifest.groups.clone();
        let entries = self.manifest.entries.clone();

        egui::Panel::left("library_sidebar")
            .resizable(true)
            .default_size(275.0)
            .size_range(210.0..=420.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::same(8)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if visible_set.is_empty() {
                            ui.add_space(16.0);
                            ui.label(
                                RichText::new("No matching projects.")
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                            );
                            return;
                        }

                        for g in &groups {
                            let group_items: Vec<&AppEntry> = entries
                                .iter()
                                .filter(|e| e.group == g.id && visible_set.contains(&e.id))
                                .collect();
                            if group_items.is_empty() {
                                continue;
                            }

                            let collapsed = self.collapsed_groups.contains(&g.id);
                            let arrow = if collapsed { "▸" } else { "▾" };
                            let header_text = format!(
                                "{arrow} {} ({})",
                                g.label.to_ascii_uppercase(),
                                group_items.len()
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(header_text)
                                            .size(11.0)
                                            .strong()
                                            .color(TEXT_MUTED),
                                    )
                                    .fill(Color32::TRANSPARENT)
                                    .stroke(Stroke::NONE)
                                    .min_size(Vec2::new(ui.available_width(), 22.0)),
                                )
                                .clicked()
                            {
                                if collapsed {
                                    self.collapsed_groups.remove(&g.id);
                                } else {
                                    self.collapsed_groups.insert(g.id.clone());
                                }
                            }

                            if collapsed {
                                continue;
                            }

                            for item in group_items {
                                let is_selected = self.selected_id.as_deref() == Some(&item.id);
                                let is_running = self.procs.is_running(&item.id);

                                let fill = if is_selected {
                                    BG_ACTIVE
                                } else {
                                    Color32::TRANSPARENT
                                };
                                let stroke = if is_selected {
                                    Stroke::new(1.0, BORDER_FOCUS)
                                } else {
                                    Stroke::NONE
                                };

                                let row = egui::Frame::new()
                                    .fill(fill)
                                    .stroke(stroke)
                                    .corner_radius(CornerRadius::same(2))
                                    .inner_margin(egui::Margin::symmetric(8, 5));

                                let resp = row
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            let dot_color = if is_running {
                                                ACCENT_PLAY
                                            } else if item.missing {
                                                ACCENT_ERR
                                            } else {
                                                TEXT_MUTED
                                            };
                                            let dot = if is_running { "●" } else { "○" };
                                            ui.label(
                                                RichText::new(dot).size(10.0).color(dot_color),
                                            );

                                            let name_color = if item.missing {
                                                TEXT_MUTED
                                            } else if is_selected {
                                                TEXT_PRIMARY
                                            } else {
                                                TEXT_SECONDARY
                                            };
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&item.name)
                                                        .size(12.5)
                                                        .color(name_color),
                                                )
                                                .truncate(),
                                            );

                                            ui.with_layout(
                                                egui::Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if item.pinned {
                                                        ui.label(
                                                            RichText::new("★")
                                                                .size(11.0)
                                                                .color(ACCENT_PIN),
                                                        );
                                                    }
                                                },
                                            );
                                        });
                                    })
                                    .response
                                    .interact(egui::Sense::click());

                                if resp.clicked() {
                                    self.selected_id = Some(item.id.clone());
                                }
                                if resp.double_clicked() {
                                    self.selected_id = Some(item.id.clone());
                                    if is_running {
                                        self.stop_selected();
                                    } else {
                                        self.launch_selected();
                                    }
                                }
                            }
                            ui.add_space(4.0);
                        }
                    });
            });
    }

    fn draw_central_detail(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default()
            .frame(panel_frame(BG_CANVAS))
            .show(ui, |ui| {
                let Some(sel_id) = self.selected_id.clone() else {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("Select an app or project from the library.")
                                .color(TEXT_MUTED),
                        );
                    });
                    return;
                };

                let Some(entry_idx) = self.manifest.entries.iter().position(|e| e.id == sel_id)
                else {
                    ui.label(RichText::new("Selected item no longer exists.").color(TEXT_MUTED));
                    return;
                };

                let entry = self.manifest.entries[entry_idx].clone();
                let is_running = self.procs.is_running(&entry.id);
                let proc_status = self.procs.status(&entry.id);
                let app_dir = entry.resolve_dir(&self.root_dir);
                let group_label = self.manifest.group_label(&entry.group);
                let branch = self.branch_cache.get(&entry.id).cloned().flatten();

                // Header card
                card_frame(12).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&entry.name)
                                        .size(20.0)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                badge(ui, &group_label, TEXT_SECONDARY);
                                if !entry.runtime.is_empty() {
                                    badge(ui, &entry.runtime, ACCENT_SYS);
                                }
                                if let Some(br) = &branch {
                                    badge(ui, &format!("git:{br}"), TEXT_SECONDARY);
                                }
                                if entry.missing {
                                    badge(ui, "MISSING ON DISK", ACCENT_ERR);
                                }
                            });
                            if !entry.description.is_empty() {
                                ui.add_space(3.0);
                                ui.label(
                                    RichText::new(&entry.description)
                                        .size(12.5)
                                        .color(TEXT_SECONDARY),
                                );
                            }
                        });

                        ui.with_layout(egui::Layout::right_to_left(Align::Min), |ui| {
                            if ui.button("EDIT").clicked() {
                                self.open_edit_modal(&entry);
                            }
                            let pin_label = if entry.pinned {
                                "★ PINNED"
                            } else {
                                "☆ PIN"
                            };
                            if ui.button(pin_label).clicked() {
                                self.manifest.entries[entry_idx].pinned = !entry.pinned;
                                self.save_manifest();
                            }
                        });
                    });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);

                    // Steam-style Action Bar
                    ui.horizontal_wrapped(|ui| {
                        let active_profile = entry.active_profile().cloned();
                        let is_folder_only = active_profile
                            .as_ref()
                            .map(|p| p.mode == LaunchMode::OpenFolder)
                            .unwrap_or(true);

                        if is_running {
                            let stop_btn = egui::Button::new(
                                RichText::new("■  STOP")
                                    .strong()
                                    .size(13.0)
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT_STOP)
                            .stroke(Stroke::new(1.0, ACCENT_STOP_HOVER))
                            .corner_radius(CornerRadius::same(2))
                            .min_size(Vec2::new(112.0, 32.0));
                            if ui.add(stop_btn).clicked() {
                                self.stop_selected();
                            }
                            if ui
                                .add_sized([92.0, 32.0], egui::Button::new("↻ RESTART"))
                                .clicked()
                            {
                                self.restart_selected();
                            }
                        } else {
                            let play_label = if is_folder_only {
                                "▸  OPEN"
                            } else {
                                "▶  PLAY"
                            };
                            let play_btn = egui::Button::new(
                                RichText::new(play_label)
                                    .strong()
                                    .size(13.0)
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT_PLAY)
                            .stroke(Stroke::new(1.0, ACCENT_PLAY_HOVER))
                            .corner_radius(CornerRadius::same(2))
                            .min_size(Vec2::new(112.0, 32.0));
                            if ui.add_enabled(!entry.missing, play_btn).clicked() {
                                self.launch_selected();
                            }
                        }

                        // Profile selector
                        if !entry.profiles.is_empty() {
                            let mut sel_prof = entry
                                .default_profile
                                .min(entry.profiles.len().saturating_sub(1));
                            let cur_name = entry.profiles[sel_prof].name.clone();
                            egui::ComboBox::from_id_salt("profile_select")
                                .selected_text(cur_name)
                                .height(200.0)
                                .show_ui(ui, |ui| {
                                    for (i, p) in entry.profiles.iter().enumerate() {
                                        if ui.selectable_value(&mut sel_prof, i, &p.name).changed()
                                        {
                                            self.manifest.entries[entry_idx].default_profile = i;
                                            self.save_manifest();
                                        }
                                    }
                                });
                        }

                        if let Some(prof) = &active_profile
                            && let Some(url) = &prof.url
                            && !url.trim().is_empty()
                        {
                            if ui
                                .add_sized([96.0, 32.0], egui::Button::new("OPEN UI"))
                                .on_hover_text(format!("Open {url} in Firefox"))
                                .clicked()
                            {
                                if let Err(e) =
                                    open_url_in_browser(url, &self.manifest.settings.browser_exe)
                                {
                                    self.set_banner(format!("Browser launch failed: {e}"), true);
                                }
                            }
                        }

                        if ui
                            .add_enabled(
                                app_dir.is_dir(),
                                egui::Button::new("TERMINAL").min_size(Vec2::new(88.0, 32.0)),
                            )
                            .clicked()
                        {
                            if let Err(e) = open_terminal(&app_dir) {
                                self.set_banner(format!("Terminal failed: {e}"), true);
                            }
                        }

                        if ui
                            .add_enabled(
                                app_dir.is_dir(),
                                egui::Button::new("FOLDER").min_size(Vec2::new(80.0, 32.0)),
                            )
                            .clicked()
                        {
                            if let Err(e) = open_folder(&app_dir) {
                                self.set_banner(format!("Explorer failed: {e}"), true);
                            }
                        }

                        #[cfg(feature = "bot-panel")]
                        {
                            let is_bot_entry = (entry.group == "discord"
                                || entry.tags.iter().any(|t| {
                                    t.eq_ignore_ascii_case("discord")
                                        || t.eq_ignore_ascii_case("bot")
                                }))
                                && !entry.runtime.to_ascii_lowercase().contains("extension");
                            if is_bot_entry
                                && ui
                                    .add(
                                        egui::Button::new("OPEN IN BOT PANEL")
                                            .min_size(Vec2::new(136.0, 32.0)),
                                    )
                                    .on_hover_text(
                                        "Manage this Discord bot in the embedded Bot Control Panel",
                                    )
                                    .clicked()
                            {
                                let _ = self.bot_panel.select_or_import_library_bot(&entry.id);
                                self.view = WorkspaceView::BotPanel;
                            }
                        }
                    });

                    ui.add_space(8.0);

                    // Metadata & status row
                    ui.horizontal_wrapped(|ui| {
                        if let Some(prof) = entry.active_profile() {
                            ui.label(
                                RichText::new(format!("CMD: {}", profile_summary(prof)))
                                    .monospace()
                                    .size(11.0)
                                    .color(TEXT_SECONDARY),
                            );
                            ui.label(RichText::new("  |  ").color(BORDER_CONTROL));
                        }
                        ui.label(
                            RichText::new(format!("PATH: {}", app_dir.display()))
                                .monospace()
                                .size(11.0)
                                .color(TEXT_MUTED),
                        );
                        if ui.small_button("COPY PATH").clicked() {
                            ui.ctx().copy_text(app_dir.to_string_lossy().to_string());
                            self.set_banner("Copied project path", false);
                        }
                    });

                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let status_str = match &proc_status {
                            ProcessStatus::Idle => "STATUS: IDLE".to_string(),
                            ProcessStatus::Running {
                                pid,
                                started_at,
                                profile_name,
                            } => format!(
                                "STATUS: RUNNING ({profile_name}) · PID {pid} · since {started_at}"
                            ),
                            ProcessStatus::Exited { code, finished_at } => format!(
                                "STATUS: EXITED (code {}) at {finished_at}",
                                code.map(|c| c.to_string())
                                    .unwrap_or_else(|| "signal".to_string())
                            ),
                            ProcessStatus::Failed(e) => format!("STATUS: ERROR ({e})"),
                        };
                        let st_color = match &proc_status {
                            ProcessStatus::Running { .. } => ACCENT_PLAY,
                            ProcessStatus::Failed(_) => ACCENT_ERR,
                            _ => TEXT_SECONDARY,
                        };
                        ui.label(RichText::new(status_str).size(11.5).color(st_color));
                        ui.label(RichText::new("  |  ").color(BORDER_CONTROL));
                        ui.label(
                            RichText::new(format!("RUNS: {}", entry.stats.run_count))
                                .size(11.5)
                                .color(TEXT_MUTED),
                        );
                        if let Some(last) = &entry.stats.last_run_at {
                            ui.label(
                                RichText::new(format!("  |  LAST: {last}"))
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                            );
                        }
                    });
                });

                ui.add_space(10.0);

                // Embedded Console Output Card
                card_frame(12).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(ui.available_height());

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("CONSOLE OUTPUT")
                                .size(11.5)
                                .strong()
                                .color(TEXT_SECONDARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("CLEAR").clicked() {
                                self.procs.clear_logs(&entry.id);
                            }
                            if ui.small_button("COPY LOGS").clicked() {
                                let lines = self.procs.copy_logs(&entry.id);
                                let text = lines
                                    .iter()
                                    .map(|l| format!("[{}] {}", l.timestamp, l.text))
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                ui.ctx().copy_text(text);
                                self.set_banner("Copied console logs", false);
                            }
                            ui.checkbox(&mut self.console_errors_only, "Errors only");
                        });
                    });

                    ui.add_space(6.0);

                    let logs = self.procs.copy_logs(&entry.id);
                    egui::Frame::new()
                        .fill(BG_CANVAS)
                        .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                        .corner_radius(CornerRadius::same(2))
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .stick_to_bottom(true)
                                .show(ui, |ui| {
                                    let mut any = false;
                                    for line in &logs {
                                        if self.console_errors_only
                                            && line.stream != LogStream::Stderr
                                        {
                                            continue;
                                        }
                                        any = true;
                                        let color = match line.stream {
                                            LogStream::Stdout => TEXT_PRIMARY,
                                            LogStream::Stderr => ACCENT_ERR,
                                            LogStream::System => ACCENT_SYS,
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                "[{}] {}",
                                                line.timestamp, line.text
                                            ))
                                            .monospace()
                                            .size(11.5)
                                            .color(color),
                                        );
                                    }
                                    if !any {
                                        ui.label(
                                            RichText::new(
                                                "No console output yet. Press ▶ PLAY to start.",
                                            )
                                            .monospace()
                                            .size(11.5)
                                            .color(TEXT_MUTED),
                                        );
                                    }
                                });
                        });
                });
            });
    }

    fn open_new_modal(&mut self) {
        self.edit_modal = Some(EditModalState {
            is_new: true,
            original_id: None,
            id: String::new(),
            name: String::new(),
            group: "tools".to_string(),
            relative_path: String::new(),
            description: String::new(),
            runtime: "Custom".to_string(),
            tags_csv: String::new(),
            pinned: false,
            archived: false,
            default_profile: 0,
            profiles: vec![ProfileDraft {
                name: "Run".to_string(),
                command: String::new(),
                args_line: String::new(),
                cwd_subpath: String::new(),
                url: String::new(),
                mode: LaunchMode::Console,
            }],
            error: None,
        });
    }

    fn open_edit_modal(&mut self, entry: &AppEntry) {
        let profiles = if entry.profiles.is_empty() {
            vec![ProfileDraft::from(&LaunchProfile::default())]
        } else {
            entry.profiles.iter().map(ProfileDraft::from).collect()
        };
        self.edit_modal = Some(EditModalState {
            is_new: false,
            original_id: Some(entry.id.clone()),
            id: entry.id.clone(),
            name: entry.name.clone(),
            group: entry.group.clone(),
            relative_path: entry.relative_path.clone(),
            description: entry.description.clone(),
            runtime: entry.runtime.clone(),
            tags_csv: entry.tags.join(", "),
            pinned: entry.pinned,
            archived: entry.archived,
            default_profile: entry.default_profile,
            profiles,
            error: None,
        });
    }

    fn draw_edit_modal(&mut self, ctx: &egui::Context) {
        let Some(mut modal) = self.edit_modal.take() else {
            return;
        };
        let mut keep_open = true;
        let title = if modal.is_new {
            "Add App / Project"
        } else {
            "Edit App / Profiles"
        };

        egui::Window::new(title)
            .collapsible(false)
            .resizable(true)
            .default_width(560.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(520.0)
                    .show(ui, |ui| {
                        egui::Grid::new("edit_app_grid")
                            .num_columns(2)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Name");
                                ui.text_edit_singleline(&mut modal.name);
                                ui.end_row();

                                ui.label("Group");
                                egui::ComboBox::from_id_salt("modal_group")
                                    .selected_text(&modal.group)
                                    .show_ui(ui, |ui| {
                                        for g in &self.manifest.groups {
                                            ui.selectable_value(
                                                &mut modal.group,
                                                g.id.clone(),
                                                format!("{} ({})", g.label, g.id),
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label("Folder (rel)");
                                ui.horizontal(|ui| {
                                    ui.text_edit_singleline(&mut modal.relative_path);
                                    if ui.button("Browse").clicked()
                                        && let Some(picked) = rfd::FileDialog::new()
                                            .set_directory(&self.root_dir)
                                            .pick_folder()
                                    {
                                        if let Ok(rel) = picked.strip_prefix(&self.root_dir) {
                                            modal.relative_path = rel.to_string_lossy().to_string();
                                            if modal.name.trim().is_empty()
                                                && let Some(n) = picked.file_name()
                                            {
                                                modal.name = n.to_string_lossy().to_string();
                                            }
                                        } else {
                                            modal.error = Some(format!(
                                                "Picked folder must reside inside {}",
                                                self.root_dir.display()
                                            ));
                                        }
                                    }
                                });
                                ui.end_row();

                                ui.label("Runtime");
                                ui.text_edit_singleline(&mut modal.runtime);
                                ui.end_row();

                                ui.label("Description");
                                ui.text_edit_singleline(&mut modal.description);
                                ui.end_row();

                                ui.label("Tags (csv)");
                                ui.text_edit_singleline(&mut modal.tags_csv);
                                ui.end_row();
                            });

                        ui.horizontal(|ui| {
                            ui.checkbox(&mut modal.pinned, "Pinned");
                            ui.checkbox(&mut modal.archived, "Archived");
                        });

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Launch Profiles").strong());
                            if ui.small_button("+ Add Profile").clicked() {
                                modal.profiles.push(ProfileDraft {
                                    name: format!("Profile {}", modal.profiles.len() + 1),
                                    command: String::new(),
                                    args_line: String::new(),
                                    cwd_subpath: String::new(),
                                    url: String::new(),
                                    mode: LaunchMode::Console,
                                });
                            }
                        });

                        let mut remove_idx = None;
                        let profile_count = modal.profiles.len();
                        for (i, p) in modal.profiles.iter_mut().enumerate() {
                            card_frame(12).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.radio_value(&mut modal.default_profile, i, "Default");
                                    ui.text_edit_singleline(&mut p.name);
                                    if profile_count > 1 && ui.small_button("Remove").clicked() {
                                        remove_idx = Some(i);
                                    }
                                });
                                egui::Grid::new(format!("prof_grid_{i}"))
                                    .num_columns(2)
                                    .spacing([8.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label("Mode");
                                        egui::ComboBox::from_id_salt(format!("prof_mode_{i}"))
                                            .selected_text(p.mode.label())
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(
                                                    &mut p.mode,
                                                    LaunchMode::Console,
                                                    "Console",
                                                );
                                                ui.selectable_value(
                                                    &mut p.mode,
                                                    LaunchMode::GuiWindow,
                                                    "GUI Window",
                                                );
                                                ui.selectable_value(
                                                    &mut p.mode,
                                                    LaunchMode::OpenFolder,
                                                    "Open Folder",
                                                );
                                            });
                                        ui.end_row();

                                        ui.label("Command");
                                        ui.text_edit_singleline(&mut p.command);
                                        ui.end_row();

                                        ui.label("Args");
                                        ui.text_edit_singleline(&mut p.args_line);
                                        ui.end_row();

                                        ui.label("CWD subpath");
                                        ui.text_edit_singleline(&mut p.cwd_subpath);
                                        ui.end_row();

                                        ui.label("URL (Firefox)");
                                        ui.text_edit_singleline(&mut p.url);
                                        ui.end_row();
                                    });
                            });
                            ui.add_space(4.0);
                        }
                        if let Some(ri) = remove_idx {
                            modal.profiles.remove(ri);
                            if modal.default_profile >= modal.profiles.len() {
                                modal.default_profile = 0;
                            }
                        }

                        if let Some(err) = &modal.error {
                            ui.label(RichText::new(err).color(ACCENT_ERR));
                        }
                    });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        if modal.name.trim().is_empty() || modal.relative_path.trim().is_empty() {
                            modal.error =
                                Some("Name and relative folder path are required.".to_string());
                        } else {
                            let final_id = if modal.is_new {
                                format!(
                                    "{}/{}",
                                    modal.group,
                                    modal
                                        .relative_path
                                        .replace('\\', "/")
                                        .split('/')
                                        .next_back()
                                        .unwrap_or("app")
                                )
                            } else {
                                modal.id.clone()
                            };

                            let profiles: Vec<LaunchProfile> = modal
                                .profiles
                                .iter()
                                .map(|d| LaunchProfile {
                                    name: d.name.trim().to_string(),
                                    command: d.command.trim().to_string(),
                                    args: split_args(&d.args_line),
                                    cwd_subpath: if d.cwd_subpath.trim().is_empty() {
                                        None
                                    } else {
                                        Some(d.cwd_subpath.trim().to_string())
                                    },
                                    url: if d.url.trim().is_empty() {
                                        None
                                    } else {
                                        Some(d.url.trim().to_string())
                                    },
                                    mode: d.mode.clone(),
                                    env: BTreeMap::new(),
                                })
                                .collect();

                            let tags: Vec<String> = modal
                                .tags_csv
                                .split(',')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect();

                            self.manifest.ensure_group(&modal.group);
                            if let Some(orig) = &modal.original_id
                                && let Some(e) =
                                    self.manifest.entries.iter_mut().find(|x| &x.id == orig)
                            {
                                e.name = modal.name.trim().to_string();
                                e.group = modal.group.clone();
                                e.relative_path = modal.relative_path.trim().to_string();
                                e.description = modal.description.trim().to_string();
                                e.runtime = modal.runtime.trim().to_string();
                                e.tags = tags;
                                e.pinned = modal.pinned;
                                e.archived = modal.archived;
                                e.default_profile = modal.default_profile.min(profiles.len() - 1);
                                e.profiles = profiles;
                            } else {
                                self.manifest.entries.push(AppEntry {
                                    id: final_id.clone(),
                                    name: modal.name.trim().to_string(),
                                    group: modal.group.clone(),
                                    relative_path: modal.relative_path.trim().to_string(),
                                    description: modal.description.trim().to_string(),
                                    runtime: modal.runtime.trim().to_string(),
                                    tags,
                                    pinned: modal.pinned,
                                    archived: modal.archived,
                                    missing: false,
                                    managed_by_sync: true,
                                    default_profile: modal.default_profile.min(profiles.len() - 1),
                                    profiles,
                                    stats: RunStats::default(),
                                });
                                self.selected_id = Some(final_id);
                            }

                            self.save_manifest();
                            self.refresh_branch_cache();
                            keep_open = false;
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        keep_open = false;
                    }
                });
            });

        if keep_open {
            self.edit_modal = Some(modal);
        }
    }

    fn draw_settings_modal(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.settings_modal.take() else {
            return;
        };
        let mut keep_open = true;

        egui::Window::new("Library Settings")
            .collapsible(false)
            .resizable(false)
            .default_width(480.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Grid::new("settings_grid")
                    .num_columns(2)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Root Folder");
                        ui.text_edit_singleline(&mut draft.root_dir);
                        ui.end_row();

                        ui.label("Firefox Exe");
                        ui.horizontal(|ui| {
                            ui.text_edit_singleline(&mut draft.browser_exe);
                            if ui.button("Pick").clicked()
                                && let Some(p) = rfd::FileDialog::new().pick_file()
                            {
                                draft.browser_exe = p.to_string_lossy().to_string();
                            }
                        });
                        ui.end_row();
                    });

                ui.add_space(6.0);
                ui.checkbox(
                    &mut draft.stop_on_exit,
                    "Confirm / stop running apps on close",
                );
                ui.checkbox(
                    &mut draft.show_archived,
                    "Include archived projects in ALL view",
                );
                ui.checkbox(
                    &mut draft.auto_reload_manifest,
                    "Auto-reload library.json changes from disk",
                );

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("Save Settings").clicked() {
                        self.root_dir = PathBuf::from(&draft.root_dir);
                        self.manifest_path = self.root_dir.join(crate::model::MANIFEST_FILE_NAME);
                        self.manifest.settings = draft.clone();
                        self.save_manifest();
                        keep_open = false;
                    }
                    if ui.button("Sync & Prune Missing").clicked() {
                        self.manifest.settings = draft.clone();
                        self.run_sync(true);
                        keep_open = false;
                    }
                    if ui.button("Cancel").clicked() {
                        keep_open = false;
                    }
                });
            });

        if keep_open {
            self.settings_modal = Some(draft);
        }
    }

    fn draw_close_confirm_modal(&mut self, ctx: &egui::Context) {
        if !self.confirm_close_modal {
            return;
        }
        egui::Window::new("Running Processes Active")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(format!(
                    "{} process(es) are still running across Library / Bot Panel.",
                    self.total_running_count()
                ));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let stop_btn =
                        egui::Button::new(RichText::new("Stop All & Quit").color(Color32::WHITE))
                            .fill(ACCENT_STOP);
                    if ui.add(stop_btn).clicked() {
                        self.stop_everything();
                        self.confirm_close_modal = false;
                        self.allow_close_now = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui.button("Cancel").clicked() {
                        self.confirm_close_modal = false;
                    }
                });
            });
    }
}

impl eframe::App for LibraryApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.procs.poll_all();
        #[cfg(feature = "bot-panel")]
        self.bot_panel.poll(ctx);
        self.maybe_hot_reload();
        self.handle_shortcuts(ctx);
        self.handle_close_intercept(ctx);

        if self.total_running_count() > 0 {
            ctx.request_repaint_after(Duration::from_millis(120));
        } else {
            ctx.request_repaint_after(Duration::from_millis(900));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw_top_bar(ui);
        self.draw_bottom_bar(ui);
        match self.view {
            WorkspaceView::Library => {
                self.draw_sidebar(ui);
                self.draw_central_detail(ui);
            }
            #[cfg(feature = "bot-panel")]
            WorkspaceView::BotPanel => {
                let ctx = ui.ctx().clone();
                self.bot_panel.show_embedded(ui, &ctx);
            }
        }

        let ctx = ui.ctx().clone();
        self.draw_edit_modal(&ctx);
        self.draw_settings_modal(&ctx);
        self.draw_close_confirm_modal(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.manifest.settings.stop_on_exit {
            self.stop_everything();
        }
    }
}

fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0, BORDER_CONTROL))
        .corner_radius(CornerRadius::same(2))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).color(color));
        });
}

fn split_args(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in line.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::split_args;

    #[test]
    fn split_args_handles_quotes_and_spacing() {
        assert_eq!(
            split_args(r#"--dir "C:\My Projects\App" --port 3000   --watch"#),
            vec!["--dir", r"C:\My Projects\App", "--port", "3000", "--watch"]
        );
        assert!(split_args("   ").is_empty());
    }
}
