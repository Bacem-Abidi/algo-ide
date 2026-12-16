//! Menu bar and status bar.

use egui::{vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke};

use super::helpers::*;
use super::{App, BottomTab};
use crate::project::folder_name;
use crate::theme;

impl App {
    // ---------- Menu bar ----------

    pub(super) fn draw_menu_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("menu_bar")
            .exact_height(34.0)
            .frame(chrome_frame().inner_margin(egui::Margin::symmetric(8.0, 0.0)))
            .show(ctx, |ui| {
                let bar = ui.max_rect();
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    // Menu titles are flat until hovered.
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;

                    ui.menu_button("Fichier", |ui| {
                        menu_style(ui);
                        if menu_item(ui, "Nouveau fichier", "Ctrl+N") {
                            self.new_tab();
                        }
                        if menu_item(ui, "Ouvrir un dossier…", "Ctrl+Maj+O") {
                            self.open_folder_dialog();
                        }
                        if menu_item(ui, "Ouvrir un fichier…", "Ctrl+O") {
                            self.open_file_dialog();
                        }
                        if menu_item(ui, "Enregistrer", "Ctrl+S") {
                            self.save_current();
                        }
                        if menu_item(ui, "Enregistrer sous…", "") {
                            self.save_current_as();
                        }
                        ui.separator();
                        if menu_item(ui, "Fermer l'onglet", "Ctrl+W") {
                            self.request_close(self.active);
                        }
                        if menu_item(ui, "Quitter", "Ctrl+Q") {
                            self.request_quit(ctx);
                        }
                    });
                    ui.menu_button("Exécuter", |ui| {
                        menu_style(ui);
                        if menu_item(ui, "Exécuter", "F5 / Ctrl+R") {
                            self.run_current();
                        }
                    });
                    ui.menu_button("Affichage", |ui| {
                        menu_style(ui);
                        if menu_item(ui, "Barre latérale", "Ctrl+B") {
                            self.show_sidebar = !self.show_sidebar;
                        }
                        if menu_item(ui, "Panneau", "Ctrl+J") {
                            self.show_panel = !self.show_panel;
                        }
                        ui.separator();
                        for (label, tab) in [
                            ("Sortie", BottomTab::Output),
                            ("Terminal", BottomTab::Terminal),
                            ("Problèmes", BottomTab::Problems),
                        ] {
                            if menu_item(ui, label, "") {
                                self.show_tab(tab);
                            }
                        }
                    });
                });

                // Centred "command center" showing the project name.
                let width = (bar.width() * 0.34).min(480.0);
                let center = Rect::from_center_size(bar.center(), vec2(width, 22.0));
                ui.painter().rect(
                    center,
                    6.0,
                    theme::EDITOR_BG,
                    Stroke::new(1.0_f32, theme::SELECTED_BG),
                );
                ui.painter().text(
                    center.center(),
                    Align2::CENTER_CENTER,
                    format!("{} — AT# IDE", folder_name(&self.project_root)),
                    FontId::proportional(12.0),
                    theme::FG_MUTED,
                );
                bottom_border(ui, bar);
            });
    }

    // ---------- Status bar ----------

    pub(super) fn draw_status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(23.0)
            .frame(chrome_frame())
            .show(ctx, |ui| {
                let bar = ui.max_rect();
                ui.painter().hline(
                    bar.x_range(),
                    bar.top(),
                    Stroke::new(1.0_f32, theme::BORDER),
                );
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;

                    let (badge, _) =
                        ui.allocate_exact_size(vec2(44.0, bar.height()), Sense::hover());
                    ui.painter().rect_filled(badge, 0.0, theme::ACCENT);
                    ui.painter().text(
                        badge.center(),
                        Align2::CENTER_CENTER,
                        "AT#",
                        FontId::proportional(12.0),
                        theme::FG_BRIGHT,
                    );

                    let color = if self.tabs[self.active]
                        .run
                        .as_ref()
                        .is_some_and(|r| r.failed())
                    {
                        theme::ERROR_RED
                    } else {
                        theme::FG
                    };
                    ui.label(RichText::new(&self.status).color(color).small());

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(10.0);
                        let (line, col) = self.cursor;
                        for text in [
                            "v1.0.0".to_string(),
                            "Algo".to_string(),
                            "UTF-8".to_string(),
                            format!("Li {line}, Col {col}"),
                        ] {
                            ui.label(RichText::new(text).color(theme::FG_MUTED).small());
                        }
                    });
                });
            });
    }
}
