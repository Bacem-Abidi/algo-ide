//! Embedded terminal: a PTY running the user's shell, rendered from a vt100
//! screen. Keystrokes go straight to the shell, which does its own echo and
//! line editing (history, completion, Ctrl+R, vim, ...).

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::JoinHandle;

use egui::{pos2, vec2, Color32, Event, EventFilter, FontId, Id, Key, Rect, Sense, Stroke};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};

use crate::theme;

const SCROLLBACK: usize = 5000;
const PADDING: f32 = 10.0;

pub struct Terminal {
    child: Box<dyn Child + Send>,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    rx: Receiver<Vec<u8>>,
    _reader_thread: JoinHandle<()>,

    parser: vt100::Parser,
    cwd: PathBuf,
    size: (u16, u16), // rows, cols
    exited: bool,
    /// Selection in visible cell coordinates (row, col), anchor then head.
    selection: Option<((u16, u16), (u16, u16))>,
    /// Ask for keyboard focus on the next frame.
    focus_next: bool,
}

fn io_err(e: impl ToString) -> std::io::Error {
    std::io::Error::other(e.to_string())
}

impl Terminal {
    pub fn id() -> Id {
        Id::new("terminal_view")
    }

    pub fn spawn(cwd: PathBuf) -> std::io::Result<Self> {
        let (rows, cols) = (24u16, 100u16);
        let pair = native_pty_system()
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(io_err)?;

        let mut cmd = CommandBuilder::new_default_prog();
        cmd.cwd(&cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");

        let child = pair.slave.spawn_command(cmd).map_err(io_err)?;
        drop(pair.slave);

        let mut reader = pair.master.try_clone_reader().map_err(io_err)?;
        let writer = pair.master.take_writer().map_err(io_err)?;

        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        let handle = std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });

