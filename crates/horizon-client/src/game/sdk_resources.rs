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
