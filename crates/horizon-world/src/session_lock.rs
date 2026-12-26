use std::{
    collections::HashSet,
    fs,
    io,
    path::{Component, Path, PathBuf},
    sync::{Mutex, OnceLock},
};

/// Worlds this process currently holds open. Used when the filesystem cannot
/// take an advisory lock (Android shared storage is FUSE and rejects flock),
/// so two threads in the same process still cannot open the same world twice.
fn held_worlds() -> &'static Mutex<HashSet<PathBuf>> {
    static HELD: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    HELD.get_or_init(|| Mutex::new(HashSet::new()))
}

fn held_guard() -> std::sync::MutexGuard<'static, HashSet<PathBuf>> {
    held_worlds().lock().unwrap_or_else(|poison| poison.into_inner())
}

/// Stable key for a world folder: canonical path when it exists, otherwise a
/// normalized path with "." and ".." folded away.
fn world_key(world: &Path) -> PathBuf {
    if let Ok(canon) = fs::canonicalize(world) {
        return canon;
    }
    let mut out = PathBuf::new();
    for comp in world.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        world.to_path_buf()
    } else {
        out
    }
}

fn reserve_world(key: &Path) -> bool {
    held_guard().insert(key.to_path_buf())
}

fn release_world(key: &Path) {
    held_guard().remove(key);
}

fn world_reserved(key: &Path) -> bool {
    held_guard().contains(key)
}

/// `DirectoryLock`: `session.lock` holds "\u{2603}" (UTF-16BE) under an exclusive
/// file lock for as long as the world is open, so two instances cannot share it.
pub struct SessionLock {
    file: fs::File,
    key: PathBuf,
}
impl Drop for SessionLock {
    /// `DirectoryLock.close`: release the lock, then close the file. Closing
    /// alone keeps the lock while any copy of the descriptor lives on, such as
    /// the one a process spawned on another thread holds until its `exec`.
    fn drop(&mut self) {
        let _ = unlock(&self.file);
        release_world(&self.key);
    }
}
/// The lock vanilla's `DirectoryLock` takes, `FileChannel.tryLock()`, is a POSIX
/// record lock (`fcntl`) on Unix. Rust's `File::try_lock` is `flock`, which Linux
/// keeps apart from it: a world open in vanilla would open in Horizon and the
/// reverse (#20841). Linux's open file description lock conflicts with Java's,
/// and unlike a plain `fcntl` lock it belongs to the opened file, not the
/// process, so a second [`SessionLock::acquire`] or an [`SessionLock::is_locked`]
/// probe in this process still sees it, and closing the probe doesn't drop it.
/// The `flock` is taken too, on the same descriptor: a Horizon built before this
/// takes only that one, and the OFD lock alone would not see it.
#[cfg(target_os = "linux")]
fn whole_file_lock(file: &fs::File, kind: nix::libc::c_int) -> nix::Result<()> {
    use nix::fcntl::{FcntlArg, fcntl};
    use nix::libc;
    let whole = libc::flock {
        l_type: kind as libc::c_short,
        l_whence: libc::SEEK_SET as libc::c_short,
        l_start: 0,
        l_len: 0,
        l_pid: 0,
    };
    fcntl(file, FcntlArg::F_OFD_SETLK(&whole)).map(drop)
}

#[derive(Debug)]
enum LockStatus {
    Acquired,
    Busy,
    /// The filesystem does not implement advisory locks (Android FUSE under
    /// /storage/emulated/0 returns ENOSYS, EOPNOTSUPP, EINVAL and similar).
    Unsupported,
    Failed(io::Error),
}

/// Errnos that mean "this filesystem cannot lock", not "someone else holds it".
/// EPERM=1, EACCES=13, EINVAL=22, ENOSYS=38, EOPNOTSUPP/ENOTSUP=95 on Linux and Android.
fn is_unsupported_lock_error(error: &io::Error) -> bool {
    if error.kind() == io::ErrorKind::Unsupported {
        return true;
    }
    #[cfg(unix)]
    {
        matches!(error.raw_os_error(), Some(1 | 13 | 22 | 38 | 95))
    }
    #[cfg(not(unix))]
    {
        false
    }
}