        Ok(Self {
            child,
            master: pair.master,
            writer,
            rx,
            _reader_thread: handle,
            parser: vt100::Parser::new(rows, cols, SCROLLBACK),
            cwd,
            size: (rows, cols),
            exited: false,
            selection: None,
            focus_next: false,
        })
    }

    /// Give the terminal keyboard focus on the next frame.
    pub fn request_focus(&mut self) {
        self.focus_next = true;
    }

    pub fn has_focus(ctx: &egui::Context) -> bool {
        ctx.memory(|m| m.has_focus(Self::id()))
    }

    /// Poll the reader channel; call once per frame.
    pub fn poll(&mut self) {
        loop {
            match self.rx.try_recv() {
                Ok(bytes) => self.feed(&bytes),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.exited = true;
                    break;
                }
            }
        }
    }

    fn feed(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
    }

    /// Send raw bytes to the shell.
    pub fn send(&mut self, text: &str) {
        let _ = self.writer.write_all(text.as_bytes());
        let _ = self.writer.flush();
    }

    pub fn send_interrupt(&mut self) {
        self.send("\x03");
    }

    /// Clear the screen and let the shell redraw its prompt.
    pub fn clear(&mut self) {
        self.feed(b"\x1b[2J\x1b[H");
        self.selection = None;
        self.send("\x0c");
    }

    fn resize(&mut self, rows: u16, cols: u16) {
        if (rows, cols) == self.size || rows < 2 || cols < 10 {
            return;
        }
        self.size = (rows, cols);
        self.parser.set_size(rows, cols);
        let _ = self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        });
        self.selection = None;
    }

    // ---------- input ----------

    fn handle_input(&mut self, ctx: &egui::Context) {
        let events = ctx.input(|i| i.events.clone());
        let app_cursor = self.parser.screen().application_cursor();
        let bracketed = self.parser.screen().bracketed_paste();

        for event in events {
            match event {
                Event::Text(t) => {
                    self.reset_view();
                    self.send(&t);
                }
                Event::Paste(t) => {
                    self.reset_view();
                    let t = t.replace("\r\n", "\r").replace('\n', "\r");
                    if bracketed {
                        self.send(&format!("\x1b[200~{t}\x1b[201~"));
                    } else {
                        self.send(&t);
                    }
                }
                // egui turns Ctrl+C / Ctrl+X into Copy / Cut events.
                Event::Copy => match self.selected_text() {
                    Some(text) if !text.is_empty() => {
                        ctx.copy_text(text);
                        self.selection = None;
                    }
                    _ => self.send("\x03"),
                },
                Event::Cut => self.send("\x18"),
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if let Some(seq) = key_sequence(key, modifiers, app_cursor) {
                        self.reset_view();
                        self.send(&seq);
                    }
                }
                _ => {}
            }
        }
    }

    /// Jump back to the live screen and drop the selection.
    fn reset_view(&mut self) {
        self.parser.set_scrollback(0);
        self.selection = None;
    }

    fn selected_text(&self) -> Option<String> {
        let (a, b) = self.selection?;
        let (start, end) = if a <= b { (a, b) } else { (b, a) };
        let cols = self.size.1;
        let _ = cols;
        // contents_between's end column is exclusive.
        Some(
            self.parser
                .screen()
                .contents_between(start.0, start.1, end.0, end.1 + 1),
        )
    }

    // ---------- rendering ----------

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let font = FontId::monospace(13.5);
        let (cw, rh) = ui.fonts(|f| (f.glyph_width(&font, 'M'), f.row_height(&font)));

        let (outer, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let area = outer.shrink2(vec2(PADDING, 4.0));
        let id = Self::id();
        let resp = ui.interact(outer, id, Sense::click_and_drag());

        // Keep the PTY the same size as the visible grid.
        let cols = (area.width() / cw).floor().max(1.0) as u16;
        let rows = (area.height() / rh).floor().max(1.0) as u16;
        self.resize(rows, cols);

        if std::mem::take(&mut self.focus_next) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        if resp.clicked() || resp.drag_started() {
            if self.exited {
                // Restart a shell that has quit.
                if let Ok(fresh) = Terminal::spawn(self.cwd.clone()) {
                    *self = fresh;
                }
            }
            ui.memory_mut(|m| m.request_focus(id));
        }
        let focused = ui.memory(|m| m.has_focus(id));

        if focused {
            // Tab, arrows and Escape belong to the shell, not to egui's focus handling.
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                )
            });
            self.handle_input(ui.ctx());
        }

        // Mouse wheel scrolls the history.
        if resp.hovered() {
            let dy = ui.input(|i| i.smooth_scroll_delta.y);
            if dy != 0.0 {
                let current = self.parser.screen().scrollback() as i64;
                let next = (current + (dy / rh).round() as i64).clamp(0, SCROLLBACK as i64);
                self.parser.set_scrollback(next as usize);
                self.selection = None;
            }
        }

        // Selection with the mouse.
        let cell_at = |p: egui::Pos2| -> (u16, u16) {
            let col = ((p.x - area.left()) / cw)
                .floor()
                .clamp(0.0, (cols - 1) as f32) as u16;
            let row = ((p.y - area.top()) / rh)
                .floor()
                .clamp(0.0, (rows - 1) as f32) as u16;
            (row, col)
        };
        if let Some(p) = resp.interact_pointer_pos() {
            if resp.drag_started() {
                self.selection = Some((cell_at(p), cell_at(p)));
            } else if resp.dragged() {
                if let Some((anchor, _)) = self.selection {
                    self.selection = Some((anchor, cell_at(p)));
                }
            } else if resp.clicked() {
                self.selection = None;
            }
        }

        self.paint(ui, area, &font, cw, rh, focused);

        if self.exited {
            ui.painter().text(
                area.left_bottom() - vec2(0.0, rh),
                egui::Align2::LEFT_TOP,
                "[Le shell s'est terminé. Cliquez pour en relancer un.]",
                font,
                theme::FG_MUTED,
            );
        }
    }

    fn paint(&self, ui: &egui::Ui, area: Rect, font: &FontId, cw: f32, rh: f32, focused: bool) {
        let painter = ui
            .painter()
            .with_clip_rect(area.expand2(vec2(PADDING, 4.0)));
        let screen = self.parser.screen();
        let (rows, cols) = screen.size();
        let sel = self
            .selection
            .map(|(a, b)| if a <= b { (a, b) } else { (b, a) });

        for row in 0..rows {
            let y = area.top() + row as f32 * rh;
            let mut text = String::new();
            let mut run_start = 0u16;
            let mut run_fg = theme::TERMINAL_FG;
            let mut run_bold = false;

            let flush = |text: &mut String, start: u16, fg: Color32, bold: bool| {
                if !text.trim().is_empty() {
                    let color = if bold { brighten(fg) } else { fg };
                    // Painted per run at a fixed column so glyphs never drift off the grid.
                    painter.text(
                        pos2(area.left() + start as f32 * cw, y),
                        egui::Align2::LEFT_TOP,
                        text.as_str(),
                        font.clone(),
                        color,
                    );
                }
                text.clear();
            };

            for col in 0..cols {
                let Some(cell) = screen.cell(row, col) else {
                    continue;
                };
                let x = area.left() + col as f32 * cw;
                let width = if cell.is_wide() { 2.0 * cw } else { cw };

                let (mut fg, mut bg) = (convert(cell.fgcolor()), convert_opt(cell.bgcolor()));
                let fg0 = fg.unwrap_or(theme::TERMINAL_FG);
                let mut fg_final = fg0;
                if cell.inverse() {
                    let old_bg = bg.take();
                    bg = Some(fg.unwrap_or(theme::TERMINAL_FG));
                    fg_final = old_bg.unwrap_or(theme::EDITOR_BG);
                    fg = Some(fg_final);
                }
                let _ = fg;

                let selected = sel.is_some_and(|(a, b)| (row, col) >= a && (row, col) <= b);
                if selected {
                    bg = Some(theme::SELECTION);
                }
                if let Some(bg) = bg {
                    painter.rect_filled(Rect::from_min_size(pos2(x, y), vec2(width, rh)), 0.0, bg);
                }

                if cell.is_wide_continuation() {
                    continue;
                }
                let contents = cell.contents();
                let ch = if contents.is_empty() {
                    " ".to_string()
                } else {
                    contents
                };

                if text.is_empty() {
                    run_start = col;
                    run_fg = fg_final;
                    run_bold = cell.bold();
                } else if fg_final != run_fg || cell.bold() != run_bold || cell.is_wide() {
                    flush(&mut text, run_start, run_fg, run_bold);
                    run_start = col;
                    run_fg = fg_final;
                    run_bold = cell.bold();
                }
                text.push_str(&ch);
                if cell.underline() {
                    painter.hline(x..=x + width, y + rh - 1.0, Stroke::new(1.0_f32, fg_final));
                }
                if cell.is_wide() {
                    flush(&mut text, run_start, run_fg, run_bold);
                }
            }
            flush(&mut text, run_start, run_fg, run_bold);
        }

        // Cursor
        if !screen.hide_cursor() && screen.scrollback() == 0 {
            let (r, c) = screen.cursor_position();
            let rect = Rect::from_min_size(
                pos2(area.left() + c as f32 * cw, area.top() + r as f32 * rh),
                vec2(cw, rh),
            );
            if focused {
                painter.rect_filled(rect, 0.0, theme::FG.gamma_multiply(0.8));
                if let Some(cell) = screen.cell(r, c) {
                    let contents = cell.contents();
                    if !contents.is_empty() {
                        painter.text(
                            rect.min,
                            egui::Align2::LEFT_TOP,
                            contents,
                            font.clone(),
                            theme::EDITOR_BG,
                        );
                    }
                }
            } else {
                painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, theme::FG_MUTED));
            }
        }
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

