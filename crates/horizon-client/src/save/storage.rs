//! Saved-data paths and world generation settings for each save format.
use super::*;

pub(super) fn data_version() -> i32 {
    horizon_core::profile::GameProfile::selected().data_version()
}
pub(super) fn legacy_profile() -> bool {
    horizon_core::profile::GameProfile::selected() == horizon_core::profile::GameProfile::V1_21_11
}

/// `dimensions/<namespace>/<path>` inside a world folder.
pub fn dimension_dir(world: &Path, dimension: &str) -> PathBuf {
    dimension_dir_for(horizon_core::profile::GameProfile::selected(), world, dimension)
}
pub fn dimension_dir_for(
    profile: horizon_core::profile::GameProfile,
    world: &Path,
    dimension: &str,
) -> PathBuf {
    if profile == horizon_core::profile::GameProfile::V1_21_11 {
        match dimension {
            "minecraft:overworld" => return world.to_owned(),
            "minecraft:the_nether" => return world.join("DIM-1"),
            "minecraft:the_end" => return world.join("DIM1"),
            _ => {}
        }
    }
    let (namespace, path) = dimension
        .split_once(':')
        .unwrap_or(("minecraft", dimension));
    world.join("dimensions").join(namespace).join(path)
}
/// `SavedDataStorage`: namespaced in 26.3, directly under `data/` in 1.21.11.
pub fn saved_data_path(world: &Path, name: &str) -> PathBuf {
    saved_data_path_for(horizon_core::profile::GameProfile::selected(), world, name)
}
pub fn saved_data_path_for(
    profile: horizon_core::profile::GameProfile,
    world: &Path,
    name: &str,
) -> PathBuf {
    let name = if profile == horizon_core::profile::GameProfile::V1_21_11
        && name == "chunk_tickets"
    {
        "chunks"
    } else {
        name
    };
    let data = world.join("data");
    let data = if profile == horizon_core::profile::GameProfile::V1_21_11 {
        data
    } else {
        data.join("minecraft")
    };
    data.join(format!("{name}.dat"))
}
pub fn read_saved_data(world: &Path, name: &str) -> Option<Tag> {
    read_dat(&saved_data_path(world, name))?
        .get("data")
        .cloned()
}
/// The world's generator settings: world_gen_settings.dat (26.3) or
/// level.dat's Data.WorldGenSettings.
pub fn world_gen_settings(world: &Path) -> Option<Tag> {
    // A world still to be file-fixed has them in level.dat in an older shape: they are read as
    // the fixes would leave them, so the questions on opening it are the same ones.
    if legacy_profile() {
        return read_dat(&world.join("level.dat"))?
            .get("Data")?
            .get("WorldGenSettings")
            .cloned();
    }
    if let Ok(Some(settings)) = horizon_world::datafix::files::current_world_gen_settings(world) {
        return Some(settings);
    }
    read_saved_data(world, "world_gen_settings").or_else(|| {
        read_dat(&world.join("level.dat"))?
            .get("Data")?
            .get("WorldGenSettings")
            .cloned()
    })
}
pub fn write_saved_data(world: &Path, name: &str, data: Tag) -> Result<()> {
    if legacy_profile() && name == "world_gen_settings" {
        let mut root = read_dat(&world.join("level.dat"))
            .unwrap_or_else(|| Tag::compound([("Data", Tag::Compound(Compound::new()))]));
        let mut data = data;
        if let Tag::Compound(map) = &mut data
            && let Some(value) = map.remove(&"generate_structures".into())
        {
            map.insert("generate_features".into(), value);
        }
        if let Some(level) = root.get_mut("Data") {
            put(level, "WorldGenSettings", data);
            put(level, "DataVersion", Tag::Int(data_version()));
        }
        return write_dat(&world.join("level.dat"), root);
    }
    write_dat(
        &saved_data_path(world, name),
        Tag::compound([("data", data), ("DataVersion", Tag::Int(data_version()))]),
    )
}

pub(super) fn write_dat_as(path: &Path, tag: Tag, durable: bool) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let bytes = nbt::write_named(
        &NamedTag {
            name: "".into(),
            tag,
        },
        Limits::saved(),
    )
    .map_err(|e| e.to_string())?;
    let compressed = Compression::Gzip.encode(&bytes)?;
    let file = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data.dat");
    let temporary = path.with_file_name(format!("{file}_new"));
    if durable {
        write_synced(&temporary, &compressed)?;
    } else {
        fs::write(&temporary, compressed)?;
    }
    if path.exists() {
        let old = match file.strip_suffix(".dat") {
            Some(stem) => path.with_file_name(format!("{stem}.dat_old")),
            None => path.with_file_name(format!("{file}_old")),
        };
        // Util.safeReplaceFile: no backup, no replacement.
        fs::rename(path, old).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    fs::rename(temporary, path)?;
    if durable {
        sync_folder(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_core::profile::GameProfile::{Pinned, V1_21_11};

    #[test]
    fn ticket_storage_uses_the_1_21_11_saved_data_id() {
        let world = Path::new("/world");
        assert_eq!(
            saved_data_path_for(V1_21_11, world, "chunk_tickets"),
            world.join("data/chunks.dat")
        );
        assert_eq!(
            saved_data_path_for(Pinned, world, "chunk_tickets"),
            world.join("data/minecraft/chunk_tickets.dat")
        );
        assert_eq!(
            saved_data_path_for(V1_21_11, world, "stopwatches"),
            world.join("data/stopwatches.dat")
        );
    }
}
