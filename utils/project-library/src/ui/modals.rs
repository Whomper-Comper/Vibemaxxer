//! Dialogs.

use super::*;

impl LibraryApp {
    pub(super) fn open_new_modal(&mut self) {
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

    pub(super) fn open_edit_modal(&mut self, entry: &AppEntry) {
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

    pub(super) fn draw_edit_modal(&mut self, ctx: &egui::Context) {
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

    pub(super) fn draw_settings_modal(&mut self, ctx: &egui::Context) {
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

    pub(super) fn draw_close_confirm_modal(&mut self, ctx: &egui::Context) {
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
