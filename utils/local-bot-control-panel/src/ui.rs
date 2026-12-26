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
    ProfileOnly,
    ProfileAndProcess,
    ProfileProcessAndFiles,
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

    pub fn poll(&mut self, ctx: &egui::Context) {
        self.local_mgr.poll_all();

        let mut received_any = false;
        while let Ok(ev) = self.bg_rx.try_recv() {
            received_any = true;
            match ev {
                BgEvent::ActionLine(text, level) => self.push_action_line(text, level),
                BgEvent::ActionDone {
                    code,
                    cancelled,
                    action,
                    bot_id,
                    restart_local_after,
                } => {
                    self.action_busy = false;
                    self.action_cancel = None;
                    if let Some(started) = self.activity_started.take() {
                        self.activity_elapsed_final = Some(started.elapsed().as_secs());
                    }
                    self.activity_state = if cancelled {
                        ActivityState::Cancelled
                    } else if code == 0 {
                        ActivityState::Success
                    } else {
                        ActivityState::Failed
                    };

                    if code == 0
                        && restart_local_after
                        && let Some(bot) = self.store.bots.iter().find(|b| b.id == bot_id).cloned()
                    {
                        let masks = self.store.server.mask_values();
                        if let Err(e) = self.local_mgr.restart(&bot, &masks) {
                            self.push_action_line(
                                format!("✖ Restart after deploy failed: {e}"),
                                LogLevel::Error,
                            );
                        } else {
                            self.push_action_line(
                                format!("✔ Restarted local bot '{}'", bot.name),
                                LogLevel::Success,
                            );
                        }
                    }

                    if matches!(
                        action.as_str(),
                        "start"
                            | "stop"
                            | "restart"
                            | "deploy"
                            | "redeploy"
                            | "solo"
                            | "code"
                            | "setup"
                    ) && self
                        .store
                        .active_bot()
                        .map(|b| b.target == BotTarget::RemoteOracle)
                        .unwrap_or(false)
                    {
                        self.trigger_remote_status();
                    }
                }
                BgEvent::RemoteStatus(snap) => {
                    self.remote_status_busy = false;
                    self.remote_status_checked_at = Some(now_hms());
                    self.remote_status = Some(snap);
                }
                BgEvent::ExplorerListed(res) => {
                    self.exp_busy = false;
                    match res {
                        Ok(listing) => {
                            let count = listing.entries.len();
                            self.exp_path = listing.path.clone();
                            self.exp_home = listing.home;
                            self.exp_entries = listing.entries;
                            self.exp_loaded_for = self.store.active_bot_id.clone();
                            self.exp_status = format!("Loaded {} ({count} items)", self.exp_path);
                            self.exp_status_err = false;
                        }
                        Err(e) => {
                            self.exp_status = e.clone();
                            self.exp_status_err = true;
                            self.push_action_line(format!("✖ Explorer: {e}"), LogLevel::Error);
                        }
                    }
                }
                BgEvent::ExplorerRead(res) => {
                    self.exp_busy = false;
                    match res {
                        Ok(file) => {
                            self.exp_status = format!(
                                "Opened {} ({})",
                                file.path,
                                explorer::format_bytes(file.size as u64)
                            );
                            self.exp_status_err = false;
                            self.exp_editor_buf = file.content.clone();
                            self.exp_open_file = Some(file);
                        }
                        Err(e) => {
                            self.exp_status = e.clone();
                            self.exp_status_err = true;
                        }
                    }
                }
                BgEvent::ExplorerSaved(res) => {
                    self.exp_busy = false;
                    match res {
                        Ok((saved_path, size)) => {
                            if let Some(open) = &mut self.exp_open_file {
                                open.content = self.exp_editor_buf.clone();
                                open.size = size;
                            }
                            self.exp_status = format!(
                                "Saved {} ({})",
                                saved_path,
                                explorer::format_bytes(size as u64)
                            );
                            self.exp_status_err = false;
                            self.push_action_line(
                                format!("✔ Saved {saved_path}"),
                                LogLevel::Success,
                            );
                            self.trigger_explorer_list(self.exp_path.clone());
                        }
                        Err(e) => {
                            self.exp_status = e;
                            self.exp_status_err = true;
                        }
                    }
                }
                BgEvent::ExplorerMutated(res) => {
                    self.exp_busy = false;
                    match res {
                        Ok(msg) => {
                            self.exp_status = msg.clone();
                            self.exp_status_err = false;
                            self.push_action_line(format!("✔ {msg}"), LogLevel::Success);
                            self.trigger_explorer_list(self.exp_path.clone());
                        }
                        Err(e) => {
                            self.exp_status = e.clone();
                            self.exp_status_err = true;
                            self.push_action_line(format!("✖ Explorer: {e}"), LogLevel::Error);
                        }
                    }
                }
                BgEvent::RemoveCompleted { bot_id, res } => {
                    self.action_busy = false;
                    if let Some(started) = self.activity_started.take() {
                        self.activity_elapsed_final = Some(started.elapsed().as_secs());
                    }
                    match res {
                        Ok(out) => {
                            for l in out.lines() {
                                self.push_action_line(l.to_string(), LogLevel::Normal);
                            }
                            if let Err(e) = self.store.remove_profile(&bot_id) {
                                self.push_action_line(format!("✖ {e}"), LogLevel::Error);
                                self.activity_state = ActivityState::Failed;
                            } else {
                                self.save_store();
                                self.remove_modal = None;
                                self.activity_state = ActivityState::Success;
                                self.push_action_line(
                                    "✔ Removed bot profile.".to_string(),
                                    LogLevel::Success,
                                );
                            }
                        }
                        Err(e) => {
                            self.activity_state = ActivityState::Failed;
                            if let Some(m) = &mut self.remove_modal {
                                m.error = Some(e.clone());
                            }
                            self.push_action_line(format!("✖ Remove failed: {e}"), LogLevel::Error);
                        }
                    }
                }
            }
        }

        // Auto-refresh remote Oracle status every 30s when a remote bot is selected and idle
        if self.auto_refresh_remote
            && !self.action_busy
            && !self.remote_status_busy
            && self.last_remote_poll.elapsed() >= Duration::from_secs(30)
            && !self.store.server.host.trim().is_empty()
            && self
                .store
                .active_bot()
                .map(|b| b.target == BotTarget::RemoteOracle)
                .unwrap_or(false)
        {
            self.trigger_remote_status();
        }

        if received_any || self.action_busy || self.local_mgr.running_count() > 0 {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        self.maybe_hot_reload_config();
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

    fn trigger_remote_status(&mut self) {
        if self.remote_status_busy || self.store.server.host.trim().is_empty() {
            return;
        }
        self.remote_status_busy = true;
        self.last_remote_poll = Instant::now();
        let server = self.store.server.clone();
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let snap = fetch_remote_status(&server);
            let _ = tx.send(BgEvent::RemoteStatus(snap));
        });
    }

    fn trigger_action(&mut self, action: &str, label: &str) {
        if self.action_busy {
            return;
        }
        if self.config_dirty {
            self.save_store();
        }
        let Some(bot) = self.store.active_bot().cloned() else {
            self.push_action_line("✖ Select or add a bot first.".to_string(), LogLevel::Error);
            return;
        };

        // Fast-path local lifecycle actions handled directly by LocalBotManager
        if bot.target == BotTarget::LocalWindows {
            let masks = self.store.server.mask_values();
            match action {
                "start" => {
                    self.console_mode = ConsoleMode::BotLiveLogs;
                    match self.local_mgr.start(&bot, &masks) {
                        Ok(()) => {
                            self.activity_label = format!("Start · {}", bot.name);
                            self.activity_state = ActivityState::Success;
                            self.push_action_line(
                                format!("✔ Started local bot '{}'", bot.name),
                                LogLevel::Success,
                            );
                        }
                        Err(e) => {
                            self.activity_label = format!("Start · {}", bot.name);
                            self.activity_state = ActivityState::Failed;
                            self.push_action_line(format!("✖ {e}"), LogLevel::Error);
                        }
                    }
                    return;
                }
                "stop" => {
                    let _ = self.local_mgr.stop(&bot.id);
                    self.activity_label = format!("Stop · {}", bot.name);
                    self.activity_state = ActivityState::Success;
                    self.push_action_line(
                        format!("✔ Stopped local bot '{}'", bot.name),
                        LogLevel::Success,
                    );
                    return;
                }
                "restart" => {
                    self.console_mode = ConsoleMode::BotLiveLogs;
                    match self.local_mgr.restart(&bot, &masks) {
                        Ok(()) => {
                            self.activity_label = format!("Restart · {}", bot.name);
                            self.activity_state = ActivityState::Success;
                            self.push_action_line(
                                format!("✔ Restarted local bot '{}'", bot.name),
                                LogLevel::Success,
                            );
                        }
                        Err(e) => {
                            self.activity_state = ActivityState::Failed;
                            self.push_action_line(format!("✖ {e}"), LogLevel::Error);
                        }
                    }
                    return;
                }
                "solo" => {
                    self.local_mgr.stop_others(&bot.id);
                    self.console_mode = ConsoleMode::BotLiveLogs;
                    match self.local_mgr.restart(&bot, &masks) {
                        Ok(()) => {
                            self.activity_label = format!("Solo Start · {}", bot.name);
                            self.activity_state = ActivityState::Success;
                            self.push_action_line(
                                format!("✔ Stopped other local bots and started '{}'", bot.name),
                                LogLevel::Success,
                            );
                        }
                        Err(e) => {
                            self.activity_state = ActivityState::Failed;
                            self.push_action_line(format!("✖ {e}"), LogLevel::Error);
                        }
                    }
                    return;
                }
                _ => {}
            }
        }

        // Background streamed action (local deploy/git/custom OR any remote Oracle SSH action)
        let cancel = Arc::new(AtomicBool::new(false));
        self.action_cancel = Some(cancel.clone());
        self.action_busy = true;
        self.console_mode = ConsoleMode::ActionOutput;
        self.activity_state = ActivityState::Running;
        self.activity_label = format!("{label} · {}", bot.name);
        self.activity_started = Some(Instant::now());
        self.activity_elapsed_final = None;
        self.push_action_line(
            format!("▶ [{}] {label}   {}", bot.name, now_hms()),
            LogLevel::Header,
        );

        let server = self.store.server.clone();
        let tx = self.bg_tx.clone();
        let action_owned = action.to_string();
        let custom_cmd = self.custom_cmd.clone();
        let params = RemoteActionParams {
            log_lines: self.remote_log_lines,
            log_filter: self.remote_log_filter.clone(),
            log_errors_only: self.remote_log_err_only,
            custom_cmd: custom_cmd.clone(),
            other_apps: self
                .store
                .bots
                .iter()
                .filter(|b| b.target == BotTarget::RemoteOracle && b.id != bot.id)
                .map(|b| b.app.clone())
                .collect(),
        };
        let restart_local_after =
            bot.target == BotTarget::LocalWindows && matches!(action, "deploy" | "redeploy");

        // Stop local bot before deploy/redeploy so build files aren't locked on Windows
        if restart_local_after && self.local_mgr.is_running(&bot.id) {
            let _ = self.local_mgr.stop(&bot.id);
        }

        thread::spawn(move || {
            let masks = server.mask_values();
            let code = match bot.target {
                BotTarget::LocalWindows => run_local_action(
                    &bot,
                    &action_owned,
                    &custom_cmd,
                    &masks,
                    cancel.clone(),
                    |line, lvl| {
                        let _ = tx.send(BgEvent::ActionLine(line, lvl));
                    },
                ),
                BotTarget::RemoteOracle => run_remote_action(
                    &server,
                    &bot,
                    &action_owned,
                    &params,
                    cancel.clone(),
                    |line, lvl| {
                        let _ = tx.send(BgEvent::ActionLine(line, lvl));
                    },
                ),
            };
            let cancelled = cancel.load(Ordering::Relaxed);
            let _ = tx.send(BgEvent::ActionDone {
                code,
                cancelled,
                action: action_owned,
                bot_id: bot.id,
                restart_local_after,
            });
        });
    }

    fn trigger_explorer_list(&mut self, path: String) {
        if self.exp_busy {
            return;
        }
        let Some(bot) = self.store.active_bot().cloned() else {
            return;
        };
        if bot.target == BotTarget::RemoteOracle && self.store.server.host.trim().is_empty() {
            self.exp_status = "Set the Oracle VM host / IP in the sidebar first.".to_string();
            self.exp_status_err = true;
            return;
        }
        self.exp_busy = true;
        self.exp_status = format!(
            "Loading {}...",
            if path.is_empty() { "bot folder" } else { &path }
        );
        self.exp_status_err = false;
        let server = self.store.server.clone();
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let res = explorer::list_dir(&server, &bot, &path).map_err(|e| e.to_string());
            let _ = tx.send(BgEvent::ExplorerListed(res));
        });
    }

    fn trigger_explorer_open(&mut self, full_path: String) {
        if self.exp_busy {
            return;
        }
        let Some(bot) = self.store.active_bot().cloned() else {
            return;
        };
        self.exp_busy = true;
        self.exp_status = format!("Opening {full_path}...");
        self.exp_status_err = false;
        let server = self.store.server.clone();
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let res = explorer::read_file(&server, &bot, &full_path).map_err(|e| e.to_string());
            let _ = tx.send(BgEvent::ExplorerRead(res));
        });
    }

    fn trigger_explorer_save(&mut self) {
        let Some(open) = &self.exp_open_file else {
            return;
        };
        if open.binary || self.exp_busy {
            return;
        }
        let Some(bot) = self.store.active_bot().cloned() else {
            return;
        };
        self.exp_busy = true;
        let path = open.path.clone();
        let content = self.exp_editor_buf.clone();
        self.exp_status = format!("Saving {path}...");
        let server = self.store.server.clone();
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let res =
                explorer::write_file(&server, &bot, &path, &content).map_err(|e| e.to_string());
            let _ = tx.send(BgEvent::ExplorerSaved(res));
        });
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

    fn draw_sidebar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("bot_panel_sidebar")
            .resizable(true)
            .default_size(305.0)
            .size_range(240.0..=440.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Header + save state
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("BOT FLEET")
                                    .size(11.5)
                                    .strong()
                                    .color(TEXT_SECONDARY),
                            );
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                let sc = if self.save_error {
                                    ACCENT_ERR
                                } else if self.config_dirty {
                                    ACCENT_WARN_TEXT
                                } else {
                                    TEXT_MUTED
                                };
                                let st = if self.config_dirty {
                                    "Unsaved edits"
                                } else {
                                    self.save_status.as_str()
                                };
                                ui.label(RichText::new(st).size(10.5).color(sc));
                            });
                        });

                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(!self.action_busy, egui::Button::new("+ ADD BOT"))
                                .clicked()
                            {
                                self.add_modal = Some(AddBotModal {
                                    target: BotTarget::LocalWindows,
                                    name: String::new(),
                                    local_dir: String::new(),
                                    repo: String::new(),
                                    entry_file: String::new(),
                                    runtime: LocalRuntime::Auto,
                                    duplicate_source_id: None,
                                    error: None,
                                });
                            }
                            let has_bot = self.store.active_bot().is_some();
                            if ui
                                .add_enabled(!self.action_busy && has_bot, egui::Button::new("DUP"))
                                .on_hover_text("Duplicate selected bot setup")
                                .clicked()
                                && let Some(src) = self.store.active_bot().cloned()
                            {
                                self.add_modal = Some(AddBotModal {
                                    target: src.target,
                                    name: format!("{} copy", src.name),
                                    local_dir: String::new(),
                                    repo: src.repo,
                                    entry_file: src.entry_file,
                                    runtime: src.runtime,
                                    duplicate_source_id: Some(src.id),
                                    error: None,
                                });
                            }
                            if ui
                                .add_enabled(
                                    !self.action_busy && has_bot,
                                    egui::Button::new(RichText::new("REMOVE").color(ACCENT_ERR)),
                                )
                                .clicked()
                                && let Some(bot) = self.store.active_bot().cloned()
                            {
                                if self.config_dirty {
                                    self.save_store();
                                }
                                let rev = self.store.removal_revision(&bot.id).unwrap_or_default();
                                let folder = match bot.target {
                                    BotTarget::LocalWindows => bot.local_dir.clone(),
                                    BotTarget::RemoteOracle => bot.dir.clone(),
                                };
                                self.remove_modal = Some(RemoveBotModal {
                                    confirm_expected: bot.confirm_token(),
                                    bot_id: bot.id,
                                    bot_name: bot.name,
                                    target: bot.target,
                                    folder_display: folder,
                                    revision: rev,
                                    mode: RemoveMode::ProfileOnly,
                                    typed_confirm: String::new(),
                                    confirm_delete_files: false,
                                    error: None,
                                });
                            }
                            if ui
                                .add_enabled(!self.action_busy, egui::Button::new("IMPORT"))
                                .on_hover_text(
                                    "Import bots from library.json or Oracle config.json",
                                )
                                .clicked()
                            {
                                self.import_modal = true;
                            }
                        });

                        ui.add_space(6.0);
                        // Target filter & quick mode switcher (ALL | LOCAL | ORACLE SSH)
                        let total_cnt = self.store.bots.len();
                        let local_cnt = self
                            .store
                            .bots
                            .iter()
                            .filter(|b| b.target == BotTarget::LocalWindows)
                            .count();
                        let remote_cnt = self
                            .store
                            .bots
                            .iter()
                            .filter(|b| b.target == BotTarget::RemoteOracle)
                            .count();
                        ui.horizontal(|ui| {
                            for (flt, lbl) in [
                                (TargetFilter::All, format!("ALL ({total_cnt})")),
                                (TargetFilter::Local, format!("LOCAL ({local_cnt})")),
                                (TargetFilter::Remote, format!("ORACLE SSH ({remote_cnt})")),
                            ] {
                                let active = self.target_filter == flt;
                                let btn = egui::Button::new(
                                    RichText::new(lbl).size(10.5).strong().color(if active {
                                        TEXT_PRIMARY
                                    } else {
                                        TEXT_SECONDARY
                                    }),
                                )
                                .fill(if active { BG_ACTIVE } else { BG_SURFACE })
                                .stroke(Stroke::new(
                                    1.0,
                                    if active {
                                        TEXT_PRIMARY
                                    } else {
                                        BORDER_HAIRLINE
                                    },
                                ))
                                .corner_radius(CornerRadius::same(2));
                                if ui.add(btn).clicked() {
                                    self.target_filter = flt;
                                    // Auto-select first matching bot if current bot doesn't match filter
                                    let matches_active =
                                        self.store.active_bot().is_some_and(|b| match flt {
                                            TargetFilter::All => true,
                                            TargetFilter::Local => {
                                                b.target == BotTarget::LocalWindows
                                            }
                                            TargetFilter::Remote => {
                                                b.target == BotTarget::RemoteOracle
                                            }
                                        });
                                    if !matches_active
                                        && let Some(first_id) = self
                                            .store
                                            .bots
                                            .iter()
                                            .find(|b| match flt {
                                                TargetFilter::All => true,
                                                TargetFilter::Local => {
                                                    b.target == BotTarget::LocalWindows
                                                }
                                                TargetFilter::Remote => {
                                                    b.target == BotTarget::RemoteOracle
                                                }
                                            })
                                            .map(|b| b.id.clone())
                                    {
                                        self.select_bot(&first_id);
                                    }
                                }
                            }
                        });

                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.bot_search)
                                .desired_width(ui.available_width())
                                .hint_text("Filter bots by name, folder, PM2 app..."),
                        );
                        ui.add_space(4.0);

                        // Fleet list
                        let q = self.bot_search.trim().to_ascii_lowercase();
                        let bots_snap: Vec<BotProfile> = self.store.bots.clone();
                        let active_id = self.store.active_bot_id.clone();

                        if bots_snap.is_empty() {
                            ui.label(
                                RichText::new("No bots saved. Click + ADD BOT or IMPORT.")
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                            );
                        } else {
                            for b in &bots_snap {
                                match self.target_filter {
                                    TargetFilter::All => {}
                                    TargetFilter::Local if b.target != BotTarget::LocalWindows => {
                                        continue;
                                    }
                                    TargetFilter::Remote if b.target != BotTarget::RemoteOracle => {
                                        continue;
                                    }
                                    _ => {}
                                }
                                if !q.is_empty()
                                    && !b.name.to_ascii_lowercase().contains(&q)
                                    && !b.app.to_ascii_lowercase().contains(&q)
                                    && !b.local_dir.to_ascii_lowercase().contains(&q)
                                {
                                    continue;
                                }
                                let selected = b.id == active_id;
                                let is_online = match b.target {
                                    BotTarget::LocalWindows => self.local_mgr.is_running(&b.id),
                                    BotTarget::RemoteOracle => self
                                        .remote_status
                                        .as_ref()
                                        .and_then(|s| s.apps.iter().find(|a| a.name == b.app))
                                        .map(|a| a.status == "online")
                                        .unwrap_or(false),
                                };
                                let dot_color = if is_online {
                                    ACCENT_OK_TEXT
                                } else {
                                    TEXT_MUTED
                                };

                                let row = egui::Frame::new()
                                    .fill(if selected { BG_ACTIVE } else { BG_SURFACE })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if selected {
                                            BORDER_FOCUS
                                        } else {
                                            BORDER_HAIRLINE
                                        },
                                    ))
                                    .corner_radius(CornerRadius::same(2))
                                    .inner_margin(egui::Margin::symmetric(8, 5));

                                let resp = row
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(if is_online {
                                                    "●"
                                                } else {
                                                    "○"
                                                })
                                                .size(10.0)
                                                .color(dot_color),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&b.name)
                                                        .size(12.0)
                                                        .strong()
                                                        .color(if selected {
                                                            TEXT_PRIMARY
                                                        } else {
                                                            TEXT_SECONDARY
                                                        }),
                                                )
                                                .truncate(),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    let tc = match b.target {
                                                        BotTarget::LocalWindows => ACCENT_LOCAL,
                                                        BotTarget::RemoteOracle => ACCENT_REMOTE,
                                                    };
                                                    badge(ui, b.target.short_badge(), tc);
                                                },
                                            );
                                        });
                                    })
                                    .response
                                    .interact(egui::Sense::click());
                                if resp.clicked() {
                                    self.select_bot(&b.id);
                                }
                            }
                        }

                        // Selected bot configuration form
                        if let Some(bot) = self.store.active_bot_mut() {
                            ui.add_space(10.0);
                            ui.separator();
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("SELECTED BOT CONFIG")
                                    .size(11.0)
                                    .strong()
                                    .color(TEXT_MUTED),
                            );

                            let mut changed = false;

                            ui.label(RichText::new("Display Name").size(11.0).color(TEXT_MUTED));
                            changed |= ui
                                .add_enabled(
                                    !self.action_busy,
                                    egui::TextEdit::singleline(&mut bot.name)
                                        .desired_width(ui.available_width()),
                                )
                                .changed();

                            ui.label(RichText::new("Target Mode").size(11.0).color(TEXT_MUTED));
                            let cur_target = bot.target;
                            let mut switch_req: Option<BotTarget> = None;
                            ui.horizontal(|ui| {
                                for (tgt, lbl, col) in [
                                    (BotTarget::LocalWindows, "LOCAL WINDOWS", ACCENT_LOCAL),
                                    (BotTarget::RemoteOracle, "ORACLE SSH", ACCENT_REMOTE),
                                ] {
                                    let active = cur_target == tgt;
                                    let btn = egui::Button::new(
                                        RichText::new(lbl).size(10.5).strong().color(if active {
                                            col
                                        } else {
                                            TEXT_MUTED
                                        }),
                                    )
                                    .fill(if active { BG_ACTIVE } else { BG_SURFACE })
                                    .stroke(Stroke::new(
                                        1.0,
                                        if active { col } else { BORDER_HAIRLINE },
                                    ))
                                    .corner_radius(CornerRadius::same(2));
                                    if ui.add_enabled(!self.action_busy, btn).clicked()
                                        && cur_target != tgt
                                    {
                                        switch_req = Some(tgt);
                                    }
                                }
                            });

                            match bot.target {
                                BotTarget::LocalWindows => {
                                    ui.label(
                                        RichText::new("Windows Bot Folder")
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                    ui.horizontal(|ui| {
                                        changed |= ui
                                            .add_enabled(
                                                !self.action_busy,
                                                egui::TextEdit::singleline(&mut bot.local_dir)
                                                    .desired_width(ui.available_width() - 62.0),
                                            )
                                            .changed();
                                        if ui.small_button("Browse").clicked()
                                            && let Some(p) = rfd::FileDialog::new().pick_folder()
                                        {
                                            bot.local_dir = p.to_string_lossy().to_string();
                                            changed = true;
                                        }
                                    });

                                    ui.label(RichText::new("Runtime").size(11.0).color(TEXT_MUTED));
                                    egui::ComboBox::from_id_salt("bot_local_runtime")
                                        .selected_text(bot.runtime.label())
                                        .width(ui.available_width())
                                        .show_ui(ui, |ui| {
                                            for rt in LocalRuntime::ALL {
                                                changed |= ui
                                                    .selectable_value(
                                                        &mut bot.runtime,
                                                        *rt,
                                                        rt.label(),
                                                    )
                                                    .changed();
                                            }
                                        });

                                    ui.label(
                                        RichText::new("Start Command (optional override)")
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                    changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(&mut bot.start_cmd)
                                                .hint_text("Auto (e.g. ant, npm.cmd, python)")
                                                .desired_width(ui.available_width()),
                                        )
                                        .changed();

                                    ui.label(
                                        RichText::new("Start Args").size(11.0).color(TEXT_MUTED),
                                    );
                                    changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(&mut bot.start_args)
                                                .hint_text("e.g. run start")
                                                .desired_width(ui.available_width()),
                                        )
                                        .changed();
                                }
                                BotTarget::RemoteOracle => {
                                    ui.label(
                                        RichText::new("Remote Linux Install Folder")
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                    changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(&mut bot.dir)
                                                .hint_text("/home/opc/bots/my-bot")
                                                .desired_width(ui.available_width()),
                                        )
                                        .changed();

                                    ui.label(
                                        RichText::new("PM2 App Name").size(11.0).color(TEXT_MUTED),
                                    );
                                    changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(&mut bot.app)
                                                .hint_text("my-bot")
                                                .desired_width(ui.available_width()),
                                        )
                                        .changed();
                                }
                            }

                            ui.label(
                                RichText::new("Git Repository URL")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                            changed |= ui
                                .add_enabled(
                                    !self.action_busy,
                                    egui::TextEdit::singleline(&mut bot.repo)
                                        .hint_text("https://github.com/org/bot.git")
                                        .desired_width(ui.available_width()),
                                )
                                .changed();

                            ui.label(RichText::new("Git Branch").size(11.0).color(TEXT_MUTED));
                            changed |= ui
                                .add_enabled(
                                    !self.action_busy,
                                    egui::TextEdit::singleline(&mut bot.branch)
                                        .hint_text("main")
                                        .desired_width(ui.available_width()),
                                )
                                .changed();

                            // Collapsible build & local file overrides
                            ui.add_space(6.0);
                            let adv_label = if self.show_advanced_section {
                                "▾ Build, Slash Commands & .env"
                            } else {
                                "▸ Build, Slash Commands & .env"
                            };
                            if ui.small_button(adv_label).clicked() {
                                self.show_advanced_section = !self.show_advanced_section;
                            }
                            if self.show_advanced_section {
                                ui.label(
                                    RichText::new("Build Command").size(11.0).color(TEXT_MUTED),
                                );
                                changed |= ui
                                    .add_enabled(
                                        !self.action_busy,
                                        egui::TextEdit::singleline(&mut bot.build_cmd)
                                            .desired_width(ui.available_width()),
                                    )
                                    .changed();

                                ui.label(
                                    RichText::new("Slash Command Sync")
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );
                                changed |= ui
                                    .add_enabled(
                                        !self.action_busy,
                                        egui::TextEdit::singleline(&mut bot.cmd_sync_cmd)
                                            .hint_text("e.g. npm run deploy")
                                            .desired_width(ui.available_width()),
                                    )
                                    .changed();

                                ui.label(
                                    RichText::new("Entry File (optional)")
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );
                                changed |= ui
                                    .add_enabled(
                                        !self.action_busy,
                                        egui::TextEdit::singleline(&mut bot.entry_file)
                                            .hint_text("e.g. dist/index.js")
                                            .desired_width(ui.available_width()),
                                    )
                                    .changed();

                                ui.label(
                                    RichText::new("Local .env Path (optional)")
                                        .size(11.0)
                                        .color(TEXT_MUTED),
                                );
                                ui.horizontal(|ui| {
                                    let field = match bot.target {
                                        BotTarget::LocalWindows => &mut bot.env_file,
                                        BotTarget::RemoteOracle => &mut bot.local_env,
                                    };
                                    changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(field)
                                                .desired_width(ui.available_width() - 62.0),
                                        )
                                        .changed();
                                    if ui.small_button("Pick").clicked()
                                        && let Some(p) = rfd::FileDialog::new().pick_file()
                                    {
                                        *field = p.to_string_lossy().to_string();
                                        changed = true;
                                    }
                                });

                                if bot.target == BotTarget::RemoteOracle {
                                    ui.label(
                                        RichText::new("Local Source Folder (for Upload Code)")
                                            .size(11.0)
                                            .color(TEXT_MUTED),
                                    );
                                    ui.horizontal(|ui| {
                                        changed |= ui
                                            .add_enabled(
                                                !self.action_busy,
                                                egui::TextEdit::singleline(&mut bot.local_bot)
                                                    .desired_width(ui.available_width() - 62.0),
                                            )
                                            .changed();
                                        if ui.small_button("Pick").clicked()
                                            && let Some(p) = rfd::FileDialog::new().pick_folder()
                                        {
                                            bot.local_bot = p.to_string_lossy().to_string();
                                            changed = true;
                                        }
                                    });
                                }
                            }

                            if changed {
                                self.config_dirty = true;
                            }
                            if let Some(new_tgt) = switch_req {
                                self.switch_active_bot_target(new_tgt);
                            }
                        }

                        // Shared Oracle SSH Server Section
                        let is_remote_selected = self
                            .store
                            .active_bot()
                            .map(|b| b.target == BotTarget::RemoteOracle)
                            .unwrap_or(false);
                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(4.0);
                        let ssh_open = self.show_ssh_server_section || is_remote_selected;
                        let ssh_label = if ssh_open {
                            "▾ Oracle VM SSH Server (Shared)"
                        } else {
                            "▸ Oracle VM SSH Server (Shared)"
                        };
                        if ui.small_button(ssh_label).clicked() {
                            self.show_ssh_server_section = !ssh_open;
                        }
                        if ssh_open {
                            let mut srv_changed = false;
                            ui.label(RichText::new("Host / IP").size(11.0).color(TEXT_MUTED));
                            srv_changed |= ui
                                .add_enabled(
                                    !self.action_busy,
                                    egui::TextEdit::singleline(&mut self.store.server.host)
                                        .hint_text("vm.example.com")
                                        .desired_width(ui.available_width()),
                                )
                                .changed();

                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new("SSH User").size(11.0).color(TEXT_MUTED),
                                    );
                                    srv_changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(&mut self.store.server.user)
                                                .desired_width(140.0),
                                        )
                                        .changed();
                                });
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Port").size(11.0).color(TEXT_MUTED));
                                    srv_changed |= ui
                                        .add_enabled(
                                            !self.action_busy,
                                            egui::TextEdit::singleline(&mut self.store.server.port)
                                                .desired_width(64.0),
                                        )
                                        .changed();
                                });
                            });

                            ui.label(
                                RichText::new("Private SSH Key File")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                            ui.horizontal(|ui| {
                                srv_changed |= ui
                                    .add_enabled(
                                        !self.action_busy,
                                        egui::TextEdit::singleline(&mut self.store.server.key)
                                            .desired_width(ui.available_width() - 62.0),
                                    )
                                    .changed();
                                if ui.small_button("Pick").clicked()
                                    && let Some(p) = rfd::FileDialog::new().pick_file()
                                {
                                    self.store.server.key = p.to_string_lossy().to_string();
                                    srv_changed = true;
                                }
                            });

                            ui.label(
                                RichText::new("GitHub PAT (optional, masked)")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                            srv_changed |= ui
                                .add_enabled(
                                    !self.action_busy,
                                    egui::TextEdit::singleline(&mut self.store.server.token)
                                        .password(true)
                                        .desired_width(ui.available_width()),
                                )
                                .changed();

                            if srv_changed {
                                self.config_dirty = true;
                            }

                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add_enabled(
                                        !self.action_busy && !self.store.server.host.is_empty(),
                                        egui::Button::new("Test SSH"),
                                    )
                                    .clicked()
                                {
                                    self.trigger_action("test", "Test SSH Connection");
                                }
                                if ui
                                    .add_enabled(
                                        !self.action_busy && !self.store.server.key.is_empty(),
                                        egui::Button::new("Fix Key Perms"),
                                    )
                                    .on_hover_text(
                                        "Runs icacls to fix Windows OpenSSH key permissions",
                                    )
                                    .clicked()
                                {
                                    self.trigger_action("fixkey", "Fix SSH Key Permissions");
                                }
                            });
                        }

                        ui.add_space(8.0);
                        let save_btn = egui::Button::new(
                            RichText::new(if self.config_dirty {
                                "SAVE CONFIG *"
                            } else {
                                "SAVE CONFIG"
                            })
                            .strong()
                            .color(if self.config_dirty {
                                Color32::BLACK
                            } else {
                                TEXT_PRIMARY
                            }),
                        )
                        .fill(if self.config_dirty {
                            Color32::from_rgb(232, 232, 232)
                        } else {
                            BG_SURFACE
                        })
                        .min_size(Vec2::new(ui.available_width(), 28.0));
                        if ui.add_enabled(!self.action_busy, save_btn).clicked() {
                            self.save_store();
                        }
                    });
            });
    }

    fn draw_workspace(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default()
            .frame(panel_frame(BG_CANVAS))
            .show(ui, |ui| {
                let Some(bot) = self.store.active_bot().cloned() else {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(
                                RichText::new("No Discord bot profile selected.")
                                    .size(16.0)
                                    .color(TEXT_SECONDARY),
                            );
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(
                                    "Click '+ ADD BOT' or 'IMPORT' in the sidebar to add local Windows or Oracle VM bots.",
                                )
                                .size(12.0)
                                .color(TEXT_MUTED),
                            );
                        });
                    });
                    return;
                };

                // Header row
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&bot.name)
                                    .size(19.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            let tc = match bot.target {
                                BotTarget::LocalWindows => ACCENT_LOCAL,
                                BotTarget::RemoteOracle => ACCENT_REMOTE,
                            };
                            badge(ui, bot.target.label(), tc);

                            let (switch_lbl, next_target) = match bot.target {
                                BotTarget::LocalWindows => {
                                    ("⇄ SWITCH TO ORACLE SSH", BotTarget::RemoteOracle)
                                }
                                BotTarget::RemoteOracle => {
                                    ("⇄ SWITCH TO LOCAL", BotTarget::LocalWindows)
                                }
                            };
                            let switch_btn = egui::Button::new(
                                RichText::new(switch_lbl)
                                    .size(10.5)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            )
                            .fill(BG_SURFACE)
                            .stroke(Stroke::new(1.0, BORDER_CONTROL))
                            .corner_radius(CornerRadius::same(2));
                            if ui
                                .add_enabled(!self.action_busy, switch_btn)
                                .on_hover_text("Toggle this bot between Local Windows and Oracle VM SSH mode")
                                .clicked()
                            {
                                self.switch_active_bot_target(next_target);
                            }
                        });
                        ui.label(
                            RichText::new(bot.subtitle())
                                .monospace()
                                .size(11.0)
                                .color(TEXT_MUTED),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        match bot.target {
                            BotTarget::LocalWindows => {
                                let dir = bot.resolved_local_dir();
                                if ui
                                    .add_enabled(dir.is_dir(), egui::Button::new("FOLDER"))
                                    .clicked()
                                {
                                    let _ = open_folder(&dir);
                                }
                                if ui
                                    .add_enabled(dir.is_dir(), egui::Button::new("TERMINAL"))
                                    .clicked()
                                {
                                    let _ = open_terminal(&dir);
                                }
                            }
                            BotTarget::RemoteOracle => {
                                ui.checkbox(&mut self.auto_refresh_remote, "Auto 30s");
                                if ui
                                    .add_enabled(
                                        !self.remote_status_busy
                                            && !self.store.server.host.is_empty(),
                                        egui::Button::new(if self.remote_status_busy {
                                            "CHECKING..."
                                        } else {
                                            "REFRESH"
                                        }),
                                    )
                                    .clicked()
                                {
                                    self.trigger_remote_status();
                                }
                            }
                        }
                    });
                });

                ui.add_space(6.0);

                // Activity bar
                let border_accent = match self.activity_state {
                    ActivityState::Idle => TEXT_MUTED,
                    ActivityState::Running => TEXT_PRIMARY,
                    ActivityState::Success => ACCENT_OK_TEXT,
                    ActivityState::Failed => ACCENT_ERR,
                    ActivityState::Cancelled => ACCENT_WARN_TEXT,
                };
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, border_accent))
                    .corner_radius(CornerRadius::same(2))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let state_suffix = match self.activity_state {
                                ActivityState::Idle => "",
                                ActivityState::Running => " · Running",
                                ActivityState::Success => " · Completed",
                                ActivityState::Failed => " · Failed",
                                ActivityState::Cancelled => " · Cancelled",
                            };
                            ui.label(
                                RichText::new(format!("{}{}", self.activity_label, state_suffix))
                                    .size(12.0)
                                    .color(TEXT_PRIMARY),
                            );
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                if self.action_busy
                                    && ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("CANCEL").color(ACCENT_ERR),
                                            ),
                                        )
                                        .clicked()
                                    && let Some(c) = &self.action_cancel
                                {
                                    c.store(true, Ordering::Relaxed);
                                }
                                let elapsed = self
                                    .activity_started
                                    .map(|s| s.elapsed().as_secs())
                                    .or(self.activity_elapsed_final);
                                if let Some(secs) = elapsed {
                                    ui.label(
                                        RichText::new(format_duration_secs(secs))
                                            .monospace()
                                            .size(11.5)
                                            .color(TEXT_MUTED),
                                    );
                                }
                            });
                        });
                    });

                ui.add_space(6.0);

                // Metric cards row
                self.draw_metric_cards(ui, &bot);

                ui.add_space(6.0);

                // Workspace tabs
                ui.horizontal(|ui| {
                    for (t, label) in [
                        (WorkspaceTab::Control, "CONTROL"),
                        (WorkspaceTab::FileExplorer, "FILE EXPLORER"),
                        (WorkspaceTab::RepoServer, "REPO & SERVER"),
                    ] {
                        let active = self.tab == t;
                        let btn = egui::Button::new(
                            RichText::new(label)
                                .size(11.5)
                                .strong()
                                .color(if active { TEXT_PRIMARY } else { TEXT_SECONDARY }),
                        )
                        .fill(if active { BG_ACTIVE } else { BG_PANEL })
                        .stroke(Stroke::new(
                            1.0,
                            if active {
                                TEXT_PRIMARY
                            } else {
                                BORDER_HAIRLINE
                            },
                        ))
                        .corner_radius(CornerRadius::same(2))
                        .min_size(Vec2::new(110.0, 26.0));
                        if ui.add(btn).clicked() {
                            self.tab = t;
                            if t == WorkspaceTab::FileExplorer
                                && self.exp_loaded_for != bot.id
                            {
                                let start_dir = match bot.target {
                                    BotTarget::LocalWindows => bot.local_dir.clone(),
                                    BotTarget::RemoteOracle => bot.dir.clone(),
                                };
                                self.trigger_explorer_list(start_dir);
                            }
                        }
                    }
                });

                ui.add_space(6.0);

                match self.tab {
                    WorkspaceTab::Control => {
                        self.draw_control_tab(ui, &bot);
                        ui.add_space(6.0);
                        self.draw_console_panel(ui, &bot);
                    }
                    WorkspaceTab::FileExplorer => {
                        self.draw_explorer_tab(ui, &bot);
                    }
                    WorkspaceTab::RepoServer => {
                        self.draw_repo_server_tab(ui, &bot);
                        ui.add_space(6.0);
                        self.draw_console_panel(ui, &bot);
                    }
                }
            });
    }

    fn draw_metric_cards(&self, ui: &mut egui::Ui, bot: &BotProfile) {
        let cards: Vec<(&str, String, Color32)> = match bot.target {
            BotTarget::LocalWindows => {
                let st = self.local_mgr.status(&bot.id);
                let (state_txt, state_col, pid_txt, mem_txt, rs_txt) = match st {
                    LocalBotStatus::Stopped => (
                        "Stopped".to_string(),
                        TEXT_SECONDARY,
                        "-".to_string(),
                        "-".to_string(),
                        "0".to_string(),
                    ),
                    LocalBotStatus::Running {
                        pid,
                        restarts,
                        mem_bytes,
                        ..
                    } => (
                        "Online".to_string(),
                        ACCENT_OK_TEXT,
                        format!("PID {pid}"),
                        mem_bytes
                            .map(explorer::format_bytes)
                            .unwrap_or_else(|| "-".to_string()),
                        restarts.to_string(),
                    ),
                    LocalBotStatus::Exited { code, restarts, .. } => (
                        format!(
                            "Exited ({})",
                            code.map(|c| c.to_string()).unwrap_or_else(|| "sig".into())
                        ),
                        ACCENT_WARN_TEXT,
                        "-".to_string(),
                        "-".to_string(),
                        restarts.to_string(),
                    ),
                    LocalBotStatus::Failed(_) => (
                        "Error".to_string(),
                        ACCENT_ERR,
                        "-".to_string(),
                        "-".to_string(),
                        "-".to_string(),
                    ),
                };
                let up_txt = self
                    .local_mgr
                    .uptime_secs(&bot.id)
                    .map(format_duration_secs)
                    .unwrap_or_else(|| "-".to_string());
                let host_ram = host_memory_mb()
                    .map(|(u, t)| format!("{:.1}/{:.1} GB", u as f64 / 1024.0, t as f64 / 1024.0))
                    .unwrap_or_else(|| "-".to_string());
                vec![
                    ("BOT", state_txt, state_col),
                    ("UPTIME", up_txt, TEXT_PRIMARY),
                    ("MEMORY", mem_txt, TEXT_PRIMARY),
                    ("PROCESS", pid_txt, TEXT_PRIMARY),
                    ("RESTARTS", rs_txt, TEXT_PRIMARY),
                    ("HOST RAM", host_ram, TEXT_PRIMARY),
                ]
            }
            BotTarget::RemoteOracle => {
                let snap = self.remote_status.as_ref();
                if let Some(s) = snap {
                    if let Some(err) = &s.error {
                        vec![
                            ("BOT", "Unreachable".to_string(), ACCENT_ERR),
                            ("STATUS", err.chars().take(36).collect(), ACCENT_ERR),
                            ("LOAD", "-".to_string(), TEXT_MUTED),
                            ("RAM", "-".to_string(), TEXT_MUTED),
                            ("DISK", "-".to_string(), TEXT_MUTED),
                        ]
                    } else {
                        let app = s.apps.iter().find(|a| a.name == bot.app);
                        let (st_txt, st_col) = match app {
                            Some(a) if a.status == "online" => {
                                ("online".to_string(), ACCENT_OK_TEXT)
                            }
                            Some(a) => (a.status.clone(), ACCENT_WARN_TEXT),
                            None => ("Not started".to_string(), ACCENT_WARN_TEXT),
                        };
                        let mem = app
                            .map(|a| format!("{} MB", a.mem_bytes / 1_048_576))
                            .unwrap_or_else(|| "-".to_string());
                        let cpu = app
                            .map(|a| format!("{:.0}%", a.cpu_pct))
                            .unwrap_or_else(|| "-".to_string());
                        let rs = app
                            .map(|a| a.restarts.to_string())
                            .unwrap_or_else(|| "-".to_string());
                        vec![
                            ("BOT", st_txt, st_col),
                            ("BOT RAM", mem, TEXT_PRIMARY),
                            ("BOT CPU", cpu, TEXT_PRIMARY),
                            ("RESTARTS", rs, TEXT_PRIMARY),
                            ("VM RAM", s.mem.clone(), TEXT_PRIMARY),
                            ("VM DISK", s.disk.clone(), TEXT_PRIMARY),
                        ]
                    }
                } else {
                    vec![
                        ("BOT", "Unchecked".to_string(), TEXT_MUTED),
                        ("BOT RAM", "-".to_string(), TEXT_MUTED),
                        ("BOT CPU", "-".to_string(), TEXT_MUTED),
                        ("RESTARTS", "-".to_string(), TEXT_MUTED),
                        ("VM RAM", "-".to_string(), TEXT_MUTED),
                        ("VM DISK", "-".to_string(), TEXT_MUTED),
                    ]
                }
            }
        };

        let n = cards.len() as f32;
        let card_w = ((ui.available_width() - 6.0 * (n - 1.0)) / n).max(95.0);
        ui.horizontal_wrapped(|ui| {
            for (label, val, col) in cards {
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                    .corner_radius(CornerRadius::same(2))
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(card_w - 18.0);
                        ui.label(RichText::new(label).size(9.5).color(TEXT_MUTED));
                        ui.add(
                            egui::Label::new(RichText::new(val).size(13.0).strong().color(col))
                                .truncate(),
                        );
                    });
            }
        });
    }

    fn draw_control_tab(&mut self, ui: &mut egui::Ui, bot: &BotProfile) {
        let busy = self.action_busy;
        let is_local = bot.target == BotTarget::LocalWindows;
        let local_running = is_local && self.local_mgr.is_running(&bot.id);

        card_frame(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("BOT LIFECYCLE")
                    .size(10.5)
                    .strong()
                    .color(TEXT_MUTED),
            );
            ui.horizontal_wrapped(|ui| {
                let start_btn =
                    egui::Button::new(RichText::new("▶ START").strong().color(Color32::WHITE))
                        .fill(ACCENT_OK);
                if ui.add_enabled(!busy && !local_running, start_btn).clicked() {
                    self.trigger_action("start", "Start Bot");
                }

                let stop_btn =
                    egui::Button::new(RichText::new("■ STOP").strong().color(Color32::WHITE))
                        .fill(ACCENT_STOP);
                if ui
                    .add_enabled(!busy && (!is_local || local_running), stop_btn)
                    .clicked()
                {
                    self.trigger_action("stop", "Stop Bot");
                }

                if ui
                    .add_enabled(!busy, egui::Button::new("↻ RESTART"))
                    .clicked()
                {
                    self.trigger_action("restart", "Restart Bot");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("STOP OTHERS & START"))
                    .clicked()
                {
                    self.trigger_action("solo", "Stop Others & Start");
                }
                if !is_local
                    && ui
                        .add_enabled(!busy, egui::Button::new("PM2 STATUS"))
                        .clicked()
                {
                    self.trigger_action("status", "PM2 Status");
                }
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new("DEPLOY & ENV")
                    .size(10.5)
                    .strong()
                    .color(TEXT_MUTED),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!busy, egui::Button::new("PULL & DEPLOY"))
                    .clicked()
                {
                    self.trigger_action("deploy", "Pull & Deploy");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("DEPLOY CURRENT FILES"))
                    .clicked()
                {
                    self.trigger_action("redeploy", "Deploy Current Files");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("SYNC SLASH COMMANDS"))
                    .clicked()
                {
                    self.trigger_action("cmds", "Sync Slash Commands");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("SHOW .ENV KEYS"))
                    .clicked()
                {
                    self.trigger_action("envshow", "Show .env Keys");
                }
                if !is_local {
                    if ui
                        .add_enabled(!busy, egui::Button::new("UPLOAD .ENV"))
                        .clicked()
                    {
                        self.trigger_action("env", "Upload .env");
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("UPLOAD CODE & DEPLOY"))
                        .clicked()
                    {
                        self.trigger_action("code", "Upload Code & Deploy");
                    }
                }
            });

            if !is_local {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("REMOTE PM2 LOGS")
                        .size(10.5)
                        .strong()
                        .color(TEXT_MUTED),
                );
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("remote_log_lines")
                        .selected_text(format!("{} lines", self.remote_log_lines))
                        .width(92.0)
                        .show_ui(ui, |ui| {
                            for n in [100u32, 200, 500, 1000, 3000] {
                                ui.selectable_value(
                                    &mut self.remote_log_lines,
                                    n,
                                    format!("{n} lines"),
                                );
                            }
                        });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.remote_log_filter)
                            .desired_width(170.0)
                            .hint_text("Filter remote log text"),
                    );
                    ui.checkbox(&mut self.remote_log_err_only, "Errors only");
                    if ui
                        .add_enabled(!busy, egui::Button::new("FETCH LOGS"))
                        .clicked()
                    {
                        self.trigger_action("logs", "Fetch PM2 Logs");
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("FOLLOW LIVE"))
                        .clicked()
                    {
                        self.trigger_action("follow", "Follow Live Logs");
                    }
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(RichText::new("FLUSH LOGS").color(ACCENT_ERR)),
                        )
                        .clicked()
                    {
                        self.confirm_modal = Some(ConfirmActionModal {
                            title: "Flush Remote Logs".to_string(),
                            description: format!("Delete PM2 logs for '{}'?", bot.name),
                            action: "flush".to_string(),
                        });
                    }
                });
            }
        });
    }

    fn draw_repo_server_tab(&mut self, ui: &mut egui::Ui, bot: &BotProfile) {
        let busy = self.action_busy;
        let is_local = bot.target == BotTarget::LocalWindows;

        card_frame(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("REPOSITORY").size(10.5).strong().color(TEXT_MUTED));
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!busy, egui::Button::new("CLONE / UPDATE REPO"))
                    .clicked()
                {
                    self.trigger_action("clone", "Clone / Update Repo");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("PREPARE BOT FILES"))
                    .clicked()
                {
                    self.trigger_action("prepare", "Prepare Bot Files");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("REPO STATUS"))
                    .clicked()
                {
                    self.trigger_action("gitstatus", "Repo Status");
                }
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(RichText::new("RESET TO REMOTE").color(ACCENT_ERR)),
                    )
                    .clicked()
                {
                    self.confirm_modal = Some(ConfirmActionModal {
                        title: "Reset Repository to Remote".to_string(),
                        description: "Discard uncommitted changes and clean untracked files (keeping .env, *.db*, and backups/)?".to_string(),
                        action: "resetrepo".to_string(),
                    });
                }
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new(if is_local {
                    "LOCAL MAINTENANCE"
                } else {
                    "ORACLE VM SERVER (ARM64 & x64)"
                })
                .size(10.5)
                .strong()
                .color(TEXT_MUTED),
            );
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!busy, egui::Button::new("BACK UP DATABASE"))
                    .clicked()
                {
                    self.trigger_action("backup", "Back Up Database");
                }
                if ui
                    .add_enabled(!busy, egui::Button::new("SYSTEM INFO"))
                    .clicked()
                {
                    self.trigger_action("sysinfo", "System Info");
                }
                if !is_local {
                    if ui
                        .add_enabled(!busy, egui::Button::new("INITIAL SETUP"))
                        .clicked()
                    {
                        self.confirm_modal = Some(ConfirmActionModal {
                            title: "Run Initial VM Setup".to_string(),
                            description: "Installs system packages, Node 22 LTS (ARM64/x64 verified), PM2, and swap on the Oracle VM.".to_string(),
                            action: "setup".to_string(),
                        });
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("UPDATE OS"))
                        .clicked()
                    {
                        self.trigger_action("sysupdate", "Update OS Packages");
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("UPDATE NPM & PM2"))
                        .clicked()
                    {
                        self.trigger_action("npmupdate", "Update npm & PM2");
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("PREPARE MEMORY (SWAP)"))
                        .clicked()
                    {
                        self.trigger_action("memory", "Prepare 2 GiB Swap");
                    }
                    if ui
                        .add_enabled(
                            !busy,
                            egui::Button::new(RichText::new("REBOOT SERVER").color(ACCENT_ERR)),
                        )
                        .clicked()
                    {
                        self.confirm_modal = Some(ConfirmActionModal {
                            title: "Reboot Oracle VM".to_string(),
                            description: "Reboot the entire server? Every running bot on the VM will disconnect.".to_string(),
                            action: "reboot".to_string(),
                        });
                    }
                }
            });
        });
    }

    fn draw_explorer_tab(&mut self, ui: &mut egui::Ui, bot: &BotProfile) {
        let disabled = self.exp_busy || self.action_busy;
        let target = bot.target;

        card_frame(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(ui.available_height());

            // Navigation toolbar
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!disabled, egui::Button::new("BOT FOLDER"))
                    .clicked()
                {
                    let p = match target {
                        BotTarget::LocalWindows => bot.local_dir.clone(),
                        BotTarget::RemoteOracle => bot.dir.clone(),
                    };
                    self.trigger_explorer_list(p);
                }
                if ui.add_enabled(!disabled, egui::Button::new("HOME")).clicked() {
                    let h = if self.exp_home.is_empty() {
                        match target {
                            BotTarget::LocalWindows => std::env::var("USERPROFILE").unwrap_or_default(),
                            BotTarget::RemoteOracle => "~".to_string(),
                        }
                    } else {
                        self.exp_home.clone()
                    };
                    self.trigger_explorer_list(h);
                }
                if ui.add_enabled(!disabled, egui::Button::new("UP")).clicked() {
                    let up = explorer::parent_path(target, &self.exp_path);
                    self.trigger_explorer_list(up);
                }
                if ui
                    .add_enabled(!disabled, egui::Button::new("REFRESH"))
                    .clicked()
                {
                    self.trigger_explorer_list(self.exp_path.clone());
                }
                if ui
                    .add_enabled(!disabled, egui::Button::new("+ FOLDER"))
                    .clicked()
                {
                    self.explorer_modal = Some(ExplorerModal {
                        kind: ExplorerDialogKind::Mkdir,
                        target_path: self.exp_path.clone(),
                        input: String::new(),
                        error: None,
                    });
                }
                if ui
                    .add_enabled(!disabled, egui::Button::new("+ FILE"))
                    .clicked()
                {
                    self.explorer_modal = Some(ExplorerModal {
                        kind: ExplorerDialogKind::NewFile,
                        target_path: self.exp_path.clone(),
                        input: String::new(),
                        error: None,
                    });
                }
                if ui
                    .add_enabled(!disabled, egui::Button::new("UPLOAD FILE"))
                    .clicked()
                    && let Some(picked) = rfd::FileDialog::new().pick_file()
                {
                    self.exp_busy = true;
                    self.exp_status = format!("Uploading {}...", picked.display());
                    let server = self.store.server.clone();
                    let bot_c = bot.clone();
                    let dest_dir = self.exp_path.clone();
                    let tx = self.bg_tx.clone();
                    thread::spawn(move || {
                        let res = explorer::upload_local_file(&server, &bot_c, &picked, &dest_dir)
                            .map(|p| format!("Uploaded to {p}"))
                            .map_err(|e| e.to_string());
                        let _ = tx.send(BgEvent::ExplorerMutated(res));
                    });
                }
            });

            // Path bar + filter
            ui.horizontal(|ui| {
                let path_resp = ui.add_enabled(
                    !disabled,
                    egui::TextEdit::singleline(&mut self.exp_path)
                        .desired_width((ui.available_width() - 290.0).max(160.0))
                        .font(egui::TextStyle::Monospace),
                );
                if ui.add_enabled(!disabled, egui::Button::new("GO")).clicked()
                    || (path_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                {
                    self.trigger_explorer_list(self.exp_path.clone());
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.exp_filter)
                        .desired_width(130.0)
                        .hint_text("Filter files..."),
                );
                ui.checkbox(&mut self.exp_show_hidden, "Hidden");
            });

            // Status strip
            ui.label(
                RichText::new(&self.exp_status)
                    .size(11.0)
                    .color(if self.exp_status_err {
                        ACCENT_ERR
                    } else {
                        TEXT_MUTED
                    }),
            );
            ui.separator();

            // Filtered & sorted entries
            let q = self.exp_filter.trim().to_ascii_lowercase();
            let mut entries: Vec<FileEntry> = self
                .exp_entries
                .iter()
                .filter(|e| self.exp_show_hidden || !e.name.starts_with('.'))
                .filter(|e| q.is_empty() || e.name.to_ascii_lowercase().contains(&q))
                .cloned()
                .collect();
            entries.sort_by(|a, b| {
                let ad = if a.kind == EntryKind::Dir { 0 } else { 1 };
                let bd = if b.kind == EntryKind::Dir { 0 } else { 1 };
                let ord = ad.cmp(&bd).then_with(|| match self.exp_sort_by {
                    "size" => a.size.cmp(&b.size),
                    "mtime" => a.mtime_secs.cmp(&b.mtime_secs),
                    _ => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
                });
                if self.exp_sort_asc { ord } else { ord.reverse() }
            });

            let editing = self.exp_open_file.is_some();
            let avail_w = ui.available_width();
            let avail_h = ui.available_height().max(180.0);

            ui.horizontal_top(|ui| {
                // Left: File table
                let list_w = if editing { (avail_w * 0.48).max(260.0) } else { avail_w };
                ui.allocate_ui(Vec2::new(list_w, avail_h), |ui| {
                    egui::Frame::new()
                        .fill(BG_CANVAS)
                        .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                        .corner_radius(CornerRadius::same(2))
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt("explorer_table_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if entries.is_empty() {
                                        ui.label(
                                            RichText::new("No items to display.")
                                                .size(11.5)
                                                .color(TEXT_MUTED),
                                        );
                                        return;
                                    }
                                    for item in &entries {
                                        let full = explorer::join_path(target, &self.exp_path, &item.name);
                                        let is_open = self
                                            .exp_open_file
                                            .as_ref()
                                            .map(|f| f.path == full)
                                            .unwrap_or(false);
                                        egui::Frame::new()
                                            .fill(if is_open { BG_ACTIVE } else { Color32::TRANSPARENT })
                                            .inner_margin(egui::Margin::symmetric(4, 3))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    let (tag, col) = match item.kind {
                                                        EntryKind::Dir => ("DIR", TEXT_PRIMARY),
                                                        EntryKind::File => ("FILE", TEXT_SECONDARY),
                                                        EntryKind::BrokenLink => ("BAD", ACCENT_ERR),
                                                        EntryKind::Other => ("OTH", TEXT_MUTED),
                                                    };
                                                    badge(ui, tag, col);

                                                    let name_btn = ui.add(
                                                        egui::Button::new(
                                                            RichText::new(&item.name)
                                                                .size(12.0)
                                                                .color(TEXT_PRIMARY),
                                                        )
                                                        .fill(Color32::TRANSPARENT)
                                                        .stroke(Stroke::NONE),
                                                    );
                                                    if name_btn.clicked() && !disabled {
                                                        match item.kind {
                                                            EntryKind::Dir => {
                                                                self.trigger_explorer_list(full.clone());
                                                            }
                                                            EntryKind::File => {
                                                                self.trigger_explorer_open(full.clone());
                                                            }
                                                            _ => {}
                                                        }
                                                    }

                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(Align::Center),
                                                        |ui| {
                                                            if ui
                                                                .add_enabled(
                                                                    !disabled,
                                                                    egui::Button::new(
                                                                        RichText::new("Del")
                                                                            .size(10.5)
                                                                            .color(ACCENT_ERR),
                                                                    ),
                                                                )
                                                                .clicked()
                                                            {
                                                                self.explorer_modal =
                                                                    Some(ExplorerModal {
                                                                        kind: ExplorerDialogKind::Delete,
                                                                        target_path: full.clone(),
                                                                        input: String::new(),
                                                                        error: None,
                                                                    });
                                                            }
                                                            if ui
                                                                .add_enabled(
                                                                    !disabled,
                                                                    egui::Button::new(
                                                                        RichText::new("Ren").size(10.5),
                                                                    ),
                                                                )
                                                                .clicked()
                                                            {
                                                                self.explorer_modal =
                                                                    Some(ExplorerModal {
                                                                        kind: ExplorerDialogKind::Rename,
                                                                        target_path: full.clone(),
                                                                        input: item.name.clone(),
                                                                        error: None,
                                                                    });
                                                            }
                                                            if target == BotTarget::RemoteOracle
                                                                && item.kind == EntryKind::File
                                                                && ui
                                                                    .add_enabled(
                                                                        !disabled,
                                                                        egui::Button::new(
                                                                            RichText::new("DL").size(10.5),
                                                                        ),
                                                                    )
                                                                    .clicked()
                                                                && let Some(save_to) =
                                                                    rfd::FileDialog::new()
                                                                        .set_file_name(&item.name)
                                                                        .save_file()
                                                            {
                                                                self.exp_busy = true;
                                                                self.exp_status =
                                                                    format!("Downloading {}...", item.name);
                                                                let server = self.store.server.clone();
                                                                let tx = self.bg_tx.clone();
                                                                let rp = full.clone();
                                                                thread::spawn(move || {
                                                                    let res =
                                                                        explorer::download_remote_file(
                                                                            &server, &rp, &save_to,
                                                                        )
                                                                        .map(|sz| {
                                                                            format!(
                                                                                "Downloaded {} ({})",
                                                                                save_to.display(),
                                                                                explorer::format_bytes(
                                                                                    sz as u64
                                                                                )
                                                                            )
                                                                        })
                                                                        .map_err(|e| e.to_string());
                                                                    let _ = tx.send(
                                                                        BgEvent::ExplorerMutated(res),
                                                                    );
                                                                });
                                                            }
                                                            if item.kind == EntryKind::File {
                                                                ui.label(
                                                                    RichText::new(
                                                                        explorer::format_bytes(
                                                                            item.size,
                                                                        ),
                                                                    )
                                                                    .monospace()
                                                                    .size(10.5)
                                                                    .color(TEXT_MUTED),
                                                                );
                                                            }
                                                        },
                                                    );
                                                });
                                            });
                                    }
                                });
                        });
                });

                // Right: Inline text editor
                if let Some(open) = self.exp_open_file.clone() {
                    let dirty = !open.binary && self.exp_editor_buf != open.content;
                    let ed_w = (avail_w - list_w - 8.0).max(240.0);
                    ui.allocate_ui(Vec2::new(ed_w, avail_h), |ui| {
                        egui::Frame::new()
                            .fill(BG_CANVAS)
                            .stroke(Stroke::new(1.0, BORDER_CONTROL))
                            .corner_radius(CornerRadius::same(2))
                            .inner_margin(egui::Margin::same(8))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&open.name)
                                                .monospace()
                                                .strong()
                                                .color(TEXT_PRIMARY),
                                        )
                                        .truncate(),
                                    );
                                    if dirty {
                                        badge(ui, "UNSAVED", ACCENT_WARN_TEXT);
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(Align::Center),
                                        |ui| {
                                            if ui.small_button("Close").clicked() {
                                                self.exp_open_file = None;
                                                self.exp_editor_buf.clear();
                                            }
                                            if !open.binary
                                                && ui
                                                    .add_enabled(
                                                        !disabled && dirty,
                                                        egui::Button::new("Save"),
                                                    )
                                                    .clicked()
                                            {
                                                self.trigger_explorer_save();
                                            }
                                        },
                                    );
                                });
                                ui.separator();
                                if open.binary {
                                    ui.label(
                                        RichText::new(format!(
                                            "Binary file ({}) cannot be edited as text.",
                                            explorer::format_bytes(open.size as u64)
                                        ))
                                        .color(TEXT_MUTED),
                                    );
                                } else {
                                    egui::ScrollArea::vertical()
                                        .id_salt("explorer_editor_scroll")
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.add(
                                                egui::TextEdit::multiline(&mut self.exp_editor_buf)
                                                    .font(egui::TextStyle::Monospace)
                                                    .desired_width(ui.available_width())
                                                    .desired_rows(20),
                                            );
                                        });
                                }
                            });
                    });
                }
            });
        });
    }

    fn draw_console_panel(&mut self, ui: &mut egui::Ui, bot: &BotProfile) {
        let busy = self.action_busy;
        let is_local = bot.target == BotTarget::LocalWindows;

        // Custom command bar
        ui.horizontal(|ui| {
            let cmd_resp = ui.add_enabled(
                !busy,
                egui::TextEdit::singleline(&mut self.custom_cmd)
                    .desired_width((ui.available_width() - 108.0).max(160.0))
                    .font(egui::TextStyle::Monospace)
                    .hint_text(if is_local {
                        "Run PowerShell command in local bot folder..."
                    } else {
                        "Run custom bash command on Oracle VM..."
                    }),
            );
            if ui
                .add_enabled(
                    !busy && !self.custom_cmd.trim().is_empty(),
                    egui::Button::new("RUN CMD"),
                )
                .clicked()
                || (cmd_resp.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && !self.custom_cmd.trim().is_empty())
            {
                self.trigger_action("custom", "Custom Command");
            }
        });

        ui.add_space(4.0);

        card_frame(10).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(ui.available_height());

            ui.horizontal_wrapped(|ui| {
                if is_local {
                    for (mode, label) in [
                        (ConsoleMode::BotLiveLogs, "BOT LIVE LOGS"),
                        (ConsoleMode::ActionOutput, "ACTION OUTPUT"),
                    ] {
                        let active = self.console_mode == mode;
                        let btn = egui::Button::new(
                            RichText::new(label).size(10.5).strong().color(if active {
                                TEXT_PRIMARY
                            } else {
                                TEXT_MUTED
                            }),
                        )
                        .fill(if active { BG_ACTIVE } else { BG_SURFACE });
                        if ui.add(btn).clicked() {
                            self.console_mode = mode;
                        }
                    }
                } else {
                    ui.label(
                        RichText::new("ACTION & SSH OUTPUT")
                            .size(11.0)
                            .strong()
                            .color(TEXT_SECONDARY),
                    );
                }

                ui.add(
                    egui::TextEdit::singleline(&mut self.output_search)
                        .desired_width(150.0)
                        .hint_text("Search output..."),
                );
                ui.checkbox(&mut self.output_errors_only, "Errors");
                ui.checkbox(&mut self.output_follow, "Follow");

                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("CLEAR").clicked() {
                        if is_local && self.console_mode == ConsoleMode::BotLiveLogs {
                            self.local_mgr.clear_logs(&bot.id);
                        } else {
                            self.action_output.clear();
                        }
                    }
                    if ui.small_button("SAVE").clicked()
                        && let Some(dest) = rfd::FileDialog::new()
                            .set_file_name("bot-panel-output.txt")
                            .save_file()
                    {
                        let lines = self.visible_console_lines(bot, true);
                        let txt = lines
                            .iter()
                            .map(|l| format!("[{}] {}", l.timestamp, l.text))
                            .collect::<Vec<_>>()
                            .join("\n");
                        let _ = fs::write(dest, txt);
                    }
                    if ui.small_button("COPY").clicked() {
                        let lines = self.visible_console_lines(bot, true);
                        let txt = lines
                            .iter()
                            .map(|l| format!("[{}] {}", l.timestamp, l.text))
                            .collect::<Vec<_>>()
                            .join("\n");
                        ui.ctx().copy_text(txt);
                    }
                });
            });

            ui.add_space(4.0);
            let lines = self.visible_console_lines(bot, false);
            egui::Frame::new()
                .fill(BG_CANVAS)
                .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                .corner_radius(CornerRadius::same(2))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("bot_console_scroll")
                        .auto_shrink([false, false])
                        .stick_to_bottom(self.output_follow)
                        .show(ui, |ui| {
                            if lines.is_empty() {
                                ui.label(
                                    RichText::new("No output yet.")
                                        .monospace()
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                                return;
                            }
                            for line in &lines {
                                let col = match line.level {
                                    LogLevel::Normal => TEXT_PRIMARY,
                                    LogLevel::Success => ACCENT_OK_TEXT,
                                    LogLevel::Warn => ACCENT_WARN_TEXT,
                                    LogLevel::Error => ACCENT_ERR,
                                    LogLevel::Header => ACCENT_SYS,
                                };
                                ui.label(
                                    RichText::new(format!("[{}] {}", line.timestamp, line.text))
                                        .monospace()
                                        .size(11.5)
                                        .color(col),
                                );
                            }
                        });
                });
        });
    }

    fn visible_console_lines(&self, bot: &BotProfile, unfiltered: bool) -> Vec<OutputLine> {
        let source: Vec<OutputLine> = if bot.target == BotTarget::LocalWindows
            && self.console_mode == ConsoleMode::BotLiveLogs
        {
            self.local_mgr.copy_logs(&bot.id)
        } else {
            self.action_output.iter().cloned().collect()
        };
        if unfiltered {
            return source;
        }
        let q = self.output_search.trim().to_ascii_lowercase();
        source
            .into_iter()
            .filter(|l| !self.output_errors_only || l.level == LogLevel::Error)
            .filter(|l| q.is_empty() || l.text.to_ascii_lowercase().contains(&q))
            .collect()
    }

    // ---- Modals ----

    fn draw_add_modal(&mut self, ctx: &egui::Context) {
        let Some(mut m) = self.add_modal.take() else {
            return;
        };
        let mut keep = true;
        let title = if m.duplicate_source_id.is_some() {
            "Duplicate Bot Setup"
        } else {
            "Add Discord Bot"
        };

        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .default_width(450.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if m.duplicate_source_id.is_none() {
                    ui.horizontal(|ui| {
                        ui.label("Target:");
                        ui.radio_value(&mut m.target, BotTarget::LocalWindows, "Local Windows");
                        ui.radio_value(&mut m.target, BotTarget::RemoteOracle, "Oracle VM (SSH)");
                    });
                }

                ui.label("Bot Name");
                ui.text_edit_singleline(&mut m.name);

                if m.target == BotTarget::LocalWindows {
                    ui.label("Local Windows Folder");
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut m.local_dir);
                        if ui.button("Browse").clicked()
                            && let Some(p) = rfd::FileDialog::new().pick_folder()
                        {
                            m.local_dir = p.to_string_lossy().to_string();
                            if m.name.trim().is_empty()
                                && let Some(n) = p.file_name()
                            {
                                m.name = n.to_string_lossy().to_string();
                            }
                        }
                    });
                    ui.label("Runtime");
                    egui::ComboBox::from_id_salt("add_bot_rt")
                        .selected_text(m.runtime.label())
                        .show_ui(ui, |ui| {
                            for rt in LocalRuntime::ALL {
                                ui.selectable_value(&mut m.runtime, *rt, rt.label());
                            }
                        });
                }

                ui.label("GitHub Repository URL (optional)");
                ui.text_edit_singleline(&mut m.repo);

                ui.label("Entry File (optional, e.g. dist/index.js)");
                ui.text_edit_singleline(&mut m.entry_file);

                if let Some(err) = &m.error {
                    ui.label(RichText::new(err).color(ACCENT_ERR));
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Create").clicked() {
                        let res = if let Some(src_id) = &m.duplicate_source_id {
                            self.store.duplicate(
                                src_id,
                                &m.name,
                                Some(&m.repo),
                                Some(&m.entry_file),
                            )
                        } else {
                            match m.target {
                                BotTarget::LocalWindows => self.store.add_local(
                                    &m.name,
                                    &m.local_dir,
                                    &m.repo,
                                    m.runtime,
                                    "",
                                    "",
                                    "",
                                    "",
                                ),
                                BotTarget::RemoteOracle => {
                                    self.store.add_remote(&m.name, &m.repo, &m.entry_file)
                                }
                            }
                        };
                        match res {
                            Ok(_) => {
                                self.save_store();
                                self.push_action_line(
                                    format!("✔ Added bot profile '{}'", m.name.trim()),
                                    LogLevel::Success,
                                );
                                keep = false;
                            }
                            Err(e) => m.error = Some(e.to_string()),
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            });

        if keep {
            self.add_modal = Some(m);
        }
    }

    fn draw_remove_modal(&mut self, ctx: &egui::Context) {
        let Some(mut m) = self.remove_modal.take() else {
            return;
        };
        let mut keep = true;

        egui::Window::new("Remove Bot")
            .collapsible(false)
            .resizable(false)
            .default_width(470.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!("{} · {}", m.bot_name, m.folder_display))
                        .monospace()
                        .size(11.5)
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(6.0);
                ui.radio_value(
                    &mut m.mode,
                    RemoveMode::ProfileOnly,
                    "Saved profile only (keep running process and files)",
                );
                if m.target == BotTarget::RemoteOracle {
                    ui.radio_value(
                        &mut m.mode,
                        RemoveMode::ProfileAndProcess,
                        "Profile + remove PM2 process (keep server files)",
                    );
                    ui.radio_value(
                        &mut m.mode,
                        RemoveMode::ProfileProcessAndFiles,
                        "Profile + PM2 process + permanently delete server bot folder",
                    );
                }

                if m.mode == RemoveMode::ProfileProcessAndFiles {
                    ui.label(
                        RichText::new(
                            "Permanently deletes the entire remote bot folder including .env, databases, and backups.",
                        )
                        .color(ACCENT_ERR),
                    );
                    ui.checkbox(
                        &mut m.confirm_delete_files,
                        "I understand all files in this bot folder will be deleted.",
                    );
                }

                ui.add_space(6.0);
                ui.label(format!(
                    "Type '{}' to confirm removal:",
                    m.confirm_expected
                ));
                ui.text_edit_singleline(&mut m.typed_confirm);

                if let Some(err) = &m.error {
                    ui.label(RichText::new(err).color(ACCENT_ERR));
                }

                let ready = !self.action_busy
                    && m.typed_confirm == m.confirm_expected
                    && (m.mode != RemoveMode::ProfileProcessAndFiles || m.confirm_delete_files);

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let del_btn = egui::Button::new(
                        RichText::new("Remove Bot").color(Color32::WHITE),
                    )
                    .fill(ACCENT_STOP);
                    if ui.add_enabled(ready, del_btn).clicked() {
                        let current_rev = self
                            .store
                            .removal_revision(&m.bot_id)
                            .unwrap_or_default();
                        if current_rev != m.revision {
                            m.error = Some(
                                "Settings changed since this dialog opened. Close and reopen."
                                    .to_string(),
                            );
                        } else if m.mode == RemoveMode::ProfileOnly
                            || m.target == BotTarget::LocalWindows
                        {
                            let _ = self.local_mgr.stop(&m.bot_id);
                            match self.store.remove_profile(&m.bot_id) {
                                Ok(()) => {
                                    self.save_store();
                                    self.push_action_line(
                                        format!("✔ Removed profile '{}'", m.bot_name),
                                        LogLevel::Success,
                                    );
                                    keep = false;
                                }
                                Err(e) => m.error = Some(e.to_string()),
                            }
                        } else if let Some(bot) =
                            self.store.bots.iter().find(|b| b.id == m.bot_id).cloned()
                        {
                            let other_dirs: Vec<String> = self
                                .store
                                .bots
                                .iter()
                                .filter(|b| {
                                    b.target == BotTarget::RemoteOracle && b.id != m.bot_id
                                })
                                .map(|b| b.dir.clone())
                                .collect();
                            match build_removal_script(
                                &bot,
                                &other_dirs,
                                m.mode == RemoveMode::ProfileProcessAndFiles,
                            ) {
                                Ok(script) => {
                                    self.action_busy = true;
                                    self.activity_state = ActivityState::Running;
                                    self.activity_label = format!("Remove {}", bot.name);
                                    self.activity_started = Some(Instant::now());
                                    let server = self.store.server.clone();
                                    let tx = self.bg_tx.clone();
                                    let bid = bot.id.clone();
                                    thread::spawn(move || {
                                        let masks = server.mask_values();
                                        let res = run_ssh_capture(
                                            &server,
                                            &script,
                                            Duration::from_secs(90),
                                            &masks,
                                        )
                                        .and_then(|(code, out)| {
                                            if code == 0 {
                                                Ok(out)
                                            } else {
                                                anyhow::bail!(
                                                    "Remote cleanup failed (exit {code}): {out}"
                                                )
                                            }
                                        })
                                        .map_err(|e| e.to_string());
                                        let _ = tx.send(BgEvent::RemoveCompleted {
                                            bot_id: bid,
                                            res,
                                        });
                                    });
                                }
                                Err(e) => m.error = Some(e.to_string()),
                            }
                        }
                    }
                    if ui.add_enabled(!self.action_busy, egui::Button::new("Cancel")).clicked() {
                        keep = false;
                    }
                });
            });

        if keep {
            self.remove_modal = Some(m);
        }
    }

    fn draw_import_modal(&mut self, ctx: &egui::Context) {
        if !self.import_modal {
            return;
        }
        let mut keep = true;
        egui::Window::new("Import Discord Bots")
            .collapsible(false)
            .resizable(false)
            .default_width(440.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Import existing local Discord bots or Oracle VM profiles:")
                        .color(TEXT_SECONDARY),
                );
                ui.add_space(8.0);

                if ui
                    .add_sized(
                        [ui.available_width(), 30.0],
                        egui::Button::new("Import Local Bots from Project Library"),
                    )
                    .clicked()
                {
                    let root = self
                        .library_root
                        .clone()
                        .unwrap_or_else(default_projects_root);
                    let manifest = root.join(LIBRARY_MANIFEST_FILE);
                    match self.store.import_from_library_manifest(&manifest, &root) {
                        Ok(n) => {
                            self.save_store();
                            self.push_action_line(
                                format!("✔ Imported {n} local Discord bot(s) from library.json"),
                                LogLevel::Success,
                            );
                            keep = false;
                        }
                        Err(e) => {
                            self.push_action_line(format!("✖ Import failed: {e}"), LogLevel::Error);
                        }
                    }
                }

                ui.add_space(4.0);
                if ui
                    .add_sized(
                        [ui.available_width(), 30.0],
                        egui::Button::new("Import from Oracle Bot Control Panel config.json..."),
                    )
                    .clicked()
                    && let Some(picked) = rfd::FileDialog::new()
                        .add_filter("JSON", &["json"])
                        .pick_file()
                {
                    match self.store.import_from_oracle_config(&picked) {
                        Ok(n) => {
                            self.save_store();
                            self.push_action_line(
                                format!(
                                    "✔ Imported {n} Oracle VM bot profile(s) from {}",
                                    picked.display()
                                ),
                                LogLevel::Success,
                            );
                            keep = false;
                        }
                        Err(e) => {
                            self.push_action_line(format!("✖ Import failed: {e}"), LogLevel::Error);
                        }
                    }
                }

                ui.add_space(8.0);
                if ui.button("Close").clicked() {
                    keep = false;
                }
            });
        self.import_modal = keep;
    }

    fn draw_explorer_modal(&mut self, ctx: &egui::Context) {
        let Some(mut m) = self.explorer_modal.take() else {
            return;
        };
        let mut keep = true;
        let title = match m.kind {
            ExplorerDialogKind::Mkdir => "New Folder",
            ExplorerDialogKind::NewFile => "New File",
            ExplorerDialogKind::Rename => "Rename / Move",
            ExplorerDialogKind::Delete => "Delete Item",
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                if m.kind == ExplorerDialogKind::Delete {
                    ui.label(
                        RichText::new(format!("Permanently delete '{}'?", m.target_path))
                            .color(ACCENT_ERR),
                    );
                } else {
                    ui.label(
                        RichText::new(&m.target_path)
                            .monospace()
                            .size(11.0)
                            .color(TEXT_MUTED),
                    );
                    ui.text_edit_singleline(&mut m.input);
                }
                if let Some(err) = &m.error {
                    ui.label(RichText::new(err).color(ACCENT_ERR));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Confirm").clicked()
                        && let Some(bot) = self.store.active_bot().cloned()
                    {
                        let target = bot.target;
                        let server = self.store.server.clone();
                        let tx = self.bg_tx.clone();
                        let kind = m.kind;
                        let base = m.target_path.clone();
                        let input = m.input.trim().to_string();
                        if kind != ExplorerDialogKind::Delete && input.is_empty() {
                            m.error = Some("Enter a name.".to_string());
                        } else {
                            self.exp_busy = true;
                            keep = false;
                            let cur_dir = self.exp_path.clone();
                            thread::spawn(move || {
                                let res = match kind {
                                    ExplorerDialogKind::Mkdir => {
                                        let dest = explorer::join_path(target, &base, &input);
                                        explorer::create_dir(&server, &bot, &dest)
                                            .map(|p| format!("Created folder {p}"))
                                    }
                                    ExplorerDialogKind::NewFile => {
                                        let dest = explorer::join_path(target, &base, &input);
                                        explorer::write_file(&server, &bot, &dest, "")
                                            .map(|(p, _)| format!("Created file {p}"))
                                    }
                                    ExplorerDialogKind::Rename => {
                                        let dest = if input.starts_with('/')
                                            || input.contains(":\\")
                                            || input.starts_with("~/")
                                        {
                                            input
                                        } else {
                                            explorer::join_path(target, &cur_dir, &input)
                                        };
                                        explorer::rename_path(&server, &bot, &base, &dest)
                                            .map(|p| format!("Renamed to {p}"))
                                    }
                                    ExplorerDialogKind::Delete => {
                                        explorer::delete_path(&server, &bot, &base)
                                            .map(|()| format!("Deleted {base}"))
                                    }
                                }
                                .map_err(|e| e.to_string());
                                let _ = tx.send(BgEvent::ExplorerMutated(res));
                            });
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            });

        if keep {
            self.explorer_modal = Some(m);
        }
    }

    fn draw_confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(m) = self.confirm_modal.take() else {
            return;
        };
        let mut keep = true;
        egui::Window::new(&m.title)
            .collapsible(false)
            .resizable(false)
            .default_width(420.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(RichText::new(&m.description).color(TEXT_SECONDARY));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let ok_btn = egui::Button::new(RichText::new("Confirm").color(Color32::WHITE))
                        .fill(ACCENT_STOP);
                    if ui.add(ok_btn).clicked() {
                        let act = m.action.clone();
                        let title = m.title.clone();
                        keep = false;
                        self.trigger_action(&act, &title);
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
            });
        if keep {
            self.confirm_modal = Some(m);
        }
    }
}

