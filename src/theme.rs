//! VS Code "Dark Modern" palette and global egui style.
use egui::{Color32, FontFamily, FontId, Rounding, Stroke, TextStyle};

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

// Surfaces
pub const CHROME_BG: Color32 = rgb(24, 24, 24); // title, activity, sidebar, panel, status
pub const EDITOR_BG: Color32 = rgb(31, 31, 31);
pub const WIDGET_BG: Color32 = rgb(49, 49, 49);
pub const HOVER_BG: Color32 = rgb(42, 45, 46);
pub const SELECTED_BG: Color32 = rgb(55, 55, 61);
pub const BORDER: Color32 = rgb(43, 43, 43);
pub const SELECTION: Color32 = rgb(38, 79, 120);
pub const CURRENT_LINE_BG: Color32 = rgb(40, 40, 40);

// Text and accents
pub const FG: Color32 = rgb(204, 204, 204);
pub const FG_BRIGHT: Color32 = rgb(255, 255, 255);
pub const FG_MUTED: Color32 = rgb(157, 157, 157);
pub const ACCENT: Color32 = rgb(0, 120, 212);
pub const GUTTER_FG: Color32 = rgb(110, 118, 129);
pub const FILE_ICON: Color32 = rgb(117, 190, 255);

pub const TERMINAL_FG: Color32 = rgb(204, 204, 204);
pub const ERROR_RED: Color32 = rgb(248, 81, 73);
pub const SUCCESS_GREEN: Color32 = rgb(115, 201, 145);

// Syntax (VS Code Dark+ palette)
pub const SYN_KEYWORD: Color32 = rgb(197, 134, 192);
pub const SYN_TYPE: Color32 = rgb(86, 156, 214);
pub const SYN_BUILTIN: Color32 = rgb(220, 220, 170);
pub const SYN_STRING: Color32 = rgb(206, 145, 120);
pub const SYN_NUMBER: Color32 = rgb(181, 206, 168);
pub const SYN_COMMENT: Color32 = rgb(106, 153, 85);
pub const SYN_OPERATOR: Color32 = rgb(212, 212, 212);
pub const SYN_PUNCT: Color32 = rgb(150, 150, 150);
pub const SYN_PLAIN: Color32 = rgb(212, 212, 212);

pub const CODE_SIZE: f32 = 14.0;

/// Apply the global style once at startup.
pub fn apply(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();

    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(18.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(13.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(11.5, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(13.5, FontFamily::Monospace),
        ),
    ]
    .into();

    style.spacing.item_spacing = egui::vec2(8.0, 4.0);
    style.spacing.button_padding = egui::vec2(10.0, 4.0);
    style.spacing.menu_margin = egui::Margin::same(6.0);
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    style.interaction.selectable_labels = false;

    let v = &mut style.visuals;
    v.panel_fill = CHROME_BG;
    v.window_fill = CHROME_BG;
    v.window_stroke = Stroke::new(1.0_f32, rgb(69, 69, 69));
    v.window_rounding = Rounding::same(8.0);
    v.menu_rounding = Rounding::same(6.0);
    v.extreme_bg_color = WIDGET_BG; // text field background
    v.selection.bg_fill = rgb(38, 79, 120);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT);

    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, FG);
    for (w, fill) in [
        (&mut v.widgets.inactive, WIDGET_BG),
        (&mut v.widgets.hovered, SELECTED_BG),
        (&mut v.widgets.active, SELECTED_BG),
        (&mut v.widgets.open, SELECTED_BG),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::NONE;
        w.fg_stroke = Stroke::new(1.0_f32, FG);
        w.rounding = Rounding::same(4.0);
        w.expansion = 0.0;
    }

    ctx.set_style(style);
    install_fonts(ctx);
}

/// egui's bundled monospace font lacks box-drawing characters and symbols such
/// as ✗, which ariadne's reports use. DejaVu Sans Mono has the same advance
/// width, so it can fill in the missing glyphs without breaking alignment.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "dejavu-mono".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/DejaVuSansMono.ttf")),
    );
    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        mono.insert(1.min(mono.len()), "dejavu-mono".to_owned());
    }
    ctx.set_fonts(fonts);
}

/// Basic ANSI color table for the terminal.
pub fn ansi_color(code: u8, bright: bool) -> Color32 {
    let base = match code {
        0 => rgb(0, 0, 0),
        1 => rgb(205, 49, 49),
        2 => rgb(13, 188, 121),
        3 => rgb(229, 229, 16),
        4 => rgb(36, 114, 200),
        5 => rgb(188, 63, 188),
        6 => rgb(17, 168, 205),
        7 => rgb(229, 229, 229),
        _ => rgb(212, 212, 212),
    };
    if bright {
        rgb(
            base.r().saturating_add(60),
            base.g().saturating_add(60),
            base.b().saturating_add(60),
        )
    } else {
        base
    }
}
