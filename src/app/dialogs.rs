//! Modal dialogs.

use egui::{pos2, vec2, Align2, Color32, Key, RichText, Sense};

use super::App;
use crate::tab::{summarize_names, unsaved_names};
use crate::theme;

impl App {
    // ---------- Close confirmation ----------

    pub(super) fn draw_close_dialog(&mut self, ctx: &egui::Context) {
        let Some(id) = self.confirm_close else { return };
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            self.confirm_close = None;
            return;
        };
        let name = self.tabs[idx].name();

        modal_shade(ctx);

        egui::Window::new("close_confirm")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("Enregistrer les modifications de {name} ?")).size(15.0),
                );
                ui.label(RichText::new("Elles seront perdues sinon.").color(theme::FG_MUTED));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let save =
                        egui::Button::new(RichText::new("Enregistrer").color(theme::FG_BRIGHT))
                            .fill(theme::ACCENT);
                    if ui.add(save).clicked() {
                        self.confirm_close = None;
                        self.active = idx;
                        self.save_current();
                        // Stays open if saving failed or was cancelled.
                        if !self.tabs[idx].modified {
                            self.close_tab(idx);
                        }
                    }
                    if ui.button("Ne pas enregistrer").clicked() {
                        self.confirm_close = None;
                        self.close_tab(idx);
                    }
                    if ui.button("Annuler").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        self.confirm_close = None;
                    }
                });
                ui.add_space(4.0);
            });
    }

    // ---------- Quit confirmation ----------

    pub(super) fn draw_quit_dialog(&mut self, ctx: &egui::Context) {
        if !self.confirm_quit {
            return;
        }
        let names = unsaved_names(&self.tabs);
        if names.is_empty() {
            self.confirm_quit = false; // everything was saved in the meantime
            return;
        }
        modal_shade(ctx);

        let title = match names.as_slice() {
            [one] => format!("Enregistrer les modifications de {one} avant de quitter ?"),
            _ => format!(
                "Enregistrer les modifications de {} fichiers avant de quitter ?",
                names.len()
            ),
        };
        egui::Window::new("quit_confirm")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(title).size(15.0));
                if names.len() > 1 {
                    ui.label(RichText::new(summarize_names(&names, 4)).color(theme::FG));
                }
                ui.label(RichText::new("Elles seront perdues sinon.").color(theme::FG_MUTED));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let label = if names.len() > 1 {
                        "Tout enregistrer"
                    } else {
                        "Enregistrer"
                    };
                    let save = egui::Button::new(RichText::new(label).color(theme::FG_BRIGHT))
                        .fill(theme::ACCENT);
                    if ui.add(save).clicked() {
                        self.confirm_quit = false;
                        // Stay open if a save failed or a "save as" was cancelled.
                        if self.save_all() {
                            self.allow_close = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    if ui.button("Quitter sans enregistrer").clicked() {
                        self.confirm_quit = false;
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui.button("Annuler").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        self.confirm_quit = false;
                    }
                });
                ui.add_space(4.0);
            });
    }
}

/// Dim and block everything behind a dialog.
fn modal_shade(ctx: &egui::Context) {
    egui::Area::new("modal_shade".into())
        .order(egui::Order::Middle)
        .fixed_pos(pos2(0.0, 0.0))
        .show(ctx, |ui| {
            let screen = ui.ctx().screen_rect();
            ui.allocate_response(screen.size(), Sense::click_and_drag());
            ui.painter()
                .rect_filled(screen, 0.0, Color32::from_black_alpha(120));
        });
}
