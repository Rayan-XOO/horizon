//! `CommandStorage`: named compounds for `/data ... storage <id>`, kept per
//! namespace in the selected version's saved-data layout.
use crate::save;
use horizon_core::profile::GameProfile;
use horizon_world::nbt::{Compound, Tag};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommandStorage {
    /// namespace -> path -> contents.
    namespaces: BTreeMap<String, BTreeMap<String, Tag>>,
    dirty: bool,
}
fn split_id(id: &str) -> (&str, &str) {
    id.split_once(':').unwrap_or(("minecraft", id))
}
fn file(root: &Path, namespace: &str) -> PathBuf {
    if GameProfile::selected() == GameProfile::V1_21_11 {
        return root
            .join("data")
            .join(format!("command_storage_{namespace}.dat"));
    }
    root.join("data")
        .join(namespace)
        .join("command_storage.dat")
}
impl CommandStorage {
    /// Read each namespace's command storage under a world.
    pub fn load(root: &Path) -> Self {
        let mut s = Self::default();
        let Ok(dirs) = std::fs::read_dir(root.join("data")) else {
            return s;
        };
        for dir in dirs.flatten() {
            let name = dir.file_name().to_string_lossy().into_owned();
            let namespace = if GameProfile::selected() == GameProfile::V1_21_11 {
                let Some(namespace) = name
                    .strip_prefix("command_storage_")
                    .and_then(|n| n.strip_suffix(".dat"))
                else {
                    continue;
                };
                namespace.to_owned()
            } else {
                name
            };
            let Some(data) =
                save::read_dat(&file(root, &namespace)).and_then(|t| t.get("data").cloned())
            else {
                continue;
            };
            if let Some(Tag::Compound(contents)) = data.get("contents") {
                let map = contents
                    .iter()
                    .map(|(k, v)| (k.to_string_lossy(), v.clone()))
                    .collect();
                s.namespaces.insert(namespace, map);
            }
        }
        s
    }
    pub fn save(&mut self, root: &Path) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        for (namespace, map) in &self.namespaces {
            let contents: Compound = map
                .iter()
                .map(|(k, v)| (k.as_str().into(), v.clone()))
                .collect();
            if let Err(e) = save::write_dat(
                &file(root, namespace),
                Tag::compound([
                    (
                        "data",
                        Tag::compound([("contents", Tag::Compound(contents))]),
                    ),
                    (
                        "DataVersion",
                        Tag::Int(GameProfile::selected().data_version()),
                    ),
                ]),
            ) {
                log::warn!("command storage {namespace} was not written: {e}");
            }
        }
    }
    /// `get`: an empty compound when unset.
    pub fn get(&self, id: &str) -> Tag {
        let (ns, path) = split_id(id);
        self.namespaces
            .get(ns)
            .and_then(|m| m.get(path))
            .cloned()
            .unwrap_or_else(|| Tag::Compound(Compound::new()))
    }
    /// `set`: empty contents remove the entry.
    pub fn set(&mut self, id: &str, contents: Tag) {
        let (ns, path) = split_id(id);
        let empty = matches!(&contents, Tag::Compound(c) if c.is_empty());
        let map = self.namespaces.entry(ns.to_owned()).or_default();
        if empty {
            map.remove(path);
        } else {
            map.insert(path.to_owned(), contents);
        }
        self.dirty = true;
    }
    /// What an in-place edit of `get`'s compound leaves behind when no
    /// `set` follows: a command that changed the stored compound and then
    /// failed (`DataCommands.manipulateData` throws before `setData`). Only
    /// an id that is stored has a compound to edit; the storage is not
    /// marked for saving.
    pub fn set_unsaved(&mut self, id: &str, contents: Tag) {
        let (ns, path) = split_id(id);
        if let Some(stored) = self.namespaces.get_mut(ns).and_then(|m| m.get_mut(path)) {
            *stored = contents;
        }
    }
    /// Every stored id (`keys`).
    pub fn keys(&self) -> Vec<String> {
        self.namespaces
            .iter()
            .flat_map(|(ns, m)| m.keys().map(move |k| format!("{ns}:{k}")))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_world::nbt::parse_snbt;

    #[test]
    fn stores_per_namespace_and_persists() {
        if std::env::var_os("HORIZON_COMMAND_STORAGE_CHILD").is_none() {
            for version in ["26.3", "1.21.11"] {
                let status = std::process::Command::new(std::env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "command_storage::tests::stores_per_namespace_and_persists",
                        "--nocapture",
                    ])
                    .env("HORIZON_GAME_VERSION", version)
                    .env("HORIZON_COMMAND_STORAGE_CHILD", "1")
                    .status()
                    .unwrap();
                assert!(status.success(), "{version}");
            }
            return;
        }
        let dir = std::env::temp_dir().join(format!("hz-storage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut s = CommandStorage::default();
        assert_eq!(s.get("minecraft:x"), Tag::Compound(Compound::new()));
        s.set("minecraft:x", parse_snbt("{a:1}").unwrap().0);
        s.set("my:pack/y", parse_snbt("{b:[1,2]}").unwrap().0);
        s.save(&dir);
        let legacy = std::env::var("HORIZON_GAME_VERSION").as_deref() == Ok("1.21.11");
        let stored = save::read_dat(&dir.join(if legacy {
            "data/command_storage_my.dat"
        } else {
            "data/my/command_storage.dat"
        }))
        .expect("vanilla's namespace storage file");
        assert_eq!(
            stored.get("DataVersion"),
            Some(&Tag::Int(if legacy { 4671 } else { 5023 }))
        );
        let back = CommandStorage::load(&dir);
        assert_eq!(back.get("x"), parse_snbt("{a:1}").unwrap().0);
        assert_eq!(back.get("my:pack/y"), parse_snbt("{b:[1,2]}").unwrap().0);
        assert_eq!(back.keys(), vec!["minecraft:x", "my:pack/y"]);
        // A namespace added by vanilla must be discovered on the next load.
        save::write_dat(
            &dir.join(if legacy {
                "data/command_storage_external.dat"
            } else {
                "data/external/command_storage.dat"
            }),
            parse_snbt("{DataVersion:4671,data:{contents:{entry:{answer:42}}}}")
                .unwrap()
                .0,
        )
        .unwrap();
        assert_eq!(
            CommandStorage::load(&dir).get("external:entry"),
            parse_snbt("{answer:42}").unwrap().0
        );
        // Empty contents delete.
        let mut s = back;
        s.set("x", Tag::Compound(Compound::new()));
        assert_eq!(s.keys(), vec!["my:pack/y"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