/// Standalone `eframe::App` wrapper for running Local Bot Control Panel on its own.
pub struct StandaloneBotPanelApp {
    panel: BotPanelState,
    confirm_close: bool,
    allow_close: bool,
}

impl StandaloneBotPanelApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        config_path: PathBuf,
        library_root: Option<PathBuf>,
    ) -> Self {
        theme::apply_theme(&cc.egui_ctx);
        Self {
            panel: BotPanelState::new(config_path, library_root),
            confirm_close: false,
            allow_close: false,
        }
    }
}

impl eframe::App for StandaloneBotPanelApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.panel.poll(ctx);

        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            if self.panel.running_local_count() > 0 {
                self.confirm_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("standalone_bot_top")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("LOCAL BOT CONTROL PANEL")
                            .strong()
                            .size(13.5)
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new("// WINDOWS LOCAL + ORACLE SSH")
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
                });
            });

        egui::Panel::bottom("standalone_bot_bottom")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(14, 5)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let running = self.panel.running_local_count();
                    ui.label(
                        RichText::new(format!("● {running} local bot(s) running"))
                            .size(11.0)
                            .color(if running > 0 {
                                ACCENT_OK_TEXT
                            } else {
                                TEXT_MUTED
                            }),
                    );
                    ui.label(RichText::new(" | ").color(BORDER_CONTROL));
                    ui.label(
                        RichText::new(format!("{} saved bot(s)", self.panel.store.bots.len()))
                            .size(11.0)
                            .color(TEXT_SECONDARY),
                    );
                });
            });

        let ctx = ui.ctx().clone();
        self.panel.show_embedded(ui, &ctx);

        if self.confirm_close {
            egui::Window::new("Local Bots Still Running")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(&ctx, |ui| {
                    ui.label(format!(
                        "{} local bot(s) are still running.",
                        self.panel.running_local_count()
                    ));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let btn = egui::Button::new(
                            RichText::new("Stop All & Quit").color(Color32::WHITE),
                        )
                        .fill(ACCENT_STOP);
                        if ui.add(btn).clicked() {
                            self.panel.stop_all_local();
                            self.confirm_close = false;
                            self.allow_close = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_close = false;
                        }
                    });
                });
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.panel.stop_all_local();
    }
}

pub fn make_search_id() -> Id {
    Id::unique("bot_panel_search")
}
