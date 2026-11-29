//! The 1.21.11 level.dat codec. No 26.x file fixes run on this profile.
use super::*;

pub(super) fn read_level(level: &mut Level, data: &Tag) {
    level.difficulty = match number(data.get("Difficulty")).unwrap_or(2) {
        0 => "peaceful",
        1 => "easy",
        3 => "hard",
        _ => "normal",
    }
    .into();
    level.hardcore = number(data.get("hardcore")).unwrap_or(0) != 0;
    level.difficulty_locked = number(data.get("DifficultyLocked")).unwrap_or(0) != 0;
}

pub(super) fn write_level(level: &mut Level, dir: &Path, player: bool, upload: bool) -> Result<()> {
    fs::create_dir_all(dir)?;
    restore_level_dat(dir);
    let mut data =
        compound_or_empty(read_dat(&dir.join("level.dat")).and_then(|r| r.get("Data").cloned()));
    if data.get("WorldGenSettings").is_none() {
        write_world_gen_settings(dir, level.seed, WorldGen::default())?;
        let settings =
            world_gen_settings(dir).ok_or("missing 1.21.11 world generation settings")?;
        put(&mut data, "WorldGenSettings", settings);
    }
    if level.world_spawn.is_none() {
        level.world_spawn = level.spawn.map(|p| p.map(|v| v.floor() as i32));
    }
    let spawn = level.world_spawn.unwrap_or([0, 64, 0]);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    let difficulty = match level.difficulty.as_str() {
        "peaceful" => 0,
        "easy" => 1,
        "hard" => 3,
        _ => 2,
    };
    for (key, value) in [
        ("DataVersion", Tag::Int(4671)),
        (
            "Version",
            Tag::compound([
                ("Name", string("1.21.11")),
                ("Id", Tag::Int(4671)),
                ("Snapshot", Tag::Byte(0)),
                ("Series", string("main")),
            ]),
        ),
        ("version", Tag::Int(19133)),
        ("LevelName", string(&level.name)),
        ("GameType", Tag::Int(level.mode())),
        ("Time", Tag::Long(level.time)),
        ("DayTime", Tag::Long(level.day_time)),
        ("LastPlayed", Tag::Long(now)),
        (
            "spawn",
            Tag::compound([
                ("pos", Tag::IntArray(spawn.to_vec())),
                ("dimension", string("minecraft:overworld")),
                ("yaw", Tag::Float(level.world_spawn_angle[0].to_bits())),
                ("pitch", Tag::Float(level.world_spawn_angle[1].to_bits())),
            ]),
        ),
        ("Difficulty", Tag::Byte(difficulty)),
        (
            "DifficultyLocked",
            Tag::Byte(i8::from(level.difficulty_locked)),
        ),
        ("hardcore", Tag::Byte(i8::from(level.hardcore))),
        ("initialized", Tag::Byte(1)),
        ("clearWeatherTime", Tag::Int(level.weather.clear_time)),
        ("rainTime", Tag::Int(level.weather.rain_time)),
        ("thunderTime", Tag::Int(level.weather.thunder_time)),
        ("raining", Tag::Byte(i8::from(level.weather.raining))),
        ("thundering", Tag::Byte(i8::from(level.weather.thundering))),
    ] {
        put(&mut data, key, value);
    }
    if let Some(allow) = level.allow_commands {
        put(&mut data, "allowCommands", Tag::Byte(i8::from(allow)));
    }
    let rules = Tag::compound(level.game_rules.iter().map(|(name, &value)| {
        let tag = if INT_RULES.contains(&name.as_str()) {
            Tag::Int(value)
        } else {
            Tag::Byte(i8::from(value != 0))
        };
        (JavaString::from(format!("minecraft:{name}").as_str()), tag)
    }));
    put(&mut data, "game_rules", rules);
    if data.get("DragonFight").is_none() {
        put(
            &mut data,
            "DragonFight",
            Tag::compound([
                ("NeedsStateScanning", Tag::Byte(1)),
                ("DragonKilled", Tag::Byte(0)),
                ("PreviouslyKilled", Tag::Byte(0)),
            ]),
        );
    }
    if data.get("DataPacks").is_none() {
        put(
            &mut data,
            "DataPacks",
            Tag::compound([
                ("Enabled", Tag::List(vec![string("vanilla")])),
                (
                    "Disabled",
                    Tag::List(
                        [
                            "minecart_improvements",
                            "redstone_experiments",
                            "trade_rebalance",
                        ]
                        .iter()
                        .map(|s| string(s))
                        .collect(),
                    ),
                ),
            ]),
        );
    }
    if let Some((enabled, disabled)) = &level.data_packs {
        let list = |ids: &[String]| Tag::List(ids.iter().map(|s| string(s)).collect());
        put(
            &mut data,
            "DataPacks",
            Tag::compound([("Enabled", list(enabled)), ("Disabled", list(disabled))]),
        );
    }
    if !level.enabled_features.is_empty() {
        put(
            &mut data,
            "enabled_features",
            Tag::List(level.enabled_features.iter().map(|s| string(s)).collect()),
        );
    }
    if player && !upload {
        level.ensure_player_uuid();
        put(&mut data, "Player", level.player_tag());
        level.write_player(dir)?;
    }
    write_dat(&dir.join("level.dat"), Tag::compound([("Data", data)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worlds_roundtrip_in_each_profiles_format() {
        // Each process selects one profile; no environment mutation races the other tests.
        if std::env::var_os("HORIZON_SAVE_PROFILE_CHILD").is_none() {
            for version in ["26.3", "1.21.11"] {
                let status = std::process::Command::new(std::env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "save::legacy_1211::tests::worlds_roundtrip_in_each_profiles_format",
                        "--nocapture",
                    ])
                    .env("HORIZON_GAME_VERSION", version)
                    .env("HORIZON_SAVE_PROFILE_CHILD", "1")
                    .status()
                    .unwrap();
                assert!(status.success(), "{version}");
            }
            return;
        }
        let dir = std::env::temp_dir().join(format!("horizon-profile-save-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut level = Level {
            name: "Roundtrip".into(),
            seed: -123456789,
            time: 4000,
            day_time: 7000,
            world_spawn: Some([12, 90, -34]),
            position: Some([12.5, 91.0, -33.5]),
            difficulty: "hard".into(),
            difficulty_locked: true,
            creative: true,
            inventory: vec![(0, "minecraft:diamond".into(), 7, 0)],
            ..Level::default()
        };
        level.game_rules.insert("keep_inventory".into(), 1);
        let options = WorldGen {
            preset: WorldPreset::Flat,
            structures: false,
            bonus_chest: true,
        };
        write_world_gen_settings(&dir, level.seed, options).unwrap();
        upgrade_older_world(&dir).unwrap();
        level.write(&dir).unwrap();
        let before = fs::read(dir.join("level.dat")).unwrap();
        upgrade_older_world(&dir).unwrap();
        migrate_legacy(&dir).unwrap();
        assert_eq!(fs::read(dir.join("level.dat")).unwrap(), before);
        let saved = read_dat(&dir.join("level.dat")).unwrap();
        let data = saved.get("Data").unwrap();
        let expected_version = if legacy_profile() { 4671 } else { 5023 };
        assert_eq!(data.get("DataVersion"), Some(&Tag::Int(expected_version)));
        let board = Tag::compound([("display", string("roundtrip"))]);
        write_saved_data(&dir, "scoreboard", board.clone()).unwrap();
        let board_file = dir.join(if legacy_profile() {
            "data/scoreboard.dat"
        } else {
            "data/minecraft/scoreboard.dat"
        });
        let saved_board = read_dat(&board_file).unwrap();
        assert_eq!(saved_board.get("data"), Some(&board));
        assert_eq!(
            saved_board.get("DataVersion"),
            Some(&Tag::Int(expected_version))
        );
        let updated = Tag::compound([("display", string("updated externally"))]);
        write_dat(
            &board_file,
            Tag::compound([
                ("DataVersion", Tag::Int(expected_version)),
                ("data", updated.clone()),
            ]),
        )
        .unwrap();
        assert_eq!(read_saved_data(&dir, "scoreboard"), Some(updated));
        if legacy_profile() {
            assert!(data.get("WorldGenSettings").is_some());
            assert_eq!(data.get("Difficulty"), Some(&Tag::Byte(3)));
            assert!(data.get("game_rules").is_some());
            assert!(data.get("Player").is_some());
            assert_eq!(
                data.get("DragonFight")
                    .and_then(|t| t.get("NeedsStateScanning")),
                Some(&Tag::Byte(1))
            );
            assert!(!dir.join("data/minecraft/world_gen_settings.dat").exists());
            assert_eq!(dimension_dir(&dir, "minecraft:overworld"), dir);
            assert_eq!(
                dimension_dir(&dir, "minecraft:the_nether"),
                dir.join("DIM-1")
            );
            assert_eq!(dimension_dir(&dir, "minecraft:the_end"), dir.join("DIM1"));
        } else {
            assert!(data.get("WorldGenSettings").is_none());
            assert!(data.get("difficulty_settings").is_some());
            assert!(dir.join("data/minecraft/world_gen_settings.dat").is_file());
        }
        let back = Level::read(&dir).unwrap();
        assert_eq!(
            (back.seed, back.time, back.day_time),
            (-123456789, 4000, 7000)
        );
        assert_eq!(back.world_spawn, Some([12, 90, -34]));
        assert_eq!(back.position, Some([12.5, 91.0, -33.5]));
        assert_eq!(back.difficulty, "hard");
        assert!(back.difficulty_locked);
        assert_eq!(back.game_rule("keep_inventory"), 1);
        assert_eq!(back.inventory, vec![(0, "minecraft:diamond".into(), 7, 0)]);
        assert_eq!(WorldGen::read(&dir), Some(options));
        let current_chunk = NamedTag {
            name: "".into(),
            tag: Tag::compound([("DataVersion", Tag::Int(expected_version))]),
        };
        assert!(!record_is_old(&current_chunk));
        fs::remove_dir_all(dir).unwrap();
    }
}
