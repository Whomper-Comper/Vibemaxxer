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

mod bars;
mod detail;
mod modals;
mod sidebar;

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
        if !wants_kb
            && ctx.input(|i| i.key_pressed(Key::Enter))
            && let Some(id) = &self.selected_id
        {
            if self.procs.is_running(id) {
                self.stop_selected();
            } else {
                self.launch_selected();
            }
        }
    }

    fn handle_close_intercept(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_close_now
            && self.total_running_count() > 0
            && self.manifest.settings.stop_on_exit
        {
            self.confirm_close_modal = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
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
