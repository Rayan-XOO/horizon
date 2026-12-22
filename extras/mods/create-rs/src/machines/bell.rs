//! The Peculiar Bell and the Haunted Bell (`PeculiarBellBlock`, `HauntedBellBlock`, `AbstractBellBlock`,
//! `HauntedBellPulser`, `SoulPulseEffect`): bells made from vanilla's bell block (it rings when hit
//! or powered) with Create's models. A peculiar bell placed over soul fire or a soul campfire becomes
//! a haunted one, and a player holding a haunted bell sees where a mob could spawn nearby. The rules
//! are `create_kinetics::rules::bell`; this is the glue.
//!
//! Known differences from Create, for the README:
//! - The blocks are declared on vanilla's `minecraft:bell` template with Create's stand (`bell_base`) in
//!   the chunk mesh. The engine gives vanilla's bell entity only to `minecraft:bell`, so the bell itself
//!   (`AllPartialModels.PECULIAR_BELL`/`HAUNTED_BELL`) is drawn from this module's block entity as
//!   `BellRenderer` does, swinging for 74 ticks after a ring. A bell placed before the block entity
//!   existed has none: break and place it again.
//! - **The ring** (`AbstractBellBlock.ring`, `playSound`): the game's `bell_ring` hook (a level host only, no player or
//!   direction) is answered for the two Create bells by cancelling vanilla's ring, which would play vanilla's bell sound;
//!   the ring is done a tick later from `level_tick_post`: block event 1 with the swing's direction (the one of the two
//!   allowed that points at the player who hit it, the facing's for redstone), `peculiar_bell_use` (2, 0.94) or
//!   `haunted_bell_use` (4, 1). A ring whose bell isn't found at the position in the dimension that ticks first is
//!   dropped after a few ticks; two bells at one position in two dimensions could be confused.
//! - **The Haunted Bell's block entity** (`HauntedBellBlockEntity`): it refuses a ring for 65 ticks after the last, sends
//!   a pulse within 10 blocks when it rings (`HauntedBellPulser.sendPulse`: dust at each dark spot to everyone near, once,
//!   where Create draws soul particles and an outline in layers) and for the next 20 ticks throws a soul particle up from
//!   a quarter of the ticks, with a quiet `soul_escape` now and then (`effectTicks`). The ringing state isn't saved: a
//!   reload lets it ring at once.
//! - The pulse of a held bell (`SoulPulseEffect`) is sent to the holder only, as dust at each dark spot (a free
//!   spot with a solid floor and no block light) every 8 ticks within 3 blocks; Create draws
//!   soul particles and a perimeter outline in layers outward.
//! - A bell becomes haunted when it is placed over soul fire or a soul campfire: not when soul
//!   fire is lit under one later (`updateShape`), and the Haunted Bell has no `HauntedBellMovementBehaviour`
//!   on contraptions.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use create_kinetics::rules::bell::{self as rules, Pulser, Spot};
use create_kinetics::rules::drill::is_air;
use create_kinetics::Dir;
use crate::compat::{
    BlockEntityEvent, BlockEntitySubmitEvent, BlockEntityUpdateTagEvent, Compound, EquipmentSlot, Hooks, Host,
    LevelTickPostEvent, ParticleOptions, ParticleType, PlaceBlockEvent, PlayerTickEvent, RandomSource,
    StandaloneModelsEvent, Tag,
};

use crate::util;

struct Bells;

/// The block entity's keys: the direction of the last ring (its index in `Dir::ALL`, -1 for none) and the game time it began.
const RING_DIR: &str = "RingDirection";
const RANG_AT: &str = "RangAt";

/// `AllPartialModels.PECULIAR_BELL` and `HAUNTED_BELL`: the bell that `BellRenderer` draws.
fn bell_model(bell: rules::Bell) -> &'static str {
    match bell {
        rules::Bell::Peculiar => "create:block/peculiar_bell",
        rules::Bell::Haunted => "create:block/haunted_bell",
    }
}

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Bells)
}

/// Each player holding a haunted bell, and where its warm-up is.
static PULSERS: Mutex<BTreeMap<u128, (Pulser, i64)>> = Mutex::new(BTreeMap::new());