fn classify_try_lock(result: Result<(), fs::TryLockError>) -> LockStatus {
    match result {
        Ok(()) => LockStatus::Acquired,
        Err(fs::TryLockError::WouldBlock) => LockStatus::Busy,
        Err(fs::TryLockError::Error(error)) => {
            if error.kind() == io::ErrorKind::WouldBlock {
                LockStatus::Busy
            } else if is_unsupported_lock_error(&error) {
                LockStatus::Unsupported
            } else {
                LockStatus::Failed(error)
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn try_lock(file: &fs::File) -> LockStatus {
    use nix::errno::Errno;
    let ofd_held = match whole_file_lock(file, nix::libc::F_WRLCK) {
        Ok(()) => true,
        Err(Errno::EAGAIN | Errno::EACCES) => return LockStatus::Busy,
        Err(e) => {
            let error: io::Error = e.into();
            if is_unsupported_lock_error(&error) {
                // OFD locks are unavailable here; flock may still work.
                false
            } else {
                return LockStatus::Failed(error);
            }
        }
    };
    let status = classify_try_lock(file.try_lock());
    match status {
        LockStatus::Acquired => LockStatus::Acquired,
        // flock is missing, but the OFD lock was taken, so the world is locked.
        LockStatus::Unsupported if ofd_held => LockStatus::Acquired,
        other => {
            if ofd_held {
                let _ = whole_file_lock(file, nix::libc::F_UNLCK);
            }
            other
        }
    }
}
#[cfg(target_os = "linux")]
fn unlock(file: &fs::File) -> std::io::Result<()> {
    let ofd = whole_file_lock(file, nix::libc::F_UNLCK);
    let flock = file.unlock();
    match (ofd, flock) {
        (Err(e), _) => Err(e.into()),
        (Ok(()), Err(e)) => {
            // Unlocking a filesystem that never locked is not a failure.
            if is_unsupported_lock_error(&e) {
                Ok(())
            } else {
                Err(e)
            }
        }
        (Ok(()), Ok(())) => Ok(()),
    }
}
#[cfg(not(target_os = "linux"))]
fn try_lock(file: &fs::File) -> LockStatus {
    classify_try_lock(file.try_lock())
}
#[cfg(not(target_os = "linux"))]
fn unlock(file: &fs::File) -> std::io::Result<()> {
    match file.unlock() {
        Err(e) if is_unsupported_lock_error(&e) => Ok(()),
        other => other,
    }
}

#[cfg(test)]
thread_local! {
    static FORCE_UNSUPPORTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn lock_status(file: &fs::File) -> LockStatus {
    #[cfg(test)]
    if FORCE_UNSUPPORTED.with(|flag| flag.get()) {
        return LockStatus::Unsupported;
    }
    try_lock(file)
}

fn already_open(world: &Path) -> io::Error {
    io::Error::other(format!(
        "{} is already open in another instance",
        world.display()
    ))
}

/// Apply a filesystem lock result. On unsupported locks the in-process
/// reservation is the only guard, and it is already held by the caller.
fn accept_lock(world: &Path, status: LockStatus) -> io::Result<()> {
    match status {
        LockStatus::Acquired | LockStatus::Unsupported => Ok(()),
        LockStatus::Busy => Err(already_open(world)),
        LockStatus::Failed(error) => Err(error),
    }
}

impl SessionLock {
    pub fn file(&self) -> &fs::File {
        &self.file
    }

    fn open_file(path: &Path, create: bool) -> io::Result<fs::File> {
        match fs::symlink_metadata(path) {
            Ok(metadata) if !metadata.is_file() => {
                return Err(io::Error::other(format!(
                    "{} is not a regular session lock",
                    path.display()
                )));
            }
            Ok(_) => (),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(error) => return Err(error),
        }
        let mut options = fs::OpenOptions::new();
        options.write(true).create(create).truncate(false);
        // Also refuse a link substituted between the metadata check and open.
        horizon_core::no_follow::open(&options, path)
    }

    /// Lock an existing world session file without rewriting it or creating a name.
    pub fn acquire_existing(world: &Path) -> io::Result<Option<Self>> {
        let path = world.join("session.lock");
        let file = match Self::open_file(&path, false) {
            Ok(file) => file,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err),
        };
        let key = world_key(world);
        if !reserve_world(&key) {
            return Err(already_open(world));
        }
        if let Err(error) = accept_lock(world, lock_status(&file)) {
            release_world(&key);
            return Err(error);
        }
        Ok(Some(Self { file, key }))
    }

    pub fn acquire(world: &Path) -> io::Result<Self> {
        use std::io::Write;
        fs::create_dir_all(world)?;
        let path = world.join("session.lock");
        let mut file = Self::open_file(&path, true)?;
        let key = world_key(world);
        if !reserve_world(&key) {
            return Err(already_open(world));
        }
        if let Err(error) = accept_lock(world, lock_status(&file)) {
            release_world(&key);
            return Err(error);
        }
        let written = file
            .set_len(0)
            .and_then(|()| file.write_all(&[0x26, 0x03]))
            .and_then(|()| file.flush());
        if let Err(error) = written {
            let _ = unlock(&file);
            release_world(&key);
            return Err(error);
        }
        Ok(Self { file, key })
    }
    /// `DirectoryLock.isLocked`: another copy holds the world's `session.lock`.
    /// A world without the file is not locked; one whose file may not be opened
    /// is.
    pub fn is_locked(world: &Path) -> bool {
        let file = match Self::open_file(&world.join("session.lock"), false) {
            Ok(file) => file,
            Err(e) => return e.kind() == std::io::ErrorKind::PermissionDenied,
        };
        let key = world_key(world);
        match lock_status(&file) {
            LockStatus::Busy => true,
            LockStatus::Unsupported => world_reserved(&key),
            LockStatus::Failed(_) => false,
            // Take the probe's own lock back at once, as `SessionLock` does on drop.
            LockStatus::Acquired => {
                let _ = unlock(&file);
                world_reserved(&key)
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::SessionLock;
    use std::{fs, os::unix::fs::symlink};

    fn temp_world(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "horizon-session-lock-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        let world = dir.join("world");
        fs::create_dir_all(&world).unwrap();
        world
    }

    struct ForceUnsupported;
    impl ForceUnsupported {
        fn on() -> Self {
            super::FORCE_UNSUPPORTED.with(|flag| flag.set(true));
            Self
        }
    }
    impl Drop for ForceUnsupported {
        fn drop(&mut self) {
            super::FORCE_UNSUPPORTED.with(|flag| flag.set(false));
        }
    }

    #[test]
    fn session_lock_refuses_symlink_without_modifying_target() {
        let dir = std::env::temp_dir().join(format!(
            "horizon-session-lock-symlink-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let world = dir.join("world");
        fs::create_dir_all(&world).unwrap();
        let target = dir.join("important.txt");
        fs::write(&target, b"keep-me").unwrap();
        symlink(&target, world.join("session.lock")).unwrap();
        let outside = fs::File::options().write(true).open(&target).unwrap();
        outside.try_lock().unwrap();
        assert!(!SessionLock::is_locked(&world));
        drop(outside);
        assert!(SessionLock::acquire(&world).is_err());
        assert!(SessionLock::acquire_existing(&world).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"keep-me");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unsupported_lock_still_opens_the_world() {
        let world = temp_world("unsupported");
        let _force = ForceUnsupported::on();
        let lock = SessionLock::acquire(&world).expect("unsupported flock must not fail the open");
        assert!(SessionLock::is_locked(&world));
        drop(lock);
        assert!(!SessionLock::is_locked(&world));
        let again = SessionLock::acquire(&world).expect("drop must release the in-process guard");
        drop(again);
        let _ = fs::remove_dir_all(world.parent().unwrap());
    }

    #[test]
    fn unsupported_lock_blocks_second_open_in_this_process_until_drop() {
        let world = temp_world("double");
        let _force = ForceUnsupported::on();
        let first = SessionLock::acquire(&world).unwrap();
        match SessionLock::acquire(&world) {
            Ok(_) => panic!("second open of the same world must fail"),
            Err(error) => assert!(error.to_string().contains("already open in another instance")),
        }
        assert!(SessionLock::acquire_existing(&world).is_err());
        drop(first);
        let reopened = SessionLock::acquire_existing(&world).unwrap();
        assert!(reopened.is_some());
        drop(reopened);
        let _ = fs::remove_dir_all(world.parent().unwrap());
    }

    #[test]
    fn unsupported_errno_is_classified_as_unsupported() {
        for code in [1, 13, 22, 38, 95] {
            let error = std::io::Error::from_raw_os_error(code);
            assert!(super::is_unsupported_lock_error(&error), "errno {code}");
        }
        let busy = std::io::Error::from_raw_os_error(11);
        assert!(!super::is_unsupported_lock_error(&busy));
    }
}