// ---------- keys and colours ----------

/// Escape sequence for a key press, or None when it is plain text (handled
/// via `Event::Text`) or one of the clipboard keys (handled via Copy/Cut/Paste).
fn key_sequence(key: Key, mods: egui::Modifiers, app_cursor: bool) -> Option<String> {
    let csi = |c: char| {
        if app_cursor {
            format!("\x1bO{c}")
        } else {
            format!("\x1b[{c}")
        }
    };
    // With modifiers, arrows use the xterm form ESC [ 1 ; <mod> X.
    let modifier = 1 + mods.shift as u8 + 2 * mods.alt as u8 + 4 * mods.ctrl as u8;
    let arrow = |c: char| {
        if modifier > 1 {
            format!("\x1b[1;{modifier}{c}")
        } else {
            csi(c)
        }
    };

    let s = match key {
        Key::Enter => "\r".to_string(),
        Key::Backspace => "\x7f".to_string(),
        Key::Tab if mods.shift => "\x1b[Z".to_string(),
        Key::Tab => "\t".to_string(),
        Key::Escape => "\x1b".to_string(),
        Key::ArrowUp => arrow('A'),
        Key::ArrowDown => arrow('B'),
        Key::ArrowRight => arrow('C'),
        Key::ArrowLeft => arrow('D'),
        Key::Home => csi('H'),
        Key::End => csi('F'),
        Key::Delete => "\x1b[3~".to_string(),
        Key::Insert => "\x1b[2~".to_string(),
        Key::PageUp => "\x1b[5~".to_string(),
        Key::PageDown => "\x1b[6~".to_string(),
        // Ctrl+letter -> control byte. C, X and V arrive as Copy/Cut/Paste.
        k if mods.ctrl && !mods.alt => {
            let name = k.name();
            let letter = name.chars().next().filter(|_| name.len() == 1)?;
            if !letter.is_ascii_alphabetic() || matches!(letter, 'C' | 'X' | 'V') {
                return None;
            }
            let byte = letter.to_ascii_uppercase() as u8 - b'A' + 1;
            (byte as char).to_string()
        }
        _ => return None,
    };
    Some(s)
}