fn lock<T>(m: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A ring that vanilla's bell would have made, taken over: where, who hit it, and how many level ticks it has waited to be found.
struct Ring {
    pos: [i32; 3],
    player: Option<u128>,
    waited: u8,
}

static RINGS: Mutex<Vec<Ring>> = Mutex::new(Vec::new());
/// When each haunted bell last rang (game time), by dimension and position.
static LAST: Mutex<Option<HashMap<(String, [i32; 3]), i64>>> = Mutex::new(None);
/// The ticks of soul effects each haunted bell has left.
static EFFECTS: Mutex<Option<HashMap<(String, [i32; 3]), i32>>> = Mutex::new(None);

/// How many level ticks a ring waits for the dimension that holds its bell before it is let go.
const RING_WAIT: u8 = 12;
/// `SoundSource.BLOCKS`.
const BLOCKS: usize = 4;

/// The game's `bell_ring` hook: a bell at `event.pos` is about to ring. A Create bell is the vanilla bell block with another
/// name, so the block is read by its key against the two bells' default states; its ring is cancelled and queued for
/// `level_tick_post`, which has a host to play the bell's own sound.
pub fn bell_ring(level: &dyn mod_api::LevelHost, event: &mut mod_api::BellRingEvent) -> mod_api::Flow {
    let pos = [event.pos.x, event.pos.y, event.pos.z];
    let Some(block) = level.block_state(pos).map(|state| state.block()) else {
        return mod_api::Flow::Continue;
    };
    let ours = [rules::PECULIAR_BELL, rules::HAUNTED_BELL]
        .into_iter()
        .any(|name| level.block_state_id(name).is_some_and(|state| state.block() == block));
    if !ours {
        return mod_api::Flow::Continue;
    }
    lock(&RINGS).push(Ring { pos, player: event.player, waited: 0 });
    mod_api::Flow::Cancel
}

/// `AbstractBellBlock.ring` for a ring `bell_ring` took over, in the dimension that holds the bell: false when the bell isn't here.
fn do_ring(host: &mut dyn Host, dimension: &str, ring: &Ring, now: i64) -> bool {
    let block = host.block(ring.pos);
    let Some(bell) = rules::bell_of(&block) else {
        return false;
    };
    let key = (dimension.to_owned(), ring.pos);
    let since = lock(&LAST).as_ref().and_then(|last| last.get(&key)).map(|rung| now - rung);
    // `HauntedBellBlockEntity.ring`: still ringing, nothing happens (the click is taken all the same).
    if !rules::can_ring(bell, since) {
        return true;
    }
    lock(&LAST).get_or_insert_with(HashMap::new).insert(key.clone(), now);
    // The swing: block event 1 with the direction, as `BellBlockEntity.onHit` queues it.
    let facing = util::facing(&*host, ring.pos, "facing").unwrap_or(Dir::North);
    let attachment = host.block_property(ring.pos, "attachment").unwrap_or_default();
    let toward = ring.player.and_then(|uuid| host.server_players().into_iter().find(|p| p.uuid == uuid)).map(|player| {
        [player.position[0] - (f64::from(ring.pos[0]) + 0.5), player.position[2] - (f64::from(ring.pos[2]) + 0.5)]
    });
    let direction = rules::swing_direction(&attachment, facing, toward);
    if let Some(level) = host.level(dimension) {
        if let Some(state) = host.new_host().block_state_id(&block) {
            level.block_event(host.new_server(), ring.pos, state.block(), 1, direction as i32);
        }
    }
    // `AbstractBellBlockEntity.ring`: the block entity swings the drawn bell (`BellRenderer`).
    host.change_mod_block_entity(ring.pos, &mut |entity| {
        entity.nbt.insert(RING_DIR.into(), Tag::Int(direction as i32));
        entity.nbt.insert(RANG_AT.into(), Tag::Long(now));
    });
    host.block_entity_sync(ring.pos);
    let (sound, volume, pitch) = rules::ring_sound(bell);
    util::create_sound_at(host, sound, ring.pos, volume, pitch);
    if bell == rules::Bell::Haunted {
        // `HauntedBellPulser.sendPulse(.., DISTANCE, false)` and `effectTicks = EFFECT_TICKS`.
        for at in dark_spots(host, ring.pos, rules::RING_PULSE_DISTANCE) {
            host.send_particles(&ParticleOptions::dust([0.3, 0.9, 1.0], 0.6), None, at, [0.0; 3], 0.0, 1);
        }
        lock(&EFFECTS).get_or_insert_with(HashMap::new).insert(key, rules::EFFECT_TICKS);
    }
    true
}

/// `HauntedBellBlockEntity.tick`'s effect for each haunted bell of `dimension` that has ticks left.
fn effects(host: &mut dyn Host, dimension: &str) {
    let due: Vec<[i32; 3]> = {
        let mut guard = lock(&EFFECTS);
        let Some(effects) = guard.as_mut() else {
            return;
        };
        let mut due = Vec::new();
        effects.retain(|(dim, pos), left| {
            if dim != dimension {
                return true;
            }
            *left -= 1;
            due.push(*pos);
            *left > 0
        });
        due
    };
    for pos in due {
        // `if (rand.nextFloat() > 0.25f) return;`, then the particle's four rolls and the sound's three.
        let rolls = host.level_random(dimension).and_then(|random| {
            if random.next_float() > 0.25 {
                return None;
            }
            Some([(); 7].map(|()| random.next_float()))
        });
        let Some(r) = rolls else {
            continue;
        };
        let (at, motion) = rules::soul_particle(pos, [r[0], r[1], r[2], r[3]].map(f64::from));
        host.send_particles(&ParticleOptions::simple(ParticleType::Soul), None, at, motion, 1.0, 0);
        let (volume, pitch) = rules::soul_escape(r[4], r[5], r[6]);
        if volume > 0.0 {
            host.play_sound("minecraft:particle.soul_escape", util::centre(pos), BLOCKS, volume, pitch);
        }
    }
}

/// `SoulPulseEffect`'s spots: where a mob could spawn in the dark within `distance` of `centre` (a free spot with free air
/// above, a solid floor and no block light), as the points to show.
fn dark_spots(host: &mut dyn Host, centre: [i32; 3], distance: i32) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for offset in rules::pulse_offsets(distance) {
        let pos = [centre[0] + offset[0], centre[1] + offset[1], centre[2] + offset[2]];
        let free = is_air(&host.block(pos));
        let above_free = free && is_air(&host.block([pos[0], pos[1] + 1, pos[2]]));
        let below_solid = free && solid(&host.block([pos[0], pos[1] - 1, pos[2]]));
        let light = if free && above_free && below_solid { host.light(pos).0 } else { 0 };
        if rules::spot(free, above_free, below_solid, light) == Spot::Dark {
            out.push([f64::from(pos[0]) + 0.5, f64::from(pos[1]) + 0.1, f64::from(pos[2]) + 0.5]);
        }
    }
    out
}

