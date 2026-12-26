//! Android: the folders players open by hand (saves, resourcepacks, shaderpacks, mods, logs)
//! live in a "Horizon" folder in the root of the shared storage, next to Download, when the app
//! has all-files access. The game keeps its own folder (Android/data/<pkg>/files) as the home:
//! options, the touch layout, the skin and the downloaded resources stay private there, and each
//! The user folders are not linked from the app folder: Android shared storage refuses
//! symbolic links under Android/data. The game routes saves, resourcepacks, shaderpacks,
//! mods, horizon-mods, horizon-native-mods and logs to the public folder directly
//! (HORIZON_USER_DATA_DIR, horizon_core::user_dirs). The same logic is in Storage.java.
//!
//! Without all-files access nothing changes: the folders stay in the app folder. A link left
//! from an earlier build is removed, and whatever the app folder still holds is merged into
//! the public folder, so no world or mod is lost.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The folders moved to the public "Horizon" folder. "mods" holds native mods (.hnmod),
/// "horizon-mods" content mods (.hmod), "horizon-native-mods" the older native mod folder.
pub const USER_DIRS: [&str; 7] = [
    "saves",
    "resourcepacks",
    "shaderpacks",
    "mods",
    "horizon-mods",
    "horizon-native-mods",
    "logs",
];

/// What prepare did.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The user folders live in the public folder.
    Public(PathBuf),
    /// No all-files access (or the player keeps the app folder): everything stays in the app folder.
    Private,
    /// The home is already the shared "Horizon" folder chosen in the launcher.
    SharedHome,
}

/// The "Horizon" folder in the root of the storage that holds app_home
/// (.../Android/data/<pkg>/files -> .../Horizon).
pub fn public_root(app_home: &Path) -> Option<PathBuf> {
    let mut p = app_home;
    loop {
        if p.file_name().and_then(|n| n.to_str()) == Some("Android") {
            return p.parent().map(|root| root.join("Horizon"));
        }
        p = p.parent()?;
    }
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).map(|m| m.file_type().is_symlink()).unwrap_or(false)
}

fn touch(path: &Path) {
    if fs::symlink_metadata(path).is_err() {
        let _ = fs::write(path, b"");
    }
}

/// Creates the public folder and its user folders, each with a .nomedia file, the root's
/// first, so the media scanner never indexes pack textures. False when it cannot be written.
pub fn prepare_public(public: &Path) -> bool {
    if fs::create_dir_all(public).is_err() {
        return false;
    }
    touch(&public.join(".nomedia"));
    let probe = public.join(".horizon-write-test");
    if fs::write(&probe, b"1").is_err() {
        return false;
    }
    let _ = fs::remove_file(&probe);
    for name in USER_DIRS {
        let dir = public.join(name);
        if fs::create_dir_all(&dir).is_err() {
            return false;
        }
        touch(&dir.join(".nomedia"));
    }
    true
}

fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    let tmp = PathBuf::from(format!("{}.horizon-part", to.display()));
    fs::copy(from, &tmp)?;
    if fs::metadata(&tmp)?.len() != fs::metadata(from)?.len() {
        let _ = fs::remove_file(&tmp);
        return Err(io::Error::other("short copy"));
    }
    fs::rename(&tmp, to)?;
    fs::remove_file(from)
}

/// Moves from to to (a rename, or a copy checked by size when the rename is refused).
fn move_path(from: &Path, to: &Path) -> io::Result<()> {
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let meta = fs::symlink_metadata(from)?;
    if meta.is_dir() {
        merge_into(from, to)?;
        fs::remove_dir_all(from)
    } else {
        copy_file(from, to)
    }
}

