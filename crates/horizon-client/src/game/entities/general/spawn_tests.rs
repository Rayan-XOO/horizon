//! horizon-rust/horizon#18407: a mod spawns an entity from code (`LevelRef::spawn_entity`): a
//! declared general entity as a mod's `new Entity(type, level)`, `setPos` and
//! `Level.addFreshEntity` add one, or a mob through the mob path. The fixture mod declares a
//! saved and an unsaved type, ticks the saved one through its part, hears every join, and can
//! spawn from inside a part's tick (giving the new row its state in an attachment) or keep a
//! join out.
use super::*;
use crate::game::native_entity_refs::tests::with_game;
use horizon_client::chunk::Chunk;
use mod_api::{
    AttachmentType, EntityJoinLevelEvent, EntityPart, EntityRef, EntitySpawn, Flow,
    GeneralEntityCategory, GeneralEntityTickEvent, GeneralSavePolicy, Hooks, Holder, LevelRef,
    Registrar, ServerHost, SpawnBody, SpawnReason, WorldEpoch,
};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// The payload version the fixture declares its types at: a fresh row carries it.
const VERSION: u16 = 7;

/// A hull's own state, which the mod keeps in an attachment rather than in payload bytes.
static MASS: AttachmentType<i32> = AttachmentType {
    namespace: "mymod",
    name: "mass",
    default: || 0,
    codec: None,
    copy_on_death: false,
    sync: false,
};

/// A general spawn at rest.
fn general() -> EntitySpawn {
    EntitySpawn::new(SpawnBody::General)
}

/// What the fixture heard, in order.
#[derive(Clone, Default)]
struct Heard {
    /// Each `general_entity_tick`: the row id and the `MASS` it read.
    ticks: Arc<Mutex<Vec<(u32, i32)>>>,
    /// Each `entity_join_level`: id, kind and whether it came with a chunk.
    joins: Arc<Mutex<Vec<(u32, String, bool)>>>,
    /// Armed by a test: the next hull tick spawns one more hull from inside it.
    spawn_in_tick: Arc<AtomicBool>,
    /// What that spawn answered.
    spawned_in_tick: Arc<Mutex<Option<Option<EntityRef>>>>,
    /// Armed by a test: every join of a hull is kept out.
    refuse_joins: Arc<AtomicBool>,
}

/// The hull's behaviour: counts its ticks and, when armed, spawns another hull from its own tick
/// through the handle a mod calls.
struct Hull(Heard);

#[mod_api::horizon_part]
impl EntityPart for Hull {
    fn general_entity_tick(
        &self,
        host: &mut dyn ServerHost,
        event: &mut GeneralEntityTickEvent<'_>,
    ) {
        let mass = MASS.get(host, Holder::Entity(event.entity.id())).unwrap();
        self.0.ticks.lock().unwrap().push((event.entity.id(), mass));
        if self.0.spawn_in_tick.swap(false, Relaxed) {
            let level = host.level("minecraft:overworld").unwrap();
            let child = level.spawn_entity(host, "mymod:hull", [2.5, 64.0, 0.5], &general());
            // The new row's state goes in with it, in the same transaction.
            if let Some(child) = child {
                MASS.set(host, Holder::Entity(child.id()), 40).unwrap();
            }
            *self.0.spawned_in_tick.lock().unwrap() = Some(child);
        }
    }
}

struct Declare(Heard);

