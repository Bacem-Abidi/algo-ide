//! Editor tabs, breadcrumbs and the code view.

use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke};

use super::helpers::*;
use super::App;
use crate::highlighter;
use crate::theme;
use crate::widgets::{self, Icon};

impl App {
    // ---------- Editor ----------

    pub(super) fn draw_editor(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(theme::EDITOR_BG))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                self.draw_editor_tabs(ui);
                self.draw_breadcrumbs(ui);
                self.draw_editor_body(ui);
            });
    }

    pub(super) fn draw_editor_tabs(&mut self, ui: &mut egui::Ui) {
        const HEIGHT: f32 = 35.0;
        let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
        ui.painter().rect_filled(strip, 0.0, theme::CHROME_BG);
        bottom_border(ui, strip);

        // Run button on the right.
        let run = Rect::from_center_size(
            pos2(strip.right() - 22.0, strip.center().y),
            vec2(24.0, 24.0),
        );
        let mut run_ui = ui.new_child(egui::UiBuilder::new().max_rect(run));
        if widgets::icon_button(
            &mut run_ui,
            Icon::Play,
            theme::SUCCESS_GREEN,
            "Exécuter (Ctrl+R)",
        )
        .clicked()
        {
            self.run_current();
        }

        let tabs_rect = Rect::from_min_max(strip.min, pos2(strip.right() - 44.0, strip.bottom()));
        let mut tabs_ui = ui.new_child(egui::UiBuilder::new().max_rect(tabs_rect));
        let mut to_close = None;
        egui::ScrollArea::horizontal()
            .id_salt("editor_tabs")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut tabs_ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (i, tab) in self.tabs.iter().enumerate() {
                        let active = i == self.active;
                        let name = ui.painter().layout_no_wrap(
                            tab.name(),
                            FontId::proportional(13.0),
                            Color32::PLACEHOLDER,
                        );
                        let (rect, resp) = ui.allocate_exact_size(
                            vec2(name.size().x + 66.0, HEIGHT),
                            Sense::click(),
                        );
                        let close = Rect::from_center_size(
                            pos2(rect.right() - 18.0, rect.center().y),
                            vec2(20.0, 20.0),
                        );
                        let close_resp =
                            ui.interact(close, ui.id().with(("close", tab.id)), Sense::click());
                        let hovered = resp.hovered() || close_resp.hovered();

                        let painter = ui.painter();
                        if active {
                            painter.rect_filled(rect, 0.0, theme::EDITOR_BG);
                            painter.hline(
                                rect.x_range(),
                                rect.top() + 1.0,
                                Stroke::new(2.0_f32, theme::ACCENT),
                            );
                        } else {
                            painter.hline(
                                rect.x_range(),
                                rect.bottom() - 0.5,
                                Stroke::new(1.0_f32, theme::BORDER),
                            );
                        }
                        painter.vline(
                            rect.right(),
                            rect.y_range(),
                            Stroke::new(1.0_f32, theme::BORDER),
                        );

                        let icon = Rect::from_center_size(
                            pos2(rect.left() + 17.0, rect.center().y),
                            vec2(14.0, 14.0),
                        );
                        widgets::paint_icon(painter, icon, Icon::File, theme::FILE_ICON);
                        painter.galley(
                            pos2(rect.left() + 30.0, rect.center().y - name.size().y / 2.0),
                            name,
                            if active {
                                theme::FG_BRIGHT
                            } else {
                                theme::FG_MUTED
                            },
                        );

                        // A dot marks unsaved changes; hovering turns it into ×.
                        if close_resp.hovered() {
                            painter.rect_filled(close, 4.0, theme::SELECTED_BG);
                        }
                        if tab.modified && !close_resp.hovered() {
                            painter.circle_filled(close.center(), 4.0, theme::FG);
                        } else if active || hovered {
                            widgets::paint_icon(painter, close.shrink(4.0), Icon::Close, theme::FG);
                        }

                        if close_resp.clicked() || resp.middle_clicked() {
                            to_close = Some(i);
                        } else if resp.clicked() {
                            self.active = i;
                        }
                    }
                });
            });
        if let Some(i) = to_close {
            self.request_close(i);
        }
    }

    pub(super) fn draw_breadcrumbs(&self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
        let tab = &self.tabs[self.active];
        let crumbs = match &tab.path {
            Some(p) => p
                .strip_prefix(&self.project_root)
                .unwrap_or(p)
                .iter()
                .map(|c| c.to_string_lossy())
                .collect::<Vec<_>>()
                .join("  ›  "),
            None => tab.name(),
        };
        ui.painter().with_clip_rect(rect).text(
            pos2(rect.left() + 16.0, rect.center().y),
            Align2::LEFT_CENTER,
            crumbs,
            FontId::proportional(12.0),
            theme::FG_MUTED,
        );
    }

    pub(super) fn draw_editor_body(&mut self, ui: &mut egui::Ui) {
        let tab = &mut self.tabs[self.active];
        // `split` keeps the empty line after a trailing newline.
        let line_count = tab.code.split('\n').count();
        let font = FontId::monospace(theme::CODE_SIZE);

        let mut layouter = |ui: &egui::Ui, text: &str, _wrap_width: f32| {
            // No wrapping: one galley row per source line.
            let job = highlighter::layout_job(ui, text, font.clone(), f32::INFINITY);
            ui.fonts(|f| f.layout_job(job))
        };

        let digits = line_count.to_string().len().max(3);
        let char_width = ui.fonts(|f| f.glyph_width(&font, '0'));
        let gutter_width = digits as f32 * char_width + 32.0;
        let mut cursor = self.cursor;

        egui::ScrollArea::both()
            .id_salt(("editor_scroll", tab.id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(gutter_width);

                    // Reserved so the current-line highlight is drawn behind the text.
                    let highlight = ui.painter().add(egui::Shape::Noop);

                    let rows = (ui.available_height() / ui.fonts(|f| f.row_height(&font))) as usize;
                    let output = egui::TextEdit::multiline(&mut tab.code)
                        .id_salt(("editor", tab.id))
                        .font(font.clone())
                        .code_editor()
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .desired_rows(rows.max(1))
                        .lock_focus(true)
                        .layouter(&mut layouter)
                        .show(ui);
                    if output.response.changed() {
                        tab.modified = true;
                    }

                    if let Some(range) = &output.cursor_range {
                        let c = range.primary.pcursor;
                        cursor = (c.paragraph + 1, c.offset + 1);

                        // When the cursor moves, don't let it hide behind the pinned gutter.
                        if cursor != self.cursor {
                            let mut target = output
                                .galley
                                .pos_from_cursor(&range.primary)
                                .translate(output.galley_pos.to_vec2());
                            target.min.x -= gutter_width;
                            ui.scroll_to_rect(target, None);
                        }
                    }

                    let clip = ui.clip_rect();
                    let top = output.galley_pos.y;
                    if let Some(row) = output.galley.rows.get(cursor.0 - 1) {
                        let line = Rect::from_x_y_ranges(clip.x_range(), row.rect.y_range())
                            .translate(vec2(0.0, top));
                        ui.painter().set(
                            highlight,
                            egui::Shape::rect_filled(line, 0.0, theme::CURRENT_LINE_BG),
                        );
                    }

                    // Gutter: pinned to the left edge while scrolling sideways,
                    // numbers aligned on the editor's own rows.
                    let gutter = Rect::from_min_max(
                        clip.min,
                        pos2(clip.left() + gutter_width - 4.0, clip.bottom()),
                    );
                    ui.painter().rect_filled(gutter, 0.0, theme::EDITOR_BG);
                    for (i, row) in output.galley.rows.iter().enumerate() {
                        let y = top + row.rect.center().y;
                        if y < clip.top() - 20.0 || y > clip.bottom() + 20.0 {
                            continue;
                        }
                        ui.painter().text(
                            pos2(gutter.right() - 12.0, y),
                            Align2::RIGHT_CENTER,
                            i + 1,
                            font.clone(),
                            if i + 1 == cursor.0 {
                                theme::FG
                            } else {
                                theme::GUTTER_FG
                            },
                        );
                    }
                });
            });
        self.cursor = cursor;
    }
}
