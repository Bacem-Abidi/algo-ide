//! File tree shown in the sidebar: the project folder with expandable
//! subfolders, listing `.algo` files. The tree is cached and rescanned about
//! once a second, so the disk is not read on every frame.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const RESCAN_EVERY: Duration = Duration::from_secs(1);
/// Safety net for huge folders.
const MAX_ROWS: usize = 3000;

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub path: PathBuf,
    pub depth: usize,
    pub is_dir: bool,
    /// Only meaningful for folders.
    pub expanded: bool,
}

pub struct Explorer {
    root: PathBuf,
    expanded: HashSet<PathBuf>,
    rows: Vec<Row>,
    scanned: Option<Instant>,
}

impl Explorer {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            expanded: HashSet::new(),
            rows: Vec::new(),
            scanned: None,
        }
    }

    /// Switch to another project folder.
    pub fn set_root(&mut self, root: PathBuf) {
        self.root = root;
        self.expanded.clear();
        self.refresh();
    }

    pub fn toggle(&mut self, folder: &Path) {
        if !self.expanded.remove(folder) {
            self.expanded.insert(folder.to_path_buf());
        }
        self.refresh();
    }

    /// Force a rescan on the next `rows` call.
    pub fn refresh(&mut self) {
        self.scanned = None;
    }

    /// The visible rows, depth first. Rescans if the cache is stale.
    pub fn rows(&mut self) -> &[Row] {
        let fresh = matches!(self.scanned, Some(t) if t.elapsed() <= RESCAN_EVERY);
        if !fresh {
            self.rows.clear();
            scan(&self.root, 0, &self.expanded, &mut self.rows);
            self.scanned = Some(Instant::now());
        }
        &self.rows
    }
}

fn scan(dir: &Path, depth: usize, expanded: &HashSet<PathBuf>, out: &mut Vec<Row>) {
    for (path, is_dir) in list_dir(dir) {
        if out.len() >= MAX_ROWS {
            return;
        }
        let open = is_dir && expanded.contains(&path);
        out.push(Row {
            path: path.clone(),
            depth,
            is_dir,
            expanded: open,
        });
        if open {
            scan(&path, depth + 1, expanded, out);
        }
    }
}

/// Visible entries of a folder: subfolders first, then `.algo` files, each
/// group sorted by name ignoring case. Hidden entries (`.git`, ...) are skipped.
fn list_dir(dir: &Path) -> Vec<(PathBuf, bool)> {
    let mut entries: Vec<(PathBuf, bool)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = e.file_name().to_string_lossy().to_lowercase();
            if name.starts_with('.') {
                return None;
            }
            let is_dir = path.is_dir();
            let is_algo = path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("algo"));
            (is_dir || is_algo).then_some((path, is_dir))
        })
        .collect();
    entries.sort_by_key(|(path, is_dir)| {
        let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase());
        (!*is_dir, name)
    });
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_tree(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("atsharp-explorer-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["sub", "empty", ".git"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        for file in [
            "B.algo",
            "a.algo",
            "notes.txt",
            "sub/c.algo",
            "sub/d.txt",
            ".git/x.algo",
        ] {
            std::fs::write(root.join(file), "").unwrap();
        }
        root
    }

    fn names(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|r| {
                format!(
                    "{}{}{}",
                    "  ".repeat(r.depth),
                    r.path.file_name().unwrap().to_string_lossy(),
                    if r.is_dir { "/" } else { "" }
                )
            })
            .collect()
    }

    #[test]
    fn lists_folders_first_then_algo_files_hiding_the_rest() {
        let root = scratch_tree("list");
        let mut ex = Explorer::new(root.clone());
        assert_eq!(names(ex.rows()), ["empty/", "sub/", "a.algo", "B.algo"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn expanding_and_collapsing_a_folder() {
        let root = scratch_tree("toggle");
        let mut ex = Explorer::new(root.clone());
        ex.toggle(&root.join("sub"));
        assert_eq!(
            names(ex.rows()),
            ["empty/", "sub/", "  c.algo", "a.algo", "B.algo"]
        );
        assert!(ex.rows()[1].expanded);
        ex.toggle(&root.join("sub"));
        assert_eq!(names(ex.rows()), ["empty/", "sub/", "a.algo", "B.algo"]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn refresh_picks_up_new_files_and_set_root_resets_the_tree() {
        let root = scratch_tree("refresh");
        let mut ex = Explorer::new(root.clone());
        assert_eq!(ex.rows().len(), 4);
        std::fs::write(root.join("z.algo"), "").unwrap();
        ex.refresh();
        assert_eq!(ex.rows().len(), 5);

        ex.toggle(&root.join("sub"));
        let other = root.join("empty");
        ex.set_root(other.clone());
        assert!(ex.rows().is_empty());
        ex.set_root(root.clone());
        assert!(
            !ex.rows().iter().any(|r| r.expanded),
            "expansion state must reset"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_missing_folder_is_just_empty() {
        let mut ex = Explorer::new(PathBuf::from("/definitely/not/here"));
        assert!(ex.rows().is_empty());
    }
}
