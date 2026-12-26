//! Selecting, deleting and exporting results.

use super::*;

impl DuplicateCheckerApp {
    pub(super) fn apply_keep_rule(&mut self, rule: KeepRule) {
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

    pub(super) fn select_all_tidiness(&mut self) {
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

    pub(super) fn selected_bytes(&self) -> u64 {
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

    pub(super) fn request_delete(&mut self, action: DeleteAction) {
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

    pub(super) fn perform_delete(&mut self, action: DeleteAction) {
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

    pub(super) fn export_json(&mut self) {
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
}
