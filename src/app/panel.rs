//! Bottom panel: output, problems and terminal tabs.

use egui::{FontId, Key, RichText};

use super::helpers::*;
use super::{App, BottomTab};
use crate::ansi;
use crate::theme;
use crate::widgets::{self, Icon};

impl App {
    // ---------- Bottom panel ----------

    pub(super) fn draw_bottom_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("bottom_panel")
            .resizable(true)
            .default_height(self.bottom_panel_height)
            .min_height(120.0)
            .max_height(ctx.available_rect().height() * 0.65)
            .frame(chrome_frame().inner_margin(egui::Margin::symmetric(12.0, 0.0)))
            .show(ctx, |ui| {
                // Tab strip
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let failed = self.tabs[self.active]
                        .run
                        .as_ref()
                        .is_some_and(|r| r.failed());

                    for (label, tab, alert) in [
                        ("Problèmes", BottomTab::Problems, failed),
                        ("Sortie", BottomTab::Output, false),
                        ("Terminal", BottomTab::Terminal, false),
                    ] {
                        if widgets::panel_tab(ui, label, self.bottom_tab == tab, alert).clicked() {
                            self.show_tab(tab);
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::icon_button(ui, Icon::Close, theme::FG, "Masquer (Ctrl+J)")
                            .clicked()
                        {
                            self.show_panel = false;
                        }
                        if self.bottom_tab == BottomTab::Output {
                            let running = self.tabs[self.active]
                                .run
                                .as_ref()
                                .is_some_and(|r| r.running());
                            if running
                                && widgets::icon_button(ui, Icon::Stop, theme::ERROR_RED, "Arrêter")
                                    .clicked()
                            {
                                if let Some(r) = self.tabs[self.active].run.as_mut() {
                                    r.stop();
                                }
                            }
                            if widgets::icon_button(ui, Icon::Trash, theme::FG, "Effacer la sortie")
                                .clicked()
                            {
                                self.tabs[self.active].run = None;
                            }
                        }
                        if self.bottom_tab == BottomTab::Terminal {
                            if widgets::icon_button(ui, Icon::Trash, theme::FG, "Effacer").clicked()
                            {
                                self.terminal.clear();
                            }
                            if widgets::icon_button(
                                ui,
                                Icon::Stop,
                                theme::FG,
                                "Interrompre (Ctrl+C)",
                            )
                            .clicked()
                            {
                                self.terminal.send_interrupt();
                            }
                        }
                    });
                });
                ui.add_space(4.0);

                // Content. Fill the panel even when there is little to show, or
                // egui shrinks the panel to fit the content.
                ui.set_min_height(ui.available_height());
                match self.bottom_tab {
                    BottomTab::Output => self.draw_output(ui),
                    BottomTab::Terminal => self.terminal.ui(ui),
                    BottomTab::Problems => self.draw_problems(ui),
                }
            });
    }

    pub(super) fn draw_output(&mut self, ui: &mut egui::Ui) {
        let tab = &mut self.tabs[self.active];
        let Some(run) = tab.run.as_mut() else {
            ui.label(
                RichText::new("Appuyez sur F5 ou Ctrl+R pour exécuter.")
                    .italics()
                    .weak(),
            );
            return;
        };
        let mono = FontId::monospace(14.0);

        egui::ScrollArea::both()
            .id_salt(("output_scroll", tab.id))
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                // Program output can be selected and copied.
                ui.style_mut().interaction.selectable_labels = true;

                // Complete lines, then the unfinished last line (usually the prompt).
                let split = run.stdout.rfind('\n').map_or(0, |i| i + 1);
                let (done, partial) = run.stdout.split_at(split);
                let (done, partial) = (done.to_owned(), partial.to_owned());
                if !done.is_empty() {
                    let text = &done[..done.len() - 1];
                    ui.label(RichText::new(text).font(mono.clone()).color(theme::FG));
                }

                if run.waiting {
                    // The program is blocked in LIRE: type the answer right after the prompt.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if !partial.is_empty() {
                            ui.label(
                                RichText::new(partial.as_str())
                                    .font(mono.clone())
                                    .color(theme::FG),
                            );
                        }
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut run.input)
                                .id_salt(("run_input", tab.id))
                                .font(mono.clone())
                                .text_color(theme::SYN_STRING)
                                .frame(false)
                                .desired_width(f32::INFINITY)
                                .hint_text(
                                    RichText::new("tapez une valeur puis Entrée")
                                        .font(mono.clone()),
                                ),
                        );
                        if std::mem::take(&mut run.focus_input) {
                            resp.request_focus();
                        }
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            run.submit_input();
                        }
                    });
                } else if !partial.is_empty() {
                    ui.label(
                        RichText::new(partial.as_str())
                            .font(mono.clone())
                            .color(theme::FG),
                    );
                }

                if !run.stderr.is_empty() {
                    ui.add_space(4.0);
                    // Reports carry ANSI colours from ariadne.
                    let job = ansi::layout_job(run.stderr.trim_end(), mono.clone(), theme::FG);
                    ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend));
                }
                if run.finished {
                    ui.add_space(6.0);
                    let note = if run.stdout.is_empty() && run.stderr.is_empty() {
                        "(pas de sortie)"
                    } else if run.success {
                        "Programme terminé."
                    } else {
                        ""
                    };
                    if !note.is_empty() {
                        ui.label(RichText::new(note).italics().weak());
                    }
                }
            });
    }

    pub(super) fn draw_problems(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::both()
            .id_salt("problems_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.style_mut().interaction.selectable_labels = true;
                match &self.tabs[self.active].run {
                    Some(r) if r.failed() => {
                        ui.label(
                            RichText::new("Le programme contient des erreurs :")
                                .color(theme::ERROR_RED),
                        );
                        ui.add_space(4.0);
                        let job = ansi::layout_job(
                            r.stderr.trim_end(),
                            FontId::monospace(14.0),
                            theme::FG,
                        );
                        ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend));
                    }
                    Some(r) if r.finished => {
                        ui.label(
                            RichText::new("Aucun problème détecté.").color(theme::SUCCESS_GREEN),
                        );
                    }
                    Some(_) => {
                        ui.label(RichText::new("Exécution en cours…").italics().weak());
                    }
                    None => {
                        ui.label(RichText::new("Aucune exécution.").italics().weak());
                    }
                }
            });
    }
}
