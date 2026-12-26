use crate::config::{
    BotProfile, BotStore, BotTarget, LIBRARY_MANIFEST_FILE, LocalRuntime, default_projects_root,
};
use crate::explorer::{self, EntryKind, FileContent, FileEntry, FileListing};
use crate::local_ops::{
    LocalBotManager, LocalBotStatus, LogLevel, MAX_LOG_LINES, OutputLine, format_duration_secs,
    now_hms, open_folder, open_terminal, run_local_action,
};
use crate::remote_ops::{
    RemoteActionParams, RemoteStatusSnapshot, build_removal_script, fetch_remote_status,
    run_remote_action, run_ssh_capture,
};
use crate::theme::{self, *};
use crate::win_job::host_memory_mb;
use eframe::egui::{self, Align, Color32, CornerRadius, Id, RichText, Stroke, Vec2};
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver},
};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

mod actions;
mod console;
mod explorer_tab;
mod modals;
mod sidebar;
mod standalone;
mod workspace;

pub use standalone::{StandaloneBotPanelApp, make_search_id};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkspaceTab {
    Control,
    FileExplorer,
    RepoServer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetFilter {
    All,
    Local,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConsoleMode {
    ActionOutput,
    BotLiveLogs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActivityState {
    Idle,
    Running,
    Success,
    Failed,
    Cancelled,
}

enum BgEvent {
    ActionLine(String, LogLevel),
    ActionDone {
        code: i32,
        cancelled: bool,
        action: String,
        bot_id: String,
        restart_local_after: bool,
    },
    RemoteStatus(RemoteStatusSnapshot),
    ExplorerListed(Result<FileListing, String>),
    ExplorerRead(Result<FileContent, String>),
    ExplorerSaved(Result<(String, usize), String>),
    ExplorerMutated(Result<String, String>),
    RemoveCompleted {
        bot_id: String,
        res: Result<String, String>,
    },
}

struct AddBotModal {
    target: BotTarget,
    name: String,
    local_dir: String,
    repo: String,
    entry_file: String,
    runtime: LocalRuntime,
    duplicate_source_id: Option<String>,
    error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RemoveMode {
    ListOnly,
    StopProcess,
    DeleteFiles,
}

struct RemoveBotModal {
    bot_id: String,
    bot_name: String,
    target: BotTarget,
    confirm_expected: String,
    folder_display: String,
    revision: String,
    mode: RemoveMode,
    typed_confirm: String,
    confirm_delete_files: bool,
    error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExplorerDialogKind {
    Mkdir,
    NewFile,
    Rename,
    Delete,
}

struct ExplorerModal {
    kind: ExplorerDialogKind,
    target_path: String,
    input: String,
    error: Option<String>,
}

struct ConfirmActionModal {
    title: String,
    description: String,
    action: String,
}

pub struct BotPanelState {
    config_path: PathBuf,
    library_root: Option<PathBuf>,
    last_config_mtime: Option<SystemTime>,
    last_mtime_check: Instant,
    pub store: BotStore,
    local_mgr: LocalBotManager,

    bot_search: String,
    target_filter: TargetFilter,
    tab: WorkspaceTab,
    console_mode: ConsoleMode,

    // Activity & action output
    activity_state: ActivityState,
    activity_label: String,
    activity_started: Option<Instant>,
    activity_elapsed_final: Option<u64>,
    action_cancel: Option<Arc<AtomicBool>>,
    action_busy: bool,
    action_output: VecDeque<OutputLine>,
    output_search: String,
    output_errors_only: bool,
    output_follow: bool,
    custom_cmd: String,

    // Remote status & logs controls
    remote_status: Option<RemoteStatusSnapshot>,
    remote_status_checked_at: Option<String>,
    remote_status_busy: bool,
    auto_refresh_remote: bool,
    last_remote_poll: Instant,
    remote_log_lines: u32,
    remote_log_filter: String,
    remote_log_err_only: bool,

    // File Explorer state
    exp_path: String,
    exp_home: String,
    exp_entries: Vec<FileEntry>,
    exp_filter: String,
    exp_show_hidden: bool,
    exp_sort_by: &'static str,
    exp_sort_asc: bool,
    exp_busy: bool,
    exp_status: String,
    exp_status_err: bool,
    exp_loaded_for: String,
    exp_open_file: Option<FileContent>,
    exp_editor_buf: String,

    // Background channel
    bg_tx: mpsc::Sender<BgEvent>,
    bg_rx: Receiver<BgEvent>,

    // Save feedback & banners
    save_status: String,
    save_error: bool,
    config_dirty: bool,
    show_ssh_server_section: bool,
    show_advanced_section: bool,

    // Modals
    add_modal: Option<AddBotModal>,
    remove_modal: Option<RemoveBotModal>,
    import_modal: bool,
    explorer_modal: Option<ExplorerModal>,
    confirm_modal: Option<ConfirmActionModal>,
}

impl BotPanelState {
    pub fn new(config_path: PathBuf, library_root: Option<PathBuf>) -> Self {
        let mut store = BotStore::load_or_init(&config_path).unwrap_or_default();
        let mut save_status = "Loaded configuration".to_string();

        // First-run convenience: if config has no bots yet, register Discord-Antigravity-MCP and library.json bots.
        if store.bots.is_empty() {
            let root = library_root.clone().unwrap_or_else(default_projects_root);
            let mut imported = 0usize;
            if store
                .ensure_discord_antigravity_mcp(Some(&root))
                .unwrap_or(false)
            {
                imported += 1;
            }
            let manifest = root.join(LIBRARY_MANIFEST_FILE);
            if manifest.is_file()
                && let Ok(n) = store.import_from_library_manifest(&manifest, &root)
            {
                imported += n;
            }
            if imported > 0 {
                let _ = store.save_atomic(&config_path);
                save_status = format!("Auto-imported {imported} Discord bot(s)");
            }
        }

        let last_config_mtime = fs::metadata(&config_path).and_then(|m| m.modified()).ok();

        let (bg_tx, bg_rx) = mpsc::channel();
        let initial_path = store
            .active_bot()
            .map(|b| match b.target {
                BotTarget::LocalWindows => b.local_dir.clone(),
                BotTarget::RemoteOracle => b.dir.clone(),
            })
            .unwrap_or_default();

        Self {
            config_path,
            library_root,
            last_config_mtime,
            last_mtime_check: Instant::now(),
            store,
            local_mgr: LocalBotManager::new(),
            bot_search: String::new(),
            target_filter: TargetFilter::All,
            tab: WorkspaceTab::Control,
            console_mode: ConsoleMode::ActionOutput,
            activity_state: ActivityState::Idle,
            activity_label: "Ready".to_string(),
            activity_started: None,
            activity_elapsed_final: None,
            action_cancel: None,
            action_busy: false,
            action_output: VecDeque::with_capacity(512),
            output_search: String::new(),
            output_errors_only: false,
            output_follow: true,
            custom_cmd: String::new(),
            remote_status: None,
            remote_status_checked_at: None,
            remote_status_busy: false,
            auto_refresh_remote: true,
            last_remote_poll: Instant::now(),
            remote_log_lines: 200,
            remote_log_filter: String::new(),
            remote_log_err_only: false,
            exp_path: initial_path,
            exp_home: String::new(),
            exp_entries: Vec::new(),
            exp_filter: String::new(),
            exp_show_hidden: true,
            exp_sort_by: "name",
            exp_sort_asc: true,
            exp_busy: false,
            exp_status: "Click Refresh or Bot Folder to browse files.".to_string(),
            exp_status_err: false,
            exp_loaded_for: String::new(),
            exp_open_file: None,
            exp_editor_buf: String::new(),
            bg_tx,
            bg_rx,
            save_status,
            save_error: false,
            config_dirty: false,
            show_ssh_server_section: false,
            show_advanced_section: false,
            add_modal: None,
            remove_modal: None,
            import_modal: false,
            explorer_modal: None,
            confirm_modal: None,
        }
    }

    pub fn running_local_count(&self) -> usize {
        self.local_mgr.running_count()
    }

    pub fn is_busy(&self) -> bool {
        self.action_busy || self.exp_busy || self.remote_status_busy
    }

    pub fn stop_all_local(&mut self) {
        if let Some(cancel) = &self.action_cancel {
            cancel.store(true, Ordering::Relaxed);
        }
        self.local_mgr.stop_all();
    }

    /// Selects an existing bot linked to `library_id` or imports it from `library.json` on demand.
    pub fn select_or_import_library_bot(&mut self, library_id: &str) -> bool {
        if let Some(bot) = self
            .store
            .bots
            .iter()
            .find(|b| b.library_entry_id == library_id)
        {
            let id = bot.id.clone();
            self.select_bot(&id);
            return true;
        }
        if let Some(root) = self.library_root.clone() {
            let manifest = root.join(LIBRARY_MANIFEST_FILE);
            if manifest.is_file()
                && let Ok(n) = self.store.import_from_library_manifest(&manifest, &root)
                && n > 0
            {
                self.save_store();
            }
            if let Some(bot) = self
                .store
                .bots
                .iter()
                .find(|b| b.library_entry_id == library_id)
            {
                let id = bot.id.clone();
                self.select_bot(&id);
                return true;
            }
        }
        false
    }

    fn maybe_hot_reload_config(&mut self) {
        if self.config_dirty || self.action_busy {
            return;
        }
        if self.last_mtime_check.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.last_mtime_check = Instant::now();
        let Ok(meta) = fs::metadata(&self.config_path) else {
            return;
        };
        let Ok(mtime) = meta.modified() else {
            return;
        };
        if self.last_config_mtime != Some(mtime) {
            self.last_config_mtime = Some(mtime);
            if let Ok(loaded) = BotStore::load_or_init(&self.config_path) {
                self.store = loaded;
                self.sync_view_to_selected();
                self.save_status = format!("Reloaded {}", now_hms());
            }
        }
    }

    fn save_store(&mut self) {
        match self.store.save_atomic(&self.config_path) {
            Ok(()) => {
                self.last_config_mtime = fs::metadata(&self.config_path)
                    .and_then(|m| m.modified())
                    .ok();
                self.config_dirty = false;
                self.save_error = false;
                self.save_status = format!("Saved {}", now_hms());
            }
            Err(e) => {
                self.save_error = true;
                self.save_status = format!("Save error: {e}");
            }
        }
    }

    fn push_action_line(&mut self, text: String, level: LogLevel) {
        if self.action_output.len() >= MAX_LOG_LINES {
            self.action_output.pop_front();
        }
        self.action_output.push_back(OutputLine {
            timestamp: now_hms(),
            text,
            level,
        });
    }

    fn select_bot(&mut self, id: &str) {
        if self.action_busy || self.store.active_bot_id == id {
            return;
        }
        if self.config_dirty {
            self.save_store();
        }
        if self.store.select(id).is_ok() {
            self.save_store();
            self.sync_view_to_selected();
        }
    }

    fn sync_view_to_selected(&mut self) {
        self.exp_entries.clear();
        self.exp_open_file = None;
        self.exp_editor_buf.clear();
        self.exp_loaded_for.clear();
        if let Some(bot) = self.store.active_bot() {
            self.exp_path = match bot.target {
                BotTarget::LocalWindows => bot.local_dir.clone(),
                BotTarget::RemoteOracle => bot.dir.clone(),
            };
            if bot.target == BotTarget::RemoteOracle && !self.store.server.host.is_empty() {
                self.trigger_remote_status();
            }
            if self.tab == WorkspaceTab::FileExplorer {
                self.trigger_explorer_list(self.exp_path.clone());
            }
        }
    }

    fn switch_active_bot_target(&mut self, new_target: BotTarget) {
        if self.action_busy {
            return;
        }
        let Some(bot) = self.store.active_bot().cloned() else {
            return;
        };
        if bot.target == new_target {
            return;
        }
        if self.config_dirty {
            self.save_store();
        }
        match self.store.switch_bot_target(&bot.id, new_target) {
            Ok(()) => {
                self.save_store();
                self.sync_view_to_selected();
                if self.target_filter == TargetFilter::Local
                    && new_target == BotTarget::RemoteOracle
                {
                    self.target_filter = TargetFilter::Remote;
                } else if self.target_filter == TargetFilter::Remote
                    && new_target == BotTarget::LocalWindows
                {
                    self.target_filter = TargetFilter::Local;
                }
                self.push_action_line(
                    format!(
                        "• Switched '{}' target mode to {}",
                        bot.name,
                        new_target.label()
                    ),
                    LogLevel::Header,
                );
            }
            Err(e) => {
                self.save_error = true;
                self.save_status = format!("Switch error: {e}");
            }
        }
    }

    /// Renders the complete Bot Control Panel inside the current egui frame (used by both standalone and unified apps).
    pub fn show_embedded(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.draw_sidebar(ui);
        self.draw_workspace(ui);

        self.draw_add_modal(ctx);
        self.draw_remove_modal(ctx);
        self.draw_import_modal(ctx);
        self.draw_explorer_modal(ctx);
        self.draw_confirm_modal(ctx);
    }

    // ---- Modals ----
}