fn solid(block: &str) -> bool {
    !is_air(block) && !block.ends_with("water") && !block.ends_with("lava")
}

impl Hooks for Bells {
    fn standalone_models(&self, event: &mut StandaloneModelsEvent<'_>) {
        for bell in [rules::Bell::Peculiar, rules::Bell::Haunted] {
            event.models.push(bell_model(bell).to_owned());
        }
    }

    /// `PeculiarBellBlockEntity`, `HauntedBellBlockEntity`: no vanilla bell entity comes with the template for another
    /// block's name, so the bell's body is drawn from this one.
    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        rules::bell_of(event.block).map(|_| (event.block.to_owned(), Compound::new()))
    }

    /// `AbstractBellBlockEntity.write` for the client: both keys always, so a client never keeps a stale ring.
    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        rules::bell_of(&event.entity.id)?;
        let nbt = &event.entity.nbt;
        let mut tag = Compound::new();
        let direction = match util::get(nbt, RING_DIR) {
            Some(Tag::Int(index)) => *index,
            _ => -1,
        };
        tag.insert(RING_DIR.into(), Tag::Int(direction));
        tag.insert(RANG_AT.into(), Tag::Long(util::long(nbt, RANG_AT)));
        Some(tag)
    }

    /// `BellRenderer.renderSafe`: the bell turned with its facing (a quarter more on a wall), swinging while it rings.
    fn block_entity_submit(&self, host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
        let Some(bell) = rules::bell_of(event.block) else {
            return;
        };
        let facing = host.block_state_property(event.state, "facing").and_then(Dir::from_name).unwrap_or(Dir::North);
        let attachment = host.block_state_property(event.state, "attachment").unwrap_or("floor");
        let nbt = &event.entity.nbt;
        let direction = match util::get(nbt, RING_DIR) {
            Some(Tag::Int(index)) => usize::try_from(*index).ok().and_then(|i| Dir::ALL.get(i).copied()),
            _ => None,
        };
        let rang_at = direction.map(|_| util::long(nbt, RANG_AT));
        let draw = &mut *event.draw;
        let time = rules::ring_time(draw.game_time, rang_at, draw.partial);
        draw.push();
        if let (Some(time), Some(direction)) = (time, direction) {
            draw.rotate_about(rules::swing_axis(direction), rules::swing_angle(time).to_degrees(), [0.5; 3]);
        }
        draw.rotate_about([0.0, 1.0, 0.0], rules::body_turn(facing, attachment), [0.5; 3]);
        host.draw_model(draw, bell_model(bell), 0xFF_FFFF);
        draw.pop();
        // A bell at rest draws the same each frame.
        if time.is_none() {
            draw.keep();
        }
    }

    /// The rings `bell_ring` took over, and the Haunted Bell's soul effect.
    fn level_tick_post(&self, host: &mut dyn Host, event: &mut LevelTickPostEvent<'_>) {
        let waiting = !lock(&RINGS).is_empty();
        let effects_left = lock(&EFFECTS).as_ref().is_some_and(|e| !e.is_empty());
        if !waiting && !effects_left {
            return;
        }
        let dimension = event.dimension;
        let now = util::game_time(&*host);
        if waiting {
            let rings: Vec<Ring> = std::mem::take(&mut *lock(&RINGS));
            let mut kept = Vec::new();
            for mut ring in rings {
                if !do_ring(host, dimension, &ring, now) {
                    ring.waited += 1;
                    if ring.waited < RING_WAIT {
                        kept.push(ring);
                    }
                }
            }
            lock(&RINGS).extend(kept);
        }
        if effects_left {
            effects(host, dimension);
        }
    }

    /// `PeculiarBellBlock.getStateForPlacement` and `tryConvert`.
    fn place_block(&self, host: &mut dyn Host, event: &mut PlaceBlockEvent<'_>) {
        if &*event.stack.item != rules::PECULIAR_BELL {
            return;
        }
        let pos = event.pos;
        let below = [pos[0], pos[1] - 1, pos[2]];
        if !rules::haunts(&host.block(below)) {
            return;
        }
        let (Some(facing), Some(attachment), Some(powered)) = (
            host.block_property(pos, "facing"),
            host.block_property(pos, "attachment"),
            host.block_property(pos, "powered"),
        ) else {
            return;
        };
        let Some(state) = host.default_state(rules::HAUNTED_BELL) else {
            return;
        };
        let dimension = host.dimension();
        if !host.set_block(dimension, pos, state, util::UPDATE_ALL) {
            return;
        }
        host.set_block_property(pos, "facing", &facing);
        host.set_block_property(pos, "attachment", &attachment);
        host.set_block_property(pos, "powered", &powered);
        let at = util::centre(pos);
        util::create_sound(host, "haunted_bell_convert", at, 1.0, 1.0);
        for _ in 0..16 {
            host.send_particles(&ParticleOptions::dust([0.3, 0.9, 1.0], 0.8), None, at, [0.3; 3], 0.05, 1);
        }
    }

    /// `HauntedBellPulser.hauntedBellCreatesPulse`, seen only by the one holding it.
    fn player_tick(&self, host: &mut dyn Host, _: &mut PlayerTickEvent) {
        let Some(player) = host.acting_player() else {
            return;
        };
        let uuid = player.uuid;
        let holding = [host.held_stack(uuid), host.player_equipment(uuid, EquipmentSlot::OffHand)]
            .into_iter()
            .flatten()
            .any(|stack| &*stack.item == rules::HAUNTED_BELL);
        if !holding || player.game_mode == util::SPECTATOR {
            lock(&PULSERS).remove(&uuid);
            return;
        }
        let now = util::game_time(&*host);
        let due = {
            let mut pulsers = lock(&PULSERS);
            let entry = pulsers.entry(uuid).or_insert_with(|| (Pulser::default(), now));
            entry.1 = now;
            entry.0.tick(now) && now % 4 == 0
        };
        if !due {
            return;
        }
        let base = [
            player.position[0].floor() as i32,
            player.position[1].floor() as i32,
            player.position[2].floor() as i32,
        ];
        for at in dark_spots(host, base, rules::DISTANCE) {
            host.send_particles_to(uuid, &ParticleOptions::dust([0.3, 0.9, 1.0], 0.6), None, at, [0.0; 3], 0.0, 1, false);
        }
    }
}
