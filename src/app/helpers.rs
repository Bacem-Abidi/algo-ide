//! Small shared UI helpers.

use egui::{vec2, Color32, Rect, RichText, Stroke};

use crate::theme;

pub(super) fn chrome_frame() -> egui::Frame {
    egui::Frame::none().fill(theme::CHROME_BG)
}

pub(super) fn bottom_border(ui: &egui::Ui, rect: Rect) {
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0_f32, theme::BORDER),
    );
}

pub(super) fn menu_style(ui: &mut egui::Ui) {
    ui.set_min_width(230.0);
    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    ui.visuals_mut().widgets.hovered.weak_bg_fill = theme::ACCENT;
}

/// Menu entry with a right-aligned shortcut; closes the menu when clicked.
pub(super) fn menu_item(ui: &mut egui::Ui, label: &str, shortcut: &str) -> bool {
    let clicked = ui
        .add(egui::Button::new(label).shortcut_text(shortcut))
        .clicked();
    if clicked {
        ui.close_menu();
    }
    clicked
}

pub(super) fn sidebar_title(ui: &mut egui::Ui, title: &str, actions: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 35.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            ui.set_min_height(35.0);
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.add_space(8.0);
            actions(ui);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add_space(20.0);
                ui.label(RichText::new(title).size(11.0).color(theme::FG_MUTED));
            });
        },
    );
}

pub(super) fn placeholder_view(ui: &mut egui::Ui, title: &str) {
    sidebar_title(ui, title, |_| {});
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(20.0);
        ui.label(RichText::new("Bientôt disponible").weak().italics());
    });
}
