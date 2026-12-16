//! Tiny persisted settings: the folder that was open last time.

use std::io;
use std::path::{Path, PathBuf};

const LAST_FOLDER_FILE: &str = "last_folder.txt";

/// Per-user config folder, created on first write.
pub fn config_dir() -> Option<PathBuf> {
    let var = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library").join("Application Support")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))?
    };
    Some(base.join("atsharp-ide"))
}

pub fn load_last_folder() -> Option<PathBuf> {
    read_last_folder(&config_dir()?)
}

pub fn save_last_folder(folder: &Path) {
    if let Some(dir) = config_dir() {
        // Not being able to remember the folder is not worth bothering the user.
        let _ = write_last_folder(&dir, folder);
    }
}

/// The remembered folder, if it still exists.
pub fn read_last_folder(config: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(config.join(LAST_FOLDER_FILE)).ok()?;
    let folder = PathBuf::from(text.trim());
    folder.is_dir().then_some(folder)
}

pub fn write_last_folder(config: &Path, folder: &Path) -> io::Result<()> {
    let text = folder
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "chemin non UTF-8"))?;
    std::fs::create_dir_all(config)?;
    std::fs::write(config.join(LAST_FOLDER_FILE), text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("atsharp-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn remembers_a_folder_across_runs() {
        let base = scratch("roundtrip");
        let project = base.join("mon projet é");
        std::fs::create_dir(&project).unwrap();
        let config = base.join("conf").join("atsharp-ide"); // created on demand
        write_last_folder(&config, &project).unwrap();
        assert_eq!(read_last_folder(&config), Some(project));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn forgets_a_folder_that_no_longer_exists() {
        let base = scratch("gone");
        let project = base.join("p");
        std::fs::create_dir(&project).unwrap();
        write_last_folder(&base, &project).unwrap();
        std::fs::remove_dir(&project).unwrap();
        assert_eq!(read_last_folder(&base), None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn missing_or_empty_settings_give_none() {
        let base = scratch("empty");
        assert_eq!(read_last_folder(&base), None);
        std::fs::write(base.join(LAST_FOLDER_FILE), "  \n").unwrap();
        assert_eq!(read_last_folder(&base), None);
        let _ = std::fs::remove_dir_all(base);
    }
}
