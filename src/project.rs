//! Project folder helpers.

use std::path::{Path, PathBuf};

pub fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

/// Which folder to open at startup: a folder given on the command line, else
/// the one open last time, else the current directory.
pub fn initial_folder(arg: Option<PathBuf>, last: Option<PathBuf>, cwd: PathBuf) -> PathBuf {
    let from_arg = arg
        .map(|p| if p.is_absolute() { p } else { cwd.join(p) })
        .filter(|p| p.is_dir());
    from_arg.or(last.filter(|p| p.is_dir())).unwrap_or(cwd)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("atsharp-ide-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn folder_name_uses_the_last_component() {
        assert_eq!(folder_name(Path::new("/home/u/projet")), "projet");
        assert_eq!(folder_name(Path::new("/")), "/");
    }

    #[test]
    fn startup_folder_prefers_argument_then_last_then_cwd() {
        let base = scratch_dir("initial");
        let (arg, last, cwd) = (base.join("arg"), base.join("last"), base.join("cwd"));
        for d in [&arg, &last, &cwd] {
            std::fs::create_dir_all(d).unwrap();
        }
        let some = |p: &PathBuf| Some(p.clone());

        assert_eq!(initial_folder(some(&arg), some(&last), cwd.clone()), arg);
        assert_eq!(initial_folder(None, some(&last), cwd.clone()), last);
        assert_eq!(initial_folder(None, None, cwd.clone()), cwd);
        // Relative argument resolves against the current directory.
        std::fs::create_dir(cwd.join("rel")).unwrap();
        assert_eq!(
            initial_folder(Some("rel".into()), None, cwd.clone()),
            cwd.join("rel")
        );
        // Unusable candidates are skipped.
        assert_eq!(
            initial_folder(
                Some(base.join("nope")),
                some(&base.join("gone")),
                cwd.clone()
            ),
            cwd
        );
        assert_eq!(
            initial_folder(
                Some(base.join("cwd").join("rel").join("x")),
                some(&last),
                cwd
            ),
            last
        );
        let _ = std::fs::remove_dir_all(base);
    }
}
