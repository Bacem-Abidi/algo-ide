//! Turn text containing ANSI colour codes (as produced by ariadne) into an
//! egui `LayoutJob`, so error reports keep their colours in the output panel.

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId};

use crate::terminal::xterm_256;
use crate::theme;

pub fn layout_job(text: &str, font: FontId, default: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut color = default;
    let mut run = String::new();

    let flush = |job: &mut LayoutJob, run: &mut String, color: Color32| {
        if !run.is_empty() {
            job.append(run, 0.0, TextFormat::simple(font.clone(), color));
            run.clear();
        }
    };

    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            run.push(c);
            continue;
        }
        if chars.peek() != Some(&'[') {
            continue;
        }
        chars.next();
        let mut params = String::new();
        let mut last = '\0';
        for p in chars.by_ref() {
            if ('\u{40}'..='\u{7e}').contains(&p) {
                last = p;
                break;
            }
            params.push(p);
        }
        if last != 'm' {
            continue;
        }
        flush(&mut job, &mut run, color);
        color = apply_sgr(&params, color, default);
    }
    flush(&mut job, &mut run, color);
    job
}

fn apply_sgr(params: &str, mut color: Color32, default: Color32) -> Color32 {
    let mut it = params.split(';').map(|p| p.parse::<u16>().unwrap_or(0));
    if params.is_empty() {
        return default;
    }
    while let Some(n) = it.next() {
        match n {
            0 | 39 => color = default,
            30..=37 => color = theme::ansi_color((n - 30) as u8, false),
            90..=97 => color = theme::ansi_color((n - 90) as u8, true),
            38 => match it.next() {
                Some(5) => {
                    if let Some(i) = it.next() {
                        color = xterm_256(i as u8);
                    }
                }
                Some(2) => {
                    let (r, g, b) = (it.next(), it.next(), it.next());
                    if let (Some(r), Some(g), Some(b)) = (r, g, b) {
                        color = Color32::from_rgb(r as u8, g as u8, b as u8);
                    }
                }
                _ => {}
            },
            48 => match it.next() {
                Some(5) => {
                    it.next();
                }
                Some(2) => {
                    it.nth(2);
                }
                _ => {}
            },
            _ => {}
        }
    }
    color
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_and_strips_escapes() {
        let job = layout_job(
            "a\x1b[31mb\x1b[0mc\x1b[38;5;246md",
            FontId::monospace(12.0),
            Color32::WHITE,
        );
        assert_eq!(job.text, "abcd");
        assert_eq!(job.sections.len(), 4);
        assert_eq!(job.sections[1].format.color, theme::ansi_color(1, false));
        assert_eq!(job.sections[2].format.color, Color32::WHITE);
    }
}
