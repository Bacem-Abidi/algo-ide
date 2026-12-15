//! Editor tabs and the rule for which tab stays active when one closes.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::runner::Session;

pub struct Tab {
    /// Stable id so each tab keeps its own cursor and undo history.
    pub id: u64,
    pub path: Option<PathBuf>,
    pub code: String,
    pub modified: bool,
    /// Latest execution of this tab's program (running or finished).
    pub run: Option<Session>,
}

impl Tab {
    pub fn new(path: Option<PathBuf>, code: String) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            path,
            code,
            modified: false,
            run: None,
        }
    }

    pub fn name(&self) -> String {
        match &self.path {
            Some(p) => p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "(sans nom)".to_string()),
            None => "(sans nom).algo".to_string(),
        }
    }
}

/// Index of the tab to show after tab `closed` was removed, leaving `remaining`
/// (at least one) tabs. Closing a tab to the left keeps the same tab selected;
/// closing the active one selects its right neighbour, or the last tab.
pub fn active_after_close(active: usize, closed: usize, remaining: usize) -> usize {
    if active >= remaining {
        remaining - 1
    } else if closed < active {
        active - 1
    } else {
        active
    }
}

/// Names of the tabs with unsaved changes, in tab order.
pub fn unsaved_names(tabs: &[Tab]) -> Vec<String> {
    tabs.iter().filter(|t| t.modified).map(Tab::name).collect()
}

/// "a, b et 2 autres": at most `max` names, then a count of the rest.
pub fn summarize_names(names: &[String], max: usize) -> String {
    if names.len() <= max {
        return names.join(", ");
    }
    let rest = names.len() - max;
    format!(
        "{} et {rest} autre{}",
        names[..max].join(", "),
        if rest > 1 { "s" } else { "" }
    )
}

pub const SAMPLE_CODE: &str = r#"ALGORITHME Circonference_Cercle
CONSTANTE
    P : Réel = 3.14
VARIABLE
    R : Réel
    C : Réel
DEBUT
    ECRIRE("Saisir la valeur du rayon du cercle : ")
    LIRE(R)
    C <- 2 * R * P
    ECRIRE("La circonférence du cercle de rayon ", R, " = ", C)
FIN Circonference_Cercle
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_left_of_active_keeps_the_same_tab_selected() {
        // [a b *c d] close a -> [b *c d]
        assert_eq!(active_after_close(2, 0, 3), 1);
    }

    #[test]
    fn closing_the_active_tab_selects_its_right_neighbour() {
        // [a *b c] close b -> [a *c]
        assert_eq!(active_after_close(1, 1, 2), 1);
    }

    #[test]
    fn closing_the_last_active_tab_selects_the_new_last() {
        // [a b *c] close c -> [a *b]
        assert_eq!(active_after_close(2, 2, 2), 1);
    }

    #[test]
    fn closing_right_of_active_changes_nothing() {
        assert_eq!(active_after_close(0, 2, 2), 0);
    }

    #[test]
    fn every_close_leaves_a_valid_index() {
        for len in 2..7usize {
            for active in 0..len {
                for closed in 0..len {
                    let remaining = len - 1;
                    assert!(active_after_close(active, closed, remaining) < remaining);
                }
            }
        }
    }

    #[test]
    fn tab_ids_are_unique_and_names_fall_back() {
        let a = Tab::new(None, String::new());
        let b = Tab::new(Some(PathBuf::from("/x/prog.algo")), String::new());
        assert_ne!(a.id, b.id);
        assert_eq!(a.name(), "(sans nom).algo");
        assert_eq!(b.name(), "prog.algo");
    }

    #[test]
    fn lists_only_modified_tabs() {
        let mut a = Tab::new(Some(PathBuf::from("a.algo")), String::new());
        let b = Tab::new(Some(PathBuf::from("b.algo")), String::new());
        let mut c = Tab::new(None, String::new());
        a.modified = true;
        c.modified = true;
        assert_eq!(unsaved_names(&[a, b, c]), ["a.algo", "(sans nom).algo"]);
        assert!(unsaved_names(&[]).is_empty());
    }

    #[test]
    fn summary_truncates_long_lists() {
        let names: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        assert_eq!(summarize_names(&names[..2], 3), "a, b");
        assert_eq!(summarize_names(&names[..4], 3), "a, b, c et 1 autre");
        let more: Vec<String> = ["a", "b", "c", "d", "e"].map(String::from).to_vec();
        assert_eq!(summarize_names(&more, 3), "a, b, c et 2 autres");
    }
}
