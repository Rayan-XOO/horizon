//! Byte lookups in the active resource overlay. The root includes enabled
//! mod assets and applies the selected and downloaded packs' precedence.
use horizon_mod_sdk::wire::{RESOURCE_LIST, RESOURCE_READ};
use horizon_mods::content::{MAX_FILE, check_path};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

const MAX_NAMES: usize = 4096;
const MAX_ID_BYTES: usize = 512;

pub(super) fn lookup(root: &Path, kind: u32, query: &[u8]) -> Vec<u8> {
    if query.len() > MAX_ID_BYTES + 8 {
        return Vec::new();
    }
    match kind {
        RESOURCE_READ => {
            let bytes = postcard::from_bytes::<&str>(query)
                .ok()
                .and_then(|id| read(root, id));
            postcard::to_allocvec(&bytes).unwrap_or_default()
        }
        RESOURCE_LIST => {
            let ids = postcard::from_bytes::<(&str, &str)>(query)
                .map(|(ns, directory)| list(root, ns, directory))
                .unwrap_or_default();
            postcard::to_allocvec(&ids).unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

fn asset_path(namespace: &str, path: &str) -> Option<PathBuf> {
    if namespace.contains('/') || namespace.len() + path.len() >= MAX_ID_BYTES {
        return None;
    }
    let relative = format!("assets/{namespace}/{path}");
    check_path(&relative).ok()?;
    Some(relative.into())
}

fn read(root: &Path, id: &str) -> Option<Vec<u8>> {
    let (ns, path) = id.split_once(':')?;
    let file = root.join(asset_path(ns, path)?);
    let meta = fs::metadata(&file).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    File::open(file)
        .ok()?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_FILE).then_some(bytes)
}

fn list(root: &Path, namespace: &str, directory: &str) -> Vec<String> {
    // Validate a child path first so the empty directory can name the namespace root.
    let Some(marker) = asset_path(
        namespace,
        &format!(
            "{directory}{}_",
            if directory.is_empty() { "" } else { "/" }
        ),
    ) else {
        return Vec::new();
    };
    let mut dirs = vec![(root.join(marker.parent().unwrap()), directory.to_owned())];
    let mut names = BTreeSet::new();
    while let Some((dir, prefix)) = dirs.pop() {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let path = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            if asset_path(namespace, &path).is_none() {
                continue;
            }
            let Ok(meta) = fs::metadata(entry.path()) else {
                continue;
            };
            if meta.is_dir() {
                dirs.push((entry.path(), path));
            } else if meta.is_file() {
                names.insert(format!("{namespace}:{path}"));
                if names.len() > MAX_NAMES {
                    names.pop_last();
                }
            }
        }
    }
    names.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct Root(PathBuf);

    impl Root {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let root = std::env::temp_dir().join(format!(
                "horizon-sdk-resources-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Self(root)
        }

        fn write(&self, path: &str, bytes: &[u8]) {
            let file = self.0.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, bytes).unwrap();
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn resource_reads_reach_the_mod_in_the_sdk_wire_format() {
        let root = Root::new();
        let id = "demo:animations/player.animation.json";
        let clip = b"{\"frames\":[0,1]}";
        root.write("assets/demo/animations/player.animation.json", clip);
        let query = postcard::to_allocvec(id).unwrap();
        let bytes = lookup(&root.0, RESOURCE_READ, &query);
        assert_eq!(
            postcard::from_bytes::<Option<Vec<u8>>>(&bytes).unwrap(),
            Some(clip.to_vec())
        );
        let missing = lookup(
            &root.0,
            RESOURCE_READ,
            &postcard::to_allocvec("demo:missing.json").unwrap(),
        );
        assert_eq!(
            postcard::from_bytes::<Option<Vec<u8>>>(&missing).unwrap(),
            None
        );
    }

    #[test]
    fn resource_lookups_cannot_leave_the_resource_root() {
        let root = Root::new();
        root.write("secret.txt", b"private");
        root.write("assets/demo/clip.json", b"{}");
        for id in [
            "demo:../secret.txt",
            "demo:../../secret.txt",
            "de/mo:clip.json",
        ] {
            let bytes = lookup(&root.0, RESOURCE_READ, &postcard::to_allocvec(id).unwrap());
            assert_eq!(
                postcard::from_bytes::<Option<Vec<u8>>>(&bytes).unwrap(),
                None
            );
        }
        let names = lookup(
            &root.0,
            RESOURCE_LIST,
            &postcard::to_allocvec(&("demo", "")).unwrap(),
        );
        assert_eq!(
            postcard::from_bytes::<Vec<String>>(&names).unwrap(),
            ["demo:clip.json"]
        );
    }

    #[test]
    fn resource_lists_are_sorted_recursive_and_capped() {
        let root = Root::new();
        root.write("assets/demo/animations/wave.json", b"{}");
        root.write("assets/demo/animations/arm/pulse.json", b"{}");
        root.write("assets/demo/clip.json", b"{}");
        root.write("assets/other/clip.json", b"{}");
        let all = lookup(
            &root.0,
            RESOURCE_LIST,
            &postcard::to_allocvec(&("demo", "")).unwrap(),
        );
        assert_eq!(
            postcard::from_bytes::<Vec<String>>(&all).unwrap(),
            [
                "demo:animations/arm/pulse.json",
                "demo:animations/wave.json",
                "demo:clip.json"
            ]
        );
        let one = lookup(
            &root.0,
            RESOURCE_LIST,
            &postcard::to_allocvec(&("demo", "animations")).unwrap(),
        );
        assert_eq!(
            postcard::from_bytes::<Vec<String>>(&one).unwrap(),
            [
                "demo:animations/arm/pulse.json",
                "demo:animations/wave.json"
            ]
        );

        for index in 0..MAX_NAMES + 5 {
            root.write(&format!("assets/bulk/{index:05}.txt"), b"x");
        }
        let bulk = lookup(
            &root.0,
            RESOURCE_LIST,
            &postcard::to_allocvec(("bulk", "")).unwrap(),
        );
        let names = postcard::from_bytes::<Vec<String>>(&bulk).unwrap();
        assert_eq!(names.len(), MAX_NAMES);
        assert_eq!(names.first().unwrap(), "bulk:00000.txt");
        assert_eq!(names.last().unwrap(), "bulk:04095.txt");
    }

    #[test]
    fn an_oversized_resource_is_not_read() {
        let root = Root::new();
        let file = root.0.join("assets/demo/large.bin");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::File::create(&file)
            .unwrap()
            .set_len(MAX_FILE + 1)
            .unwrap();
        let bytes = lookup(
            &root.0,
            RESOURCE_READ,
            &postcard::to_allocvec("demo:large.bin").unwrap(),
        );
        assert_eq!(
            postcard::from_bytes::<Option<Vec<u8>>>(&bytes).unwrap(),
            None
        );
    }
}
