//! Runs a scan in the background.

use super::*;

impl DuplicateCheckerApp {
    pub(super) fn start_scan(&mut self) {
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

    pub(super) fn stop_scan(&mut self) {
        if let Some(scan) = &self.active_scan {
            scan.cancel.store(true, Ordering::Relaxed);
            self.set_banner("Stopping scan...", false);
        }
    }

    pub(super) fn poll_scan(&mut self) {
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
}