#[mod_api::__subscriptions]
impl Hooks for Declare {
    fn register(&self, r: &mut dyn Registrar, _: &mod_api::RegistrationContext) {
        for (path, save) in [
            ("hull", GeneralSavePolicy::Save),
            ("spark", GeneralSavePolicy::NoSave),
        ] {
            r.declare_general_entity(
                path,
                GeneralEntityCategory::Misc,
                1.0,
                1.0,
                save,
                true,
                8,
                3,
                VERSION,
                &[],
            )
            .unwrap();
        }
        r.entity_part("mymod:hull", Hull(self.0.clone()));
    }
    fn entity_join_level(
        &self,
        _: &mut dyn ServerHost,
        event: &mut EntityJoinLevelEvent<'_>,
    ) -> Flow {
        self.0.joins.lock().unwrap().push((
            event.entity,
            event.kind.into(),
            event.loaded_from_disk,
        ));
        if self.0.refuse_joins.load(Relaxed) && event.kind == "mymod:hull" {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

/// A server game with the fixture mod loaded and chunk (0, 0) in place; the registration phase
/// is scoped around it as `tick_tests.rs`' fixture scopes its own.
fn with_hulls(test: impl FnOnce(&mut Game<'_>, LevelRef, Heard)) {
    let heard = Heard::default();
    let declare = Declare(heard.clone());
    mod_platform::__private::initialize().expect("test registration requires the mod API runtime");
    let _phase = mod_api::__private::PhaseOwner::scope(mod_api::__private::ModPhase::Registration);
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("mymod", Box::new(declare))].into();
    mod_platform::testing::with_mods(mods, || {
        with_game(|game| {
            game.options.dedicated = Some(Vec::new());
            game.native_level_opened(crate::game::Dim::Overworld);
            game.build_registries();
            game.reset_entity_residency();
            game.world
                .chunks
                .insert((0, 0), std::sync::Arc::new(Chunk::empty(0, 0)));
            let _world = mod_api::__private::PhaseOwner::scope(mod_api::__private::ModPhase::World);
            let level = game.level(game.dim.id()).unwrap();
            test(game, level, heard)
        })
    });
}

/// One entity phase, as `tick_tests.rs` drives it.
fn tick(game: &mut Game<'_>) {
    game.tickets.update(None);
    game.begin_ordered_ticks();
    game.tick_general().unwrap();
}

/// The fresh entity is a row of its declared type where it was asked for, with the spawn's
/// velocity and rotation (the pitch clamped as `setXRot` clamps it), no payload bytes at the
/// declared version and a new UUID; it joins once as a fresh add and ticks through its part
/// from the next entity pass. A spawn at rest has no motion and yaw and pitch 0.
#[test]
#[ignore = "daily"]
fn a_spawned_general_entity_joins_and_ticks_with_its_motion() {
    with_hulls(|game, level, heard| {
        let mut spawn = general();
        spawn.velocity = [0.25, 0.5, -0.125];
        spawn.rotation = Some([135.0, 120.0]);
        let hull = game
            .level_spawn_entity(level, "mymod:hull", [0.5, 64.0, 0.25], &spawn)
            .expect("a declared type in a loaded chunk spawns");
        let rows = &game.resident_entities.general.rows;
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.id, hull.id());
        assert_eq!(general_type_catalog().key(row.type_slot), "mymod:hull");
        assert_eq!(row.position, Vec3::new(0.5, 64.0, 0.25));
        assert_eq!(row.velocity, Vec3::new(0.25, 0.5, -0.125));
        assert_eq!(row.rotation, [135.0, 90.0]);
        assert!(row.payload_bytes.is_empty());
        assert_eq!(row.payload_version, VERSION);
        assert_ne!(row.uuid, [0; 4]);
        assert_eq!(
            *heard.joins.lock().unwrap(),
            [(hull.id(), "mymod:hull".to_owned(), false)]
        );
        // The handle resolves the row it names.
        assert_eq!(game.entity_position(hull), Some([0.5, 64.0, 0.25]));
        assert_eq!(game.entity_rotation(hull), Some([135.0, 90.0]));
        tick(game);
        tick(game);
        assert_eq!(*heard.ticks.lock().unwrap(), [(hull.id(), 0), (hull.id(), 0)]);
        // A second spawn is its own entity, at rest.
        let other = game
            .level_spawn_entity(level, "mymod:hull", [1.5, 64.0, 0.5], &general())
            .unwrap();
        assert_ne!(other.id(), hull.id());
        let rows = &game.resident_entities.general.rows;
        assert_ne!(rows[0].uuid, rows[1].uuid);
        assert_eq!(rows[1].velocity, Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(rows[1].rotation, [0.0, 0.0]);
    });
}

/// A part's own tick spawns through the handle: the call runs inside the row's transaction, so
/// the handle comes back at once, the mod gives the new row its state in an attachment in the
/// same transaction, and the join is told at the root commit; the new row does not tick in the
/// pass that made it, and ticks from the next with the state it was given.
#[test]
#[ignore = "daily"]
fn a_part_tick_spawns_a_general_entity_that_keeps_its_attachment_state() {
    with_hulls(|game, level, heard| {
        let parent = game
            .level_spawn_entity(level, "mymod:hull", [0.5, 64.0, 0.5], &general())
            .unwrap();
        heard.spawn_in_tick.store(true, Relaxed);
        tick(game);
        let child = heard
            .spawned_in_tick
            .lock()
            .unwrap()
            .take()
            .expect("the armed tick ran")
            .expect("the spawn from the part's tick returns a handle");
        assert_eq!(*heard.ticks.lock().unwrap(), [(parent.id(), 0)]);
        assert!(
            game.resident_entities
                .general
                .rows
                .iter()
                .any(|row| row.id == child.id()),
            "the child is a row after the commit"
        );
        assert_eq!(
            heard.joins.lock().unwrap().last(),
            Some(&(child.id(), "mymod:hull".to_owned(), false))
        );
        tick(game);
        assert_eq!(
            *heard.ticks.lock().unwrap(),
            [(parent.id(), 0), (parent.id(), 0), (child.id(), 40)]
        );
    });
}

/// A `Save` type's spawned row saves with its chunk, at the declared version, and loads back as
/// itself; a `NoSave` type's spawned row writes no record.
#[test]
#[ignore = "daily"]
fn a_spawned_general_entity_saves_and_loads_by_its_save_policy() {
    with_hulls(|game, level, heard| {
        let hull = game
            .level_spawn_entity(level, "mymod:hull", [0.5, 64.0, 0.5], &general())
            .unwrap();
        game.level_spawn_entity(level, "mymod:spark", [1.5, 64.0, 0.5], &general())
            .unwrap();
        assert_eq!(game.resident_entities.general.rows.len(), 2);
        let uuid = game.resident_entities.general.rows[0].uuid;
        let mut chunks = game.entity_chunks(&HashSet::from([(0, 0)]), true);
        let (_, records) = chunks.remove(0);
        let ours: Vec<&Tag> = records
            .iter()
            .filter(|tag| {
                matches!(tag.get("id"), Some(Tag::String(id)) if id.to_string_lossy().starts_with("mymod:"))
            })
            .collect();
        assert_eq!(ours.len(), 1, "only the saved type writes a record");
        let saved = ours[0].clone();
        let record = record_from_compound(&saved).unwrap();
        assert_eq!(record.envelope.type_key, "mymod:hull");
        assert!(record.envelope.payload_bytes.is_empty());
        assert_eq!(record.envelope.payload_version, VERSION);
        assert_eq!(record.uuid, uuid);
        assert!(game.resident_entities.general.rows.is_empty());
        heard.joins.lock().unwrap().clear();
        game.load_listed("mymod:hull", None, None, saved).unwrap();
        let rows = &game.resident_entities.general.rows;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].uuid, uuid);
        assert_ne!(rows[0].id, hull.id(), "a reload is a new incarnation");
    });
}

/// `Living` is the mob path (`level_spawn_mob`) with the spawn's velocity and rotation set on
/// the mob; a kind that isn't a mob is refused there, a declared general type included.
#[test]
#[ignore = "daily"]
fn a_living_spawn_makes_a_mob_with_its_motion() {
    with_hulls(|game, level, heard| {
        let mut spawn = EntitySpawn::new(SpawnBody::Living {
            reason: SpawnReason::Command,
        });
        spawn.velocity = [0.0, 0.42, 0.0];
        spawn.rotation = Some([90.0, -30.0]);
        let cow = game
            .level_spawn_entity(level, "minecraft:cow", [0.5, 64.0, 0.5], &spawn)
            .expect("a mob in a loaded chunk spawns");
        assert_eq!(game.mobs.len(), 1);
        assert_eq!(game.mobs[0].id, cow.id());
        assert_eq!(game.entity_velocity(cow), Some([0.0, 0.42, 0.0]));
        assert_eq!(game.entity_rotation(cow), Some([90.0, -30.0]));
        assert!(game.resident_entities.general.rows.is_empty());
        assert_eq!(
            game.level_spawn_entity(level, "mymod:hull", [0.5, 64.0, 0.5], &spawn),
            None
        );
        assert_eq!(game.mobs.len(), 1);
        assert!(game.resident_entities.general.rows.is_empty());
        assert!(heard.joins.lock().unwrap().iter().all(|join| join.0 == cow.id()));
    });
}

/// Every refusal spawns nothing and tells no mod: for `General` a kind no mod declared as a
/// general entity (a vanilla kind and a mob among them), a position that isn't finite, out of
/// bounds or in an unloaded chunk, and a stale level; for every body an owner and a velocity or
/// rotation that isn't finite; and `Thrown`, which Horizon does not back yet.
#[test]
#[ignore = "daily"]
fn an_entity_spawn_refuses_wrong_kinds_and_bad_input() {
    with_hulls(|game, level, heard| {
        let at = [0.5, 64.0, 0.5];
        let stale = LevelRef::new(WorldEpoch::new(0), game.dim.key());
        let living = EntitySpawn::new(SpawnBody::Living {
            reason: SpawnReason::Command,
        });
        let mut owned = general();
        owned.owner = Some(EntityRef::new(level.epoch(), 1));
        let mut owned_mob = living.clone();
        owned_mob.owner = owned.owner;
        let mut fast = general();
        fast.velocity = [f64::INFINITY, 0.0, 0.0];
        let mut fast_mob = living.clone();
        fast_mob.velocity = fast.velocity;
        let mut turned = general();
        turned.rotation = Some([f32::NAN, 0.0]);
        let mut turned_mob = living.clone();
        turned_mob.rotation = turned.rotation;
        let snowball = mod_api::__private::item_key("minecraft:snowball").unwrap();
        let stack = mod_api::ItemStack::new(snowball, 1).unwrap();
        let thrown = EntitySpawn::new(SpawnBody::Thrown { item: stack });
        let g = general();
        let refused: [(&str, LevelRef, &str, [f64; 3], &EntitySpawn); 15] = [
            ("undeclared", level, "mymod:missing", at, &g),
            ("vanilla", level, "minecraft:item_display", at, &g),
            ("mob", level, "minecraft:cow", at, &g),
            ("nan", level, "mymod:hull", [f64::NAN, 64.0, 0.5], &g),
            ("bounds", level, "mymod:hull", [0.5, 20_000_000.0, 0.5], &g),
            ("bounds", level, "mymod:hull", [f64::from(i32::MAX), 64.0, 0.5], &g),
            ("unloaded", level, "mymod:hull", [1000.5, 64.0, 0.5], &g),
            ("stale", stale, "mymod:hull", at, &g),
            ("owner", level, "mymod:hull", at, &owned),
            ("owner, mob", level, "minecraft:cow", at, &owned_mob),
            ("velocity", level, "mymod:hull", at, &fast),
            ("velocity, mob", level, "minecraft:cow", at, &fast_mob),
            ("rotation", level, "mymod:hull", at, &turned),
            ("rotation, mob", level, "minecraft:cow", at, &turned_mob),
            ("thrown", level, "minecraft:snowball", at, &thrown),
        ];
        let next = game.next_entity;
        for (why, level, kind, pos, spawn) in refused {
            assert_eq!(game.level_spawn_entity(level, kind, pos, spawn), None, "{why}");
        }
        assert!(game.resident_entities.general.rows.is_empty());
        assert_eq!(game.mobs.len(), 0);
        assert!(heard.joins.lock().unwrap().is_empty());
        assert_eq!(game.next_entity, next, "a refusal takes no id");
    });
}

/// A mod that keeps the join out leaves nothing behind, and the call answers None.
#[test]
#[ignore = "daily"]
fn a_general_spawn_a_mod_keeps_out_answers_none() {
    with_hulls(|game, level, heard| {
        heard.refuse_joins.store(true, Relaxed);
        assert_eq!(
            game.level_spawn_entity(level, "mymod:hull", [0.5, 64.0, 0.5], &general()),
            None
        );
        assert!(game.resident_entities.general.rows.is_empty());
        assert_eq!(heard.joins.lock().unwrap().len(), 1);
    });
}
