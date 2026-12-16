//! Activity bar, sidebar and file explorer.

use egui::{vec2, Rect, RichText, Sense};

use super::helpers::*;
use super::{Activity, App};
use crate::project::folder_name;
use crate::theme;
use crate::widgets::{self, Icon};

impl App {
    // ---------- Activity bar ----------

    pub(super) fn draw_activity_bar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("activity_bar")
            .exact_width(48.0)
            .resizable(false)
            .frame(chrome_frame())
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                self.activity_icon(ui, Icon::Files, Activity::Files, "Explorateur");
                self.activity_icon(ui, Icon::Search, Activity::Search, "Recherche");
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    self.activity_icon(ui, Icon::Settings, Activity::Settings, "Paramètres");
                });
            });
    }

    pub(super) fn activity_icon(
        &mut self,
        ui: &mut egui::Ui,
        icon: Icon,
        act: Activity,
        tip: &str,
    ) {
        let (rect, resp) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::click());
        let active = self.show_sidebar && self.activity == act;
        let color = if active || resp.hovered() {
            theme::FG_BRIGHT
        } else {
            theme::GUTTER_FG
        };
        if active {
            let marker = Rect::from_min_size(rect.min, vec2(2.0, rect.height()));
            ui.painter().rect_filled(marker, 0.0, theme::ACCENT);
        }
        widgets::paint_icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), vec2(24.0, 24.0)),
            icon,
            color,
        );
        // Clicking the active view hides the sidebar, as in VS Code.
        if resp.on_hover_text(tip).clicked() {
            self.show_sidebar = !active;
            self.activity = act;
        }
    }

    // ---------- Sidebar ----------

    pub(super) fn draw_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar")
            .resizable(true)
            .default_width(250.0)
            .width_range(170.0..=450.0)
            .frame(chrome_frame())
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                match self.activity {
                    Activity::Files => self.draw_file_explorer(ui),
                    Activity::Search => placeholder_view(ui, "RECHERCHE"),
                    Activity::Settings => placeholder_view(ui, "PARAMÈTRES"),
                }
                // Keep the panel at the width the user chose.
                ui.allocate_space(ui.available_size());
            });
    }

    pub(super) fn draw_file_explorer(&mut self, ui: &mut egui::Ui) {
        sidebar_title(ui, "EXPLORATEUR", |ui| {
            if widgets::icon_button(ui, Icon::Refresh, theme::FG, "Rafraîchir").clicked() {
                self.explorer.refresh();
            }
            if widgets::icon_button(ui, Icon::Files, theme::FG, "Ouvrir un fichier… (Ctrl+O)")
                .clicked()
            {
                self.open_file_dialog();
            }
            if widgets::icon_button(ui, Icon::Plus, theme::FG, "Nouveau fichier (Ctrl+N)").clicked()
            {
                self.new_tab();
            }
            if widgets::icon_button(
                ui,
                Icon::Folder,
                theme::FG,
                "Ouvrir un dossier… (Ctrl+Maj+O)",
            )
            .clicked()
            {
                self.open_folder_dialog();
            }
        });

        let chevron = if self.explorer_open {
            Icon::ChevronDown
        } else {
            Icon::ChevronRight
        };
        let header = folder_name(&self.project_root).to_uppercase();
        let resp = widgets::list_row(ui, 4.0, chevron, theme::FG, &header, false)
            .on_hover_text(self.project_root.display().to_string());
        if resp.clicked() {
            self.explorer_open = !self.explorer_open;
        }
        if !self.explorer_open {
            return;
        }

        let rows = self.explorer.rows().to_vec();
        if rows.is_empty() {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.label(
                    RichText::new("Aucun fichier .algo dans ce dossier")
                        .weak()
                        .italics()
                        .small(),
                );
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                if ui.button("Ouvrir un dossier").clicked() {
                    self.open_folder_dialog();
                }
            });
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("explorer_scroll")
            .show(ui, |ui| {
                for row in rows {
                    let name = row
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    let indent = 16.0 + 12.0 * row.depth as f32;
                    if row.is_dir {
                        let icon = if row.expanded {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronRight
                        };
                        if widgets::list_row(ui, indent, icon, theme::FG, &name, false).clicked() {
                            self.explorer.toggle(&row.path);
                        }
                    } else {
                        let selected = self.tabs[self.active].path.as_ref() == Some(&row.path);
                        // Files line up with the names of sibling folders (past the chevron).
                        let resp = widgets::list_row(
                            ui,
                            indent + 16.0,
                            Icon::File,
                            theme::FILE_ICON,
                            &name,
                            selected,
                        );
                        if resp.clicked() {
                            self.open_in_tab(row.path);
                        }
                    }
                }
            });
    }
}