fn brighten(c: Color32) -> Color32 {
    Color32::from_rgb(
        c.r().saturating_add(25),
        c.g().saturating_add(25),
        c.b().saturating_add(25),
    )
}

fn convert_opt(c: vt100::Color) -> Option<Color32> {
    match c {
        vt100::Color::Default => None,
        vt100::Color::Rgb(r, g, b) => Some(Color32::from_rgb(r, g, b)),
        vt100::Color::Idx(i) => Some(xterm_256(i)),
    }
}

fn convert(c: vt100::Color) -> Option<Color32> {
    convert_opt(c)
}

pub fn xterm_256(i: u8) -> Color32 {
    match i {
        0..=7 => theme::ansi_color(i, false),
        8..=15 => theme::ansi_color(i - 8, true),
        16..=231 => {
            let n = i - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Color32::from_rgb(level(n / 36), level((n / 6) % 6), level(n % 6))
        }
        232..=255 => {
            let v = 8 + (i - 232) * 10;
            Color32::from_rgb(v, v, v)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emulates_pty_output() {
        let mut t = Terminal::spawn(std::env::temp_dir()).unwrap();
        t.clear();
        t.feed(b"\x1b[2J\x1b[H\x1b[?2004h\x1b]0;titre\x07\x1b[01;34mdossier\x1b[0m\r\nabc\rxy\r\n");
        let rows: Vec<String> = t.parser.screen().rows(0, 20).take(2).collect();
        assert_eq!(rows, ["dossier", "xyc"]);
    }

    #[test]
    fn maps_keys() {
        let none = egui::Modifiers::NONE;
        assert_eq!(
            key_sequence(Key::ArrowUp, none, false).as_deref(),
            Some("\x1b[A")
        );
        assert_eq!(
            key_sequence(Key::ArrowUp, none, true).as_deref(),
            Some("\x1bOA")
        );
        assert_eq!(
            key_sequence(Key::D, egui::Modifiers::CTRL, false).as_deref(),
            Some("\x04")
        );
        assert_eq!(key_sequence(Key::C, egui::Modifiers::CTRL, false), None);
        assert_eq!(key_sequence(Key::A, none, false), None);
    }
}

#[cfg(test)]
mod colour_tests {
    use super::*;

    #[test]
    fn xterm_palette_endpoints() {
        assert_eq!(xterm_256(16), Color32::from_rgb(0, 0, 0));
        assert_eq!(xterm_256(231), Color32::from_rgb(255, 255, 255));
        assert_eq!(xterm_256(232), Color32::from_rgb(8, 8, 8));
        assert_eq!(xterm_256(255), Color32::from_rgb(238, 238, 238));
        assert_eq!(xterm_256(1), theme::ansi_color(1, false));
        assert_eq!(xterm_256(9), theme::ansi_color(1, true));
    }

    #[test]
    fn keys_with_modifiers_use_xterm_forms() {
        let shift = egui::Modifiers::SHIFT;
        assert_eq!(
            key_sequence(Key::ArrowLeft, egui::Modifiers::CTRL, false).as_deref(),
            Some("\x1b[1;5D")
        );
        assert_eq!(
            key_sequence(Key::Tab, shift, false).as_deref(),
            Some("\x1b[Z")
        );
        assert_eq!(
            key_sequence(Key::Enter, egui::Modifiers::NONE, false).as_deref(),
            Some("\r")
        );
        assert_eq!(
            key_sequence(Key::Backspace, egui::Modifiers::NONE, false).as_deref(),
            Some("\x7f")
        );
    }

    #[test]
    fn the_shell_echoes_what_is_typed() {
        let mut t = Terminal::spawn(std::env::temp_dir()).unwrap();
        // The command is expanded by the shell, so the output differs from the typed line.
        // Windows opens cmd.exe, other platforms a POSIX shell.
        let (command, expected) = if cfg!(windows) {
            ("echo marqueur-%OS%\r", "marqueur-Windows_NT")
        } else {
            ("echo marqueur-$((6*7))\r", "marqueur-42")
        };
        t.send(command);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            t.poll();
            let screen = t.parser.screen().contents();
            if screen.contains(&format!("\n{expected}")) {
                break; // the command's output (not just the echoed input line)
            }
            assert!(std::time::Instant::now() < deadline, "screen: {screen}");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}
