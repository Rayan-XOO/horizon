//! Android: folders players open by hand can live in /storage/emulated/0/Horizon
//! while the rest of the game stays in Android/data. The game and the launcher
//! set HORIZON_USER_DATA_DIR to that public folder. Path builders that used to
//! follow a symlink under the app folder call folder() instead, so they read
//! and write the public folder directly. When the variable is unset, paths stay
//! beside the game folder.

use std::path::{Path, PathBuf};

/// Folders moved to the public Horizon folder.
pub const USER_DIRS: [&str; 7] = [
    "saves",
    "resourcepacks",
    "shaderpacks",
    "mods",
    "horizon-mods",
    "horizon-native-mods",
    "logs",
];

/// Public root, when user folders were moved out of the app folder.
pub fn public_root() -> Option<PathBuf> {
    std::env::var_os("HORIZON_USER_DATA_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn same_path(a: &Path, b: &Path) -> bool {
    let a = if a.as_os_str().is_empty() { Path::new(".") } else { a };
    let b = if b.as_os_str().is_empty() { Path::new(".") } else { b };
    if a == b {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// True when base is the game folder (or the working directory the game runs in).
fn base_is_game(base: &Path) -> bool {
    if base.as_os_str().is_empty() || base == Path::new(".") {
        return true;
    }
    if let Some(home) = std::env::var_os("HORIZON_HOME")
        && same_path(base, Path::new(&home))
    {
        return true;
    }
    if let Ok(cwd) = std::env::current_dir()
        && same_path(base, &cwd)
    {
        return true;
    }
    false
}

fn split_name(name: &str) -> (&str, &str) {
    match name.split_once('/') {
        Some((first, rest)) => (first, rest),
        None => (name, ""),
    }
}

/// base/name, or the public folder's name when that folder was moved there.
pub fn folder(base: impl AsRef<Path>, name: &str) -> PathBuf {
    let base = base.as_ref();
    let (first, rest) = split_name(name);
    if USER_DIRS.contains(&first)
        && let Some(root) = public_root()
        && base_is_game(base)
    {
        let dir = root.join(first);
        return if rest.is_empty() { dir } else { dir.join(rest) };
    }
    base.join(name)
}

/// The folder named name beside a file (options.txt), routed like folder().
pub fn beside(file: impl AsRef<Path>, name: &str) -> PathBuf {
    let file = file.as_ref();
    let parent = file.parent().unwrap_or_else(|| Path::new("."));
    folder(parent, name)
}

/// A relative user folder such as "saves".
pub fn relative(name: &str) -> PathBuf {
    folder(Path::new("."), name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_keeps_the_game_folder() {
        // Do not touch the process environment: other tests share it.
        if public_root().is_some() {
            return;
        }
        assert_eq!(folder("/games/h", "saves"), PathBuf::from("/games/h/saves"));
        assert_eq!(relative("logs"), PathBuf::from("./logs"));
    }

    #[test]
    fn splits_a_nested_name() {
        assert_eq!(split_name("saves/World"), ("saves", "World"));
        assert_eq!(split_name("logs"), ("logs", ""));
    }
}