/// A free name beside to for a file that exists on both sides with different content.
fn free_name(to: &Path) -> PathBuf {
    let name = to.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
    for i in 1..1000 {
        let candidate = to.with_file_name(format!("{name}.from-app-folder-{i}"));
        if fs::symlink_metadata(&candidate).is_err() {
            return candidate;
        }
    }
    to.with_file_name(format!("{name}.from-app-folder"))
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::read(a), fs::read(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Moves everything in the directory from into to. Nothing in to is overwritten: a file
/// that is already there with the same content is dropped from from, a different one is kept
/// beside it under another name. Folders are merged.
pub fn merge_into(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let src = entry.path();
        let dst = to.join(entry.file_name());
        let src_meta = fs::symlink_metadata(&src)?;
        let dst_meta = fs::symlink_metadata(&dst).ok();
        match dst_meta {
            None => move_path(&src, &dst)?,
            Some(dst_meta) if src_meta.is_dir() && dst_meta.is_dir() => {
                merge_into(&src, &dst)?;
                let _ = fs::remove_dir(&src);
            }
            Some(dst_meta) if src_meta.is_file() && dst_meta.is_file() && same_file(&src, &dst) => {
                fs::remove_file(&src)?;
            }
            Some(_) => {
                let alt = free_name(&dst);
                move_path(&src, &alt)?;
            }
        }
    }
    Ok(())
}


/// Moves app/name into public/name without creating a symbolic link.
fn move_one(home: &Path, public: &Path, name: &str) -> io::Result<()> {
    let local = home.join(name);
    let target = public.join(name);
    fs::create_dir_all(&target)?;
    touch(&target.join(".nomedia"));
    if is_link(&local) {
        let pointed = fs::read_link(&local).ok();
        fs::remove_file(&local)?;
        if let Some(pointed) = pointed
            && pointed != target
            && pointed.is_dir()
        {
            merge_into(&pointed, &target)?;
        }
    } else if local.is_dir() {
        merge_into(&local, &target)?;
        if local.exists() {
            let _ = fs::remove_dir_all(&local);
        }
    } else if local.exists() {
        return Err(io::Error::other(format!("{} is not a folder", local.display())));
    }
    Ok(())
}

/// Brings public/name back into the app folder when access is gone or the player wants
/// the app folder. A leftover symbolic link is removed first.
fn restore_one(home: &Path, public: Option<&Path>, name: &str) {
    let local = home.join(name);
    if is_link(&local) {
        let pointed = fs::read_link(&local).ok();
        let _ = fs::remove_file(&local);
        let _ = fs::create_dir_all(&local);
        if let Some(pointed) = pointed
            && pointed.is_dir()
        {
            let _ = merge_into(&pointed, &local);
        }
        return;
    }
    let Some(public) = public else { return };
    let target = public.join(name);
    if !target.is_dir() {
        return;
    }
    let local_empty = !local.exists()
        || fs::read_dir(&local)
            .map(|mut d| d.all(|e| e.ok().is_some_and(|e| e.file_name() == ".nomedia")))
            .unwrap_or(false);
    if local_empty {
        let _ = fs::create_dir_all(&local);
        let _ = merge_into(&target, &local);
    }
}

fn set_public_env(public: Option<&Path>) {
    // SAFETY: called on the startup thread before the game reads paths.
    unsafe {
        match public {
            Some(public) => std::env::set_var("HORIZON_USER_DATA_DIR", public),
            None => std::env::remove_var("HORIZON_USER_DATA_DIR"),
        }
    }
}

/// The multiplayer list lives beside saves/ (multiplayer.rs servers_file), so it moves with
/// the saves folder: <public>/servers.dat once the user folders are in /sdcard/Horizon.
const SERVER_FILES: [&str; 2] = ["servers.dat", "servers.dat_old"];

/// Moves one servers file from `from` to `to`. Nothing is lost: when both sides have the
/// file with different content, the larger one (more servers) becomes the list and the
/// other is kept beside it as servers.dat.from-app-folder-N.
fn migrate_server_file(from_dir: &Path, to_dir: &Path, name: &str) {
    let from = from_dir.join(name);
    let to = to_dir.join(name);
    if is_link(&from) || !from.is_file() {
        return;
    }
    if fs::create_dir_all(to_dir).is_err() {
        return;
    }
    if !to.exists() {
        let _ = move_path(&from, &to);
        return;
    }
    if same_file(&from, &to) {
        let _ = fs::remove_file(&from);
        return;
    }
    let from_len = fs::metadata(&from).map(|m| m.len()).unwrap_or(0);
    let to_len = fs::metadata(&to).map(|m| m.len()).unwrap_or(0);
    if from_len > to_len {
        let alt = free_name(&to);
        if fs::rename(&to, &alt).is_ok() || copy_keep(&to, &alt).is_ok() {
            let _ = fs::remove_file(&to);
            let _ = move_path(&from, &to);
        }
    } else {
        let alt = free_name(&to);
        let _ = move_path(&from, &alt);
    }
}

fn copy_keep(from: &Path, to: &Path) -> io::Result<()> {
    fs::copy(from, to).map(|_| ())
}

fn migrate_servers(from_dir: &Path, to_dir: &Path) {
    if from_dir == to_dir {
        return;
    }
    for name in SERVER_FILES {
        migrate_server_file(from_dir, to_dir, name);
    }
}

/// Sets up the user folders. home is the folder the game uses, app_home the app's own
/// external folder, keep_private true when the player chose the app folder explicitly.
pub fn prepare(home: &Path, app_home: &Path, keep_private: bool) -> Outcome {
    if home != app_home {
        // The launcher moved the whole user home to the shared folder: only mark it.
        let _ = prepare_public(home);
        migrate_servers(app_home, home);
        set_public_env(None);
        return Outcome::SharedHome;
    }
    let public = public_root(app_home);
    if keep_private || public.as_ref().is_none_or(|p| !prepare_public(p)) {
        for name in USER_DIRS {
            restore_one(app_home, public.as_deref(), name);
        }
        // The list follows saves back into the app folder.
        if let Some(public) = public.as_deref() {
            migrate_servers(public, app_home);
        }
        set_public_env(None);
        return Outcome::Private;
    }
    let public = public.unwrap();
    for name in USER_DIRS {
        if let Err(e) = move_one(app_home, &public, name) {
            eprintln!("Horizon: {name} stays in the app folder: {e}");
        }
    }
    migrate_servers(app_home, &public);
    set_public_env(Some(&public));
    Outcome::Public(public)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("horizon-user-dirs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn app_home(root: &Path) -> PathBuf {
        let app = root.join("storage/emulated/0/Android/data/dev.horizonlab.horizon/files");
        fs::create_dir_all(&app).unwrap();
        app
    }

    #[test]
    fn public_root_is_next_to_download() {
        let app = Path::new("/storage/emulated/0/Android/data/dev.horizonlab.horizon/files");
        assert_eq!(public_root(app), Some(PathBuf::from("/storage/emulated/0/Horizon")));
        assert_eq!(public_root(Path::new("/data/user/0/dev.horizonlab.horizon/files")), None);
    }

    #[test]
    fn moves_user_folders_without_links_and_keeps_private_files() {
        let root = scratch("move");
        let app = app_home(&root);
        fs::create_dir_all(app.join("saves/New World")).unwrap();
        fs::write(app.join("saves/New World/level.dat"), b"world").unwrap();
        fs::create_dir_all(app.join("resourcepacks")).unwrap();
        fs::write(app.join("resourcepacks/pack.zip"), b"pack").unwrap();
        fs::create_dir_all(app.join("resources/assets")).unwrap();
        fs::write(app.join("resources/assets/stone.png"), b"png").unwrap();
        fs::write(app.join("options.txt"), b"fov:70").unwrap();
        fs::create_dir_all(app.join("touch_skin")).unwrap();

        let public = root.join("storage/emulated/0/Horizon");
        assert_eq!(prepare(&app, &app, false), Outcome::Public(public.clone()));
        assert!(public.join(".nomedia").is_file());
        for name in USER_DIRS {
            assert!(public.join(name).join(".nomedia").is_file(), "{name}");
            assert!(!is_link(&app.join(name)), "{name} must not be a link");
            assert!(!app.join(name).exists(), "{name} left the app folder");
        }
        assert_eq!(fs::read(public.join("saves/New World/level.dat")).unwrap(), b"world");
        assert_eq!(fs::read(public.join("resourcepacks/pack.zip")).unwrap(), b"pack");
        assert_eq!(
            std::env::var_os("HORIZON_USER_DATA_DIR").as_deref(),
            Some(public.as_os_str())
        );
        assert_eq!(
            horizon_core::user_dirs::folder(&app, "saves"),
            public.join("saves")
        );
        // Private files and the game's resources never leave the app folder.
        assert!(app.join("resources/assets/stone.png").is_file());
        assert!(app.join("options.txt").is_file());
        assert!(!public.join("resources").exists());
        assert!(!public.join("options.txt").exists());
        assert!(!public.join("touch_skin").exists());

        assert_eq!(prepare(&app, &app, false), Outcome::Public(public.clone()));
        assert_eq!(fs::read(public.join("saves/New World/level.dat")).unwrap(), b"world");
        set_public_env(None);
    }

    #[test]
    fn merges_without_losing_either_side() {
        let root = scratch("merge");
        let app = app_home(&root);
        let public = root.join("storage/emulated/0/Horizon");
        fs::create_dir_all(public.join("saves/Same")).unwrap();
        fs::write(public.join("saves/Same/level.dat"), b"public").unwrap();
        fs::create_dir_all(public.join("saves/OnlyPublic")).unwrap();
        fs::create_dir_all(app.join("saves/Same")).unwrap();
        fs::write(app.join("saves/Same/level.dat"), b"app").unwrap();
        fs::create_dir_all(app.join("saves/OnlyApp")).unwrap();
        fs::write(app.join("saves/OnlyApp/level.dat"), b"app2").unwrap();
        fs::create_dir_all(app.join("saves/Copy")).unwrap();
        fs::write(app.join("saves/Copy/level.dat"), b"same").unwrap();
        fs::create_dir_all(public.join("saves/Copy")).unwrap();
        fs::write(public.join("saves/Copy/level.dat"), b"same").unwrap();

        prepare(&app, &app, false);
        assert_eq!(fs::read(public.join("saves/Same/level.dat")).unwrap(), b"public");
        assert_eq!(fs::read(public.join("saves/Same/level.dat.from-app-folder-1")).unwrap(), b"app");
        assert!(public.join("saves/OnlyPublic").is_dir());
        assert_eq!(fs::read(public.join("saves/OnlyApp/level.dat")).unwrap(), b"app2");
        assert!(!public.join("saves/Copy/level.dat.from-app-folder-1").exists());
        assert!(!app.join("saves").exists());
        set_public_env(None);
    }

    #[test]
    fn kept_private_uses_the_app_folder_and_brings_content_back() {
        let root = scratch("private");
        let app = app_home(&root);
        fs::create_dir_all(app.join("saves/W")).unwrap();
        assert_eq!(prepare(&app, &app, true), Outcome::Private);
        assert!(!is_link(&app.join("saves")));
        assert!(app.join("saves/W").is_dir());

        prepare(&app, &app, false);
        assert!(!is_link(&app.join("saves")));
        let public = root.join("storage/emulated/0/Horizon");
        fs::create_dir_all(public.join("saves/Later")).unwrap();
        assert_eq!(prepare(&app, &app, true), Outcome::Private);
        assert!(!is_link(&app.join("saves")));
        assert!(app.join("saves/W").is_dir());
        assert!(app.join("saves/Later").is_dir());
        assert!(std::env::var_os("HORIZON_USER_DATA_DIR").is_none());
    }

    #[test]
    fn leftover_link_is_removed_and_content_kept() {
        let root = scratch("leftover");
        let app = app_home(&root);
        let public = root.join("storage/emulated/0/Horizon");
        fs::create_dir_all(public.join("saves/W")).unwrap();
        fs::write(public.join("saves/W/level.dat"), b"world").unwrap();
        std::os::unix::fs::symlink(public.join("saves"), app.join("saves")).unwrap();
        assert_eq!(prepare(&app, &app, false), Outcome::Public(public.clone()));
        assert!(!is_link(&app.join("saves")));
        assert_eq!(fs::read(public.join("saves/W/level.dat")).unwrap(), b"world");
        set_public_env(None);
    }

    #[test]
    fn unwritable_public_folder_falls_back() {
        let root = scratch("fallback");
        let app = app_home(&root);
        fs::create_dir_all(app.join("saves/W")).unwrap();
        fs::write(root.join("storage/emulated/0/Horizon"), b"x").unwrap();
        assert_eq!(prepare(&app, &app, false), Outcome::Private);
        assert!(app.join("saves/W").is_dir());
    }

    #[test]
    fn shared_home_only_gets_nomedia() {
        let root = scratch("shared");
        let app = app_home(&root);
        let shared = root.join("storage/emulated/0/Horizon");
        fs::create_dir_all(shared.join("saves")).unwrap();
        assert_eq!(prepare(&shared, &app, false), Outcome::SharedHome);
        assert!(shared.join(".nomedia").is_file());
        assert!(shared.join("saves/.nomedia").is_file());
        assert!(!is_link(&shared.join("saves")));
    }

    #[test]
    fn server_list_moves_to_the_public_folder_with_saves() {
        let root = scratch("servers");
        let app = app_home(&root);
        fs::write(app.join("servers.dat"), b"server-list-from-app-folder").unwrap();
        fs::write(app.join("servers.dat_old"), b"older").unwrap();
        let public = root.join("storage/emulated/0/Horizon");
        assert_eq!(prepare(&app, &app, false), Outcome::Public(public.clone()));
        assert_eq!(fs::read(public.join("servers.dat")).unwrap(), b"server-list-from-app-folder");
        assert_eq!(fs::read(public.join("servers.dat_old")).unwrap(), b"older");
        assert!(!app.join("servers.dat").exists());
        // Back to the app folder: the list comes back too.
        assert_eq!(prepare(&app, &app, true), Outcome::Private);
        assert_eq!(fs::read(app.join("servers.dat")).unwrap(), b"server-list-from-app-folder");
        set_public_env(None);
    }

    #[test]
    fn server_list_already_split_keeps_the_fuller_list_and_the_other_copy() {
        let root = scratch("servers-split");
        let app = app_home(&root);
        let public = root.join("storage/emulated/0/Horizon");
        fs::create_dir_all(&public).unwrap();
        fs::write(app.join("servers.dat"), b"many servers saved before the move").unwrap();
        fs::write(public.join("servers.dat"), b"empty").unwrap();
        prepare(&app, &app, false);
        assert_eq!(fs::read(public.join("servers.dat")).unwrap(), b"many servers saved before the move");
        assert_eq!(fs::read(public.join("servers.dat.from-app-folder-1")).unwrap(), b"empty");
        set_public_env(None);
    }
}
