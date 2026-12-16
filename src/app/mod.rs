//! Application state, the main update loop and the actions behind menus and shortcuts.
//! Each area of the window is drawn by its own submodule.

mod chrome;
mod dialogs;
mod editor;
mod helpers;
mod panel;
mod sidebar;

use std::path::PathBuf;

use egui::{Key, Modifiers};

use crate::explorer::Explorer;
use crate::project::initial_folder;
use crate::runner::Session;
use crate::settings;
use crate::tab::{active_after_close, Tab, SAMPLE_CODE};
use crate::terminal::Terminal;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Activity {
    Files,
    Search,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum BottomTab {
    Output,
    Terminal,
    Problems,
}

pub struct App {
    tabs: Vec<Tab>,
    active: usize,
    activity: Activity,
    bottom_tab: BottomTab,
    project_root: PathBuf,
    explorer: Explorer,
    terminal: Terminal,
    status: String,
    bottom_panel_height: f32,
    show_sidebar: bool,
    show_panel: bool,
    explorer_open: bool,
    /// 1-based (line, column) of the editor cursor.
    cursor: (usize, usize),
    /// Id of a modified tab waiting for a close confirmation.
    confirm_close: Option<u64>,
    /// The quit dialog is open (some tabs have unsaved changes).
    confirm_quit: bool,
    /// The user decided to quit; the next close request goes through.
    allow_close: bool,
}

impl Default for App {
    fn default() -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let project_root = initial_folder(
            std::env::args_os().nth(1).map(PathBuf::from),
            settings::load_last_folder(),
            cwd,
        );
        let terminal =
            Terminal::spawn(project_root.clone()).expect("impossible de démarrer le terminal");

        Self {
            tabs: vec![Tab::new(None, SAMPLE_CODE.to_string())],
            active: 0,
            activity: Activity::Files,
            bottom_tab: BottomTab::Terminal,
            explorer: Explorer::new(project_root.clone()),
            project_root,
            terminal,
            status: "Prêt.".to_string(),
            bottom_panel_height: 260.0,
            show_sidebar: true,
            show_panel: true,
            explorer_open: true,
            cursor: (1, 1),
            confirm_close: None,
            confirm_quit: false,
            allow_close: false,
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // The window's close button: ask first if work would be lost.
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close && self.has_unsaved()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm_close = None;
            self.confirm_quit = true;
        }

        // Poll terminal and running programs every frame
        self.terminal.poll();
        let mut finished = None;
        let mut running = false;
        for tab in &mut self.tabs {
            if let Some(run) = tab.run.as_mut() {
                if run.poll() {
                    finished = Some(run.success);
                }
                running |= run.running();
            }
        }
        match finished {
            Some(true) => self.status = "Exécution réussie.".to_string(),
            Some(false) => self.status = "Exécution échouée.".to_string(),
            None => {}
        }
        let tick = if running || self.show_panel { 16 } else { 60 };
        ctx.request_repaint_after(std::time::Duration::from_millis(tick));

        self.handle_shortcuts(ctx);

        // Panel order matters: the bottom panel sits under the editor only.
        self.draw_menu_bar(ctx);
        self.draw_status_bar(ctx);
        self.draw_activity_bar(ctx);
        if self.show_sidebar {
            self.draw_sidebar(ctx);
        }
        if self.show_panel {
            self.draw_bottom_panel(ctx);
        }
        self.draw_editor(ctx);
        self.draw_close_dialog(ctx);
        self.draw_quit_dialog(ctx);
    }
}

