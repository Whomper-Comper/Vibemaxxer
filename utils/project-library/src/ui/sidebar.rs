//! The project list.

use super::*;

impl LibraryApp {
    pub(super) fn draw_sidebar(&mut self, ui: &mut egui::Ui) {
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
}
