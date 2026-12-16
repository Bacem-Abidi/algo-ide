//! Small custom widgets. Icons are painted so they don't depend on emoji fonts.
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Response, Sense, Shape, Stroke, Ui};

use crate::theme;

#[derive(Debug, Clone, Copy)]
pub enum Icon {
    Files,
    Search,
    Settings,
    Play,
    Close,
    Plus,
    Refresh,
    Trash,
    Stop,
    File,
    Folder,
    ChevronDown,
    ChevronRight,
}

/// Paint `icon` centred in `rect` (a square works best).
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let p = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    let stroke = Stroke::new((s / 14.0).max(1.2), color);
    let line = |pts: Vec<egui::Pos2>| {
        painter.add(Shape::line(pts, stroke));
    };

    match icon {
        Icon::Files => {
            line(vec![
                p(-0.15, -0.45),
                p(0.2, -0.45),
                p(0.4, -0.25),
                p(0.4, 0.2),
                p(-0.15, 0.2),
                p(-0.15, -0.45),
            ]);
            line(vec![
                p(-0.15, -0.22),
                p(-0.4, -0.22),
                p(-0.4, 0.45),
                p(0.17, 0.45),
                p(0.17, 0.2),
            ]);
        }
        Icon::Search => {
            painter.circle_stroke(p(0.1, -0.1), 0.3 * s, stroke);
            line(vec![p(-0.12, 0.12), p(-0.42, 0.42)]);
        }
        Icon::Settings => {
            painter.circle_stroke(c, 0.3 * s, stroke);
            painter.circle_stroke(c, 0.11 * s, stroke);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                let d = vec2(a.cos(), a.sin()) * s;
                line(vec![c + d * 0.31, c + d * 0.45]);
            }
        }
        Icon::Play => {
            painter.add(Shape::convex_polygon(
                vec![p(-0.25, -0.38), p(0.4, 0.0), p(-0.25, 0.38)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Close => {
            line(vec![p(-0.25, -0.25), p(0.25, 0.25)]);
            line(vec![p(-0.25, 0.25), p(0.25, -0.25)]);
        }
        Icon::Plus => {
            line(vec![p(-0.35, 0.0), p(0.35, 0.0)]);
            line(vec![p(0.0, -0.35), p(0.0, 0.35)]);
        }
        Icon::Refresh => {
            let arc: Vec<_> = (0..=20)
                .map(|k| {
                    let a = 0.3 + k as f32 / 20.0 * 5.2;
                    c + vec2(a.cos(), a.sin()) * 0.32 * s
                })
                .collect();
            line(arc);
            line(vec![p(0.34, -0.38), p(0.32, -0.12), p(0.08, -0.16)]);
        }
        Icon::Trash => {
            line(vec![p(-0.38, -0.25), p(0.38, -0.25)]);
            line(vec![
                p(-0.12, -0.25),
                p(-0.12, -0.4),
                p(0.12, -0.4),
                p(0.12, -0.25),
            ]);
            line(vec![
                p(-0.27, -0.25),
                p(-0.22, 0.4),
                p(0.22, 0.4),
                p(0.27, -0.25),
            ]);
        }
        Icon::Stop => {
            painter.rect_stroke(Rect::from_center_size(c, vec2(s, s) * 0.56), 1.5, stroke);
        }
        Icon::File => {
            line(vec![
                p(-0.3, -0.42),
                p(0.08, -0.42),
                p(0.3, -0.2),
                p(0.3, 0.42),
                p(-0.3, 0.42),
                p(-0.3, -0.42),
            ]);
            line(vec![p(-0.14, 0.02), p(0.14, 0.02)]);
            line(vec![p(-0.14, 0.2), p(0.14, 0.2)]);
        }
        Icon::Folder => line(vec![
            p(-0.42, -0.3),
            p(-0.15, -0.3),
            p(-0.05, -0.18),
            p(0.42, -0.18),
            p(0.42, 0.34),
            p(-0.42, 0.34),
            p(-0.42, -0.3),
        ]),
        Icon::ChevronDown => line(vec![p(-0.28, -0.12), p(0.0, 0.16), p(0.28, -0.12)]),
        Icon::ChevronRight => line(vec![p(-0.12, -0.28), p(0.16, 0.0), p(-0.12, 0.28)]),
    }
}

/// Flat square button that only shows a background on hover.
pub fn icon_button(ui: &mut Ui, icon: Icon, color: Color32, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, theme::SELECTED_BG);
    }
    paint_icon(ui.painter(), rect.shrink(5.0), icon, color);
    resp.on_hover_text(tooltip)
}

/// Full-width list row (explorer entries, section headers).
pub fn list_row(
    ui: &mut Ui,
    indent: f32,
    icon: Icon,
    icon_color: Color32,
    label: &str,
    selected: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if selected {
        painter.rect_filled(rect, 0.0, theme::SELECTED_BG);
    } else if resp.hovered() {
        painter.rect_filled(rect, 0.0, theme::HOVER_BG);
    }
    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + indent + 7.0, rect.center().y),
        vec2(14.0, 14.0),
    );
    paint_icon(&painter, icon_rect, icon, icon_color);
    painter.text(
        pos2(icon_rect.right() + 6.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        if selected {
            theme::FG_BRIGHT
        } else {
            theme::FG
        },
    );
    resp
}

/// Uppercase panel tab with an underline when active, plus an optional badge dot.
pub fn panel_tab(ui: &mut Ui, label: &str, active: bool, alert: bool) -> Response {
    let font = FontId::proportional(11.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_uppercase(), font, Color32::PLACEHOLDER);
    let extra = if alert { 12.0 } else { 0.0 };
    let (rect, resp) =
        ui.allocate_exact_size(vec2(galley.size().x + extra + 20.0, 32.0), Sense::click());
    let color = if active || resp.hovered() {
        theme::FG_BRIGHT
    } else {
        theme::FG_MUTED
    };
    let text_pos = pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0);
    let text_right = text_pos.x + galley.size().x;
    ui.painter().galley(text_pos, galley, color);
    if alert {
        ui.painter().circle_filled(
            pos2(text_right + 8.0, rect.center().y),
            3.5,
            theme::ERROR_RED,
        );
    }
    if active {
        ui.painter().hline(
            rect.left() + 10.0..=rect.right() - 10.0,
            rect.bottom() - 2.0,
            Stroke::new(1.5_f32, theme::ACCENT),
        );
    }
    resp
}