impl App {
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.confirm_close.is_some() || self.confirm_quit {
            return;
        }
        // F5 works everywhere, including from the terminal.
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F5)) {
            self.run_current();
        }
        // While the terminal has focus every Ctrl+key belongs to the shell
        // (Ctrl+R history search, Ctrl+W delete word, ...).
        if Terminal::has_focus(ctx) {
            return;
        }
        // Read keys first, act afterwards: file dialogs must not run while
        // egui's input lock is held.
        let pressed = |key| ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, key));
        if pressed(Key::R) {
            self.run_current();
        }
        if pressed(Key::S) {
            self.save_current();
        }
        // Ctrl+Shift+O must be tested first: Ctrl+O would also match it.
        if ctx.input_mut(|i| i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::O)) {
            self.open_folder_dialog();
        }
        if pressed(Key::O) {
            self.open_file_dialog();
        }
        if pressed(Key::Q) {
            self.request_quit(ctx);
        }
        if pressed(Key::N) {
            self.new_tab();
        }
        if pressed(Key::W) {
            self.request_close(self.active);
        }
        if pressed(Key::B) {
            self.show_sidebar = !self.show_sidebar;
        }
        if pressed(Key::J) {
            self.show_panel = !self.show_panel;
        }
    }

    // ---------- Actions ----------

    fn open_file_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Fichier AT#", &["algo"])
            .add_filter("Tous les fichiers", &["*"])
            .set_directory(&self.project_root)
            .pick_file()
        {
            self.open_in_tab(path);
        }
    }

    fn open_folder_dialog(&mut self) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_directory(&self.project_root)
            .pick_folder()
        {
            self.set_project_root(folder);
        }
    }

    /// Make `folder` the project: explorer, remembered folder and terminal follow.
    fn set_project_root(&mut self, folder: PathBuf) {
        if folder == self.project_root {
            return;
        }
        self.explorer.set_root(folder.clone());
        settings::save_last_folder(&folder);
        // A shell starts in its folder and can't be moved, so start a new one.
        if let Ok(terminal) = Terminal::spawn(folder.clone()) {
            self.terminal = terminal;
        }
        self.status = format!("Dossier ouvert : {}", folder.display());
        self.project_root = folder;
    }

    fn has_unsaved(&self) -> bool {
        self.tabs.iter().any(|t| t.modified)
    }

    /// Quit, or ask first when there are unsaved changes.
    fn request_quit(&mut self, ctx: &egui::Context) {
        if self.has_unsaved() {
            self.confirm_close = None;
            self.confirm_quit = true;
        } else {
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Save every modified tab (asking for a name for untitled ones).
    /// Returns false if any of them could not be saved or the user cancelled.
    fn save_all(&mut self) -> bool {
        let previous = self.active;
        for i in 0..self.tabs.len() {
            if self.tabs[i].modified {
                self.active = i;
                self.save_current();
                if self.tabs[i].modified {
                    return false;
                }
            }
        }
        self.active = previous.min(self.tabs.len() - 1);
        true
    }

    fn open_in_tab(&mut self, path: PathBuf) {
        // Already open?
        for (i, t) in self.tabs.iter().enumerate() {
            if t.path.as_ref() == Some(&path) {
                self.active = i;
                return;
            }
        }
        match std::fs::read_to_string(&path) {
            Ok(code) => {
                self.tabs.push(Tab::new(Some(path.clone()), code));
                self.active = self.tabs.len() - 1;
                self.status = format!("Ouvert : {}", path.display());
            }
            Err(e) => {
                self.status = format!("Erreur de lecture : {}", e);
            }
        }
    }

    fn save_current(&mut self) {
        let path = match &self.tabs[self.active].path {
            Some(p) => p.clone(),
            None => {
                self.save_current_as();
                return;
            }
        };
        if let Err(e) = std::fs::write(&path, &self.tabs[self.active].code) {
            self.status = format!("Erreur d'écriture : {}", e);
        } else {
            self.tabs[self.active].modified = false;
            self.status = format!("Enregistré : {}", path.display());
        }
    }

    fn save_current_as(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Fichier AT#", &["algo"])
            .set_file_name("nouveau.algo")
            .set_directory(&self.project_root)
            .save_file()
        {
            match std::fs::write(&path, &self.tabs[self.active].code) {
                Ok(_) => {
                    self.tabs[self.active].path = Some(path.clone());
                    self.tabs[self.active].modified = false;
                    self.status = format!("Enregistré : {}", path.display());
                }
                Err(e) => {
                    self.status = format!("Erreur d'écriture : {}", e);
                }
            }
        }
    }

    fn new_tab(&mut self) {
        self.tabs.push(Tab::new(None, String::new()));
        self.active = self.tabs.len() - 1;
    }

    fn show_tab(&mut self, tab: BottomTab) {
        self.bottom_tab = tab;
        self.show_panel = true;
        if tab == BottomTab::Terminal {
            self.terminal.request_focus();
        }
    }

    /// Close a tab, asking first if it has unsaved changes.
    fn request_close(&mut self, idx: usize) {
        match self.tabs.get(idx) {
            Some(t) if t.modified => self.confirm_close = Some(t.id),
            _ => self.close_tab(idx),
        }
    }

    fn close_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        self.tabs.remove(idx);
        if self.tabs.is_empty() {
            self.tabs.push(Tab::new(None, SAMPLE_CODE.to_string()));
            self.active = 0;
        } else {
            self.active = active_after_close(self.active, idx, self.tabs.len());
        }
    }

    fn run_current(&mut self) {
        let tab = &mut self.tabs[self.active];
        // Replacing the session cancels a previous run of this tab.
        let filename = match &tab.path {
            Some(p) => p.display().to_string(),
            None => tab.name(),
        };
        tab.run = Some(Session::start(tab.code.clone(), filename));
        self.status = "Exécution en cours…".to_string();
        self.show_tab(BottomTab::Output);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("atsharp-app-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn app_with_tabs(files: &[(&str, bool)], dir: &std::path::Path) -> App {
        let mut app = App::default();
        app.tabs.clear();
        for (name, modified) in files {
            let path = dir.join(name);
            std::fs::write(&path, "ancien").unwrap();
            let mut tab = Tab::new(Some(path), "nouveau".to_string());
            tab.modified = *modified;
            app.tabs.push(tab);
        }
        app
    }

    #[test]
    fn opening_a_folder_updates_explorer_status_and_is_remembered() {
        let base = scratch("open-folder");
        // Keep the settings file of the real user untouched.
        for var in ["XDG_CONFIG_HOME", "APPDATA"] {
            std::env::set_var(var, base.join("config"));
        }
        std::env::set_var("HOME", &base);

        let project = base.join("projet");
        std::fs::create_dir_all(project.join("sous")).unwrap();
        std::fs::write(project.join("a.algo"), "").unwrap();

        let mut app = App::default();
        app.set_project_root(project.clone());

        assert_eq!(app.project_root, project);
        let rows: Vec<_> = app.explorer.rows().iter().map(|r| r.is_dir).collect();
        assert_eq!(rows, [true, false]); // sous/, a.algo
        assert!(app.status.contains("projet"));
        assert_eq!(settings::load_last_folder(), Some(project.clone()));

        // Opening the same folder again changes nothing (and doesn't restart the shell).
        app.status = "inchangé".into();
        app.set_project_root(project);
        assert_eq!(app.status, "inchangé");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn quitting_with_nothing_unsaved_closes_immediately() {
        let dir = scratch("quit-clean");
        let mut app = app_with_tabs(&[("a.algo", false)], &dir);
        app.request_quit(&egui::Context::default());
        assert!(app.allow_close && !app.confirm_quit);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn quitting_with_unsaved_changes_asks_first() {
        let dir = scratch("quit-dirty");
        let mut app = app_with_tabs(&[("a.algo", false), ("b.algo", true)], &dir);
        app.request_quit(&egui::Context::default());
        assert!(app.confirm_quit && !app.allow_close);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn save_all_writes_every_modified_tab_and_keeps_the_active_one() {
        let dir = scratch("save-all");
        let mut app = app_with_tabs(
            &[("a.algo", true), ("b.algo", false), ("c.algo", true)],
            &dir,
        );
        app.active = 1;
        assert!(app.has_unsaved());

        assert!(app.save_all());

        assert!(!app.has_unsaved());
        assert_eq!(app.active, 1);
        assert_eq!(
            std::fs::read_to_string(dir.join("a.algo")).unwrap(),
            "nouveau"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("b.algo")).unwrap(),
            "ancien"
        ); // untouched
        assert_eq!(
            std::fs::read_to_string(dir.join("c.algo")).unwrap(),
            "nouveau"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn save_all_reports_failure_when_a_file_cannot_be_written() {
        let dir = scratch("save-fail");
        let mut app = app_with_tabs(&[("a.algo", true)], &dir);
        app.tabs[0].path = Some(dir.join("absent").join("a.algo")); // folder does not exist
        assert!(!app.save_all());
        assert!(app.tabs[0].modified, "the tab must stay marked as modified");
        let _ = std::fs::remove_dir_all(dir);
    }
}
