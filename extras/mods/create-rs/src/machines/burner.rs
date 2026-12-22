//! The Blaze Burner (`BlazeBurnerBlock`, `BlazeBurnerBlockEntity`, `BlazeBurnerBlockItem`,
//! `LitBlazeBurnerBlock`, `BlazeBurnerRenderer`): `create:blaze_burner` with its `blaze` heat
//! state, fuelled by right-click, `create:lit_blaze_burner` made with flint and steel, and
//! `create:empty_blaze_burner` which captures a Blaze. The fuel and heat rules are
//! `create_kinetics::rules::burner`; the basin reads the heat from the block's state
//! (`machines/basin.rs`).
//!
//! Known differences from Create (for the README):
//! - Regular fuel is anything with a `minecraft:cooking_fuel` component (its time over a normal
//!   furnace), or, where the component can't be read, a short list of vanilla fuels; Create asks
//!   NeoForge's furnace fuel map and the deprecated `blaze_burner_fuel/regular` tag. The Blaze
//!   Cake is the superheated fuel (`create:superheated_blaze_burner_fuels`, 3200 ticks).
//! - Flint and steel, shovels and soul sand do not wear or spend anything. An egg thrown at the
//!   burner is eaten (`BlazeBurnerHandler.thrownEggsGetEatenByBurner`, `projectile_impact`); a
//!   splash of water on a lit one is not handled (the hook can't say what a thrown potion holds).
//! - Goggles go on a burner that has a blaze and come off with an empty hand (`BlazeBurnerBlock.useItemOn`, saved as
//!   `Goggles`); the stock keeper's look is missing. The Train Hat is drawn on a carriage's conducting burner and where
//!   `TrainHat` is in the data. The head turns to the camera while it heats nothing (`tickAnimation`), on a carriage or other
//!   moving structure that has a known pose to the camera there (`BlazeBurnerMovementBehaviour.getTargetAngle`), and along
//!   the carriage's motion for a conductor; a structure that turns in a bearing keeps the burner's `facing`. A Ponder scene's
//!   head rises at once (its burner is virtual in Create, which never lifts it).
//! - Capturing a Blaze works by right-clicking the mob or a spawner that can spawn Blazes (found
//!   by reading the spawner's saved data for `minecraft:blaze`); no capture particles.
//! - The burner keeps a block entity in every state, `none` included (Create has none then).
//! - The analog output and `getCloneItemStack` are not ported.
//!
//! Effects (rules in `rules/burner_effects.rs`; none of this has been seen in game):
//! - **Client-side, from the block entity's client tick** (`parts.rs` `block_entity_client_tick`, [`observe`]): the burner's
//!   `spawnParticles` (large smoke, flame or soul flame by heat, every client tick), its `animateTick` campfire crackle, and the
//!   Lit Blaze Burner's `animateTick` (large smoke, crackle, soul or lava). Horizon has no block `animateTick`, which vanilla
//!   asks of random blocks near the player (667 tries of range 16 and of range 32 a tick, `nextInt(r) - nextInt(r)` on each axis):
//!   the client tick asks it with the chance the burner's offset from the camera would have given it
//!   (`rules::burner_effects::animate_chance`), so the crackle and smoke come as often as they do in Create.
//! - **The Lit Blaze Burner has a block entity here** (Create has none) so that it can tick on the client; a lit burner placed
//!   before this was added has none and shows nothing until it is lit again. Its smoke is `add_particle`, not Create's
//!   `addAlwaysVisibleParticle` (which is seen from far away). The crackle is `play_local_sound` on the blocks' group.
//! - **The fuel burst** (`spawnParticleBurst`, twenty flames, soul flames for superheated fuel or a creative cake that seethes)
//!   is done on the server with `send_particles` when a player's click is taken (Create makes it from the client's own copy of
//!   the click): every player near sees it, and a Mechanical Arm or Deployer feeding the burner makes none (Create's server
//!   side makes none either).
//! - **The head's rise** is eased by the render clock (`LerpedFloat` chase 0.25, from 0 the first time a burner is drawn) rather
//!   than ticked, and also over a Fluid Tank (`isValidBlockAbove`).
//! - **The flame** (`blaze_burner/flame`) scrolls over `blaze_burner_flame_scroll` (`_superheated_scroll` while seething) once
//!   the head has risen. The scroll sprites are assumed twice the flame's size on both axes (`FLAME_SCALE`); that is read from
//!   Create's code, not its art. The stock keeper's look (`LOGISTICS_HAT`, a flame while a stock ticker is beside it) is not ported.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use create_kinetics::rules::basin::HeatLevel;
use create_kinetics::rules::burner::{self as rules, Burner, FuelType, SPECIAL_BURN_TIME};
use mod_api::{BlockMetadata as _, HostBlockStates as _, RandomSource as _};
use create_kinetics::rules::burner_effects as fx_rules;
use create_kinetics::rules::burner_head as aim_rules;
use create_kinetics::Dir;
use crate::compat::{
    BlockEntityDraw, BlockEntityEvent, BlockEntitySubmitEvent, BlockEntityTickEvent, BlockEntityTicksEvent,
    BlockEntityUpdateTagEvent, Compound, EquipmentSlot, Flow, HearsProjectileImpactsEvent, Hooks, Host,
    InteractEntityEvent, ItemStack, LevelHost, ParticleOptions, ParticleType, ProjectileImpactEvent, RightClickBlockEvent, StandaloneModelsEvent, StateForPlacementEvent, Tag,
    UseItemOnEvent,
};

use crate::util;

pub(super) const ID: &str = "create:blaze_burner";
/// `BlazeBurnerBlockEntity.hat`'s saved key.
const TRAIN_HAT: &str = "TrainHat";
/// `BlazeBurnerBlockEntity.goggles`' saved key.
const GOGGLES: &str = "Goggles";
const GOGGLES_ITEM: &str = "create:goggles";
const LIT: &str = "create:lit_blaze_burner";
const EMPTY_ITEM: &str = "create:empty_blaze_burner";
const BLAZE_CAKE: &str = "create:blaze_cake";
const CREATIVE_CAKE: &str = "create:creative_blaze_cake";
/// `AllEntityTags.BLAZE_BURNER_CAPTURABLE`: `data/create/tags/entity_type/blaze_burner_capturable.json`.
const CAPTURABLE: &str = "minecraft:blaze";

// `AllPartialModels.BLAZE_*` and `BLAZE_BURNER_*`.
const INERT: &str = "create:block/blaze_burner/blaze/inert";
const IDLE: &str = "create:block/blaze_burner/blaze/idle";
const ACTIVE: &str = "create:block/blaze_burner/blaze/active";
const SUPER: &str = "create:block/blaze_burner/blaze/super";
const SUPER_ACTIVE: &str = "create:block/blaze_burner/blaze/super_active";
const RODS: &str = "create:block/blaze_burner/rods_small";
const RODS_2: &str = "create:block/blaze_burner/rods_large";
const SUPER_RODS: &str = "create:block/blaze_burner/superheated_rods_small";
const SUPER_RODS_2: &str = "create:block/blaze_burner/superheated_rods_large";
const GOGGLES_MODEL: &str = "create:block/blaze_burner/goggles";
const GOGGLES_SMALL: &str = "create:block/blaze_burner/goggles_small";
/// `AllPartialModels.BLAZE_BURNER_FLAME`.
const FLAME: &str = "create:block/blaze_burner/flame";
/// Names the sprites the flame scrolls over, which no model of Create's draws; never drawn itself
/// (`tools/content/burner.py` writes it, as `belts_ii.py` does for the belt's).
const FLAME_SPRITES: &str = "create:block/blaze_burner/flame_sprites";
pub const MODELS: [&str; 13] = [
    INERT, IDLE, ACTIVE, SUPER, SUPER_ACTIVE, RODS, RODS_2, SUPER_RODS, SUPER_RODS_2, GOGGLES_MODEL, GOGGLES_SMALL, FLAME,
    FLAME_SPRITES,
];
const CENTRE: [f32; 3] = [0.5; 3];
/// `LightTexture.FULL_BRIGHT` in the draw's light packing: 15 of sky and of block light.
const FULL_BRIGHT: u32 = 0xF0F0;

// Create's keys (`BlazeBurnerBlockEntity.write`).
const FUEL_LEVEL: &str = "fuelLevel";
const BURN_TIME: &str = "burnTimeRemaining";
const IS_CREATIVE: &str = "isCreative";

struct BlazeBurner;

/// Burners that ticked, ever, and the count `hears_projectile_impacts` last saw.
static TICKED: AtomicU64 = AtomicU64::new(0);
static SEEN: AtomicU64 = AtomicU64::new(0);

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(BlazeBurner)
}

fn read(nbt: &Compound) -> Burner {
    Burner {
        fuel: FuelType::from_ordinal(util::int(nbt, FUEL_LEVEL)),
        remaining: util::int(nbt, BURN_TIME),
        creative: util::boolean(nbt, IS_CREATIVE),
    }
}

/// Writes what differs: reaching a block entity mutably counts as a change.
fn write(entity: &mut crate::compat::ModBlockEntity, old: Burner, new: Burner) {
    if old.fuel != new.fuel {
        entity.nbt.insert(FUEL_LEVEL.into(), Tag::Int(new.fuel.ordinal()));
    }
    if old.remaining != new.remaining {
        entity.nbt.insert(BURN_TIME.into(), Tag::Int(new.remaining));
    }
    if old.creative != new.creative {
        entity.nbt.insert(IS_CREATIVE.into(), Tag::Byte(i8::from(new.creative)));
    }
}

fn heat_of(host: &dyn Host, pos: [i32; 3]) -> HeatLevel {
    host.block_property(pos, "blaze")
        .as_deref()
        .and_then(HeatLevel::from_name)
        .unwrap_or(HeatLevel::None)
}

fn set_heat(host: &mut dyn Host, pos: [i32; 3], heat: HeatLevel) {
    host.set_block_property(pos, "blaze", heat.name());
}

// --- fuel ------------------------------------------------------------------------------------------------

fn number(tag: &Tag) -> Option<f64> {
    Some(match tag {
        Tag::Byte(v) => f64::from(*v),
        Tag::Short(v) => f64::from(*v),
        Tag::Int(v) => f64::from(*v),
        Tag::Long(v) => *v as f64,
        Tag::Float(bits) => f64::from(f32::from_bits(*bits)),
        Tag::Double(bits) => f64::from_bits(*bits),
        _ => return None,
    })
}

/// A furnace's burn time for `stack` from its `minecraft:cooking_fuel` component: a number, or the
/// `minecraft:div` Horizon's items write (`left` is the time in a normal furnace).
fn component_burn_time(host: &dyn Host, stack: &ItemStack) -> Option<i32> {
    let fuel = host.component(stack, "minecraft:cooking_fuel").ok()??;
    let time = fuel.get("burn_time")?;
    number(time)
        .or_else(|| number(time.get("left")?))
        .map(|t| t as i32)
        .filter(|t| *t > 0)
}

/// Vanilla's `FuelValues` for the commonest fuels, for where the component can't be read.
fn vanilla_burn_time(item: &str) -> Option<i32> {
    let name = item.strip_prefix("minecraft:")?;
    Some(match name {
        "coal" | "charcoal" => 1600,
        "coal_block" => 16000,
        "blaze_rod" => 2400,
        "lava_bucket" => 20000,
        "dried_kelp_block" => 4000,
        "stick" => 100,
        "bamboo" => 50,
        n if n.ends_with("_planks") || n.ends_with("_log") || n.ends_with("_wood") => 300,
        _ => return None,
    })
}

/// `BlazeBurnerBlockEntity.tryUpdateFuel`'s lookup: the kind of fuel and how long it burns.
fn fuel_of(host: &dyn Host, stack: &ItemStack) -> Option<(FuelType, i32)> {
    if &*stack.item == BLAZE_CAKE {
        return Some((FuelType::Special, SPECIAL_BURN_TIME));
    }
    component_burn_time(host, stack)
        .or_else(|| vanilla_burn_time(&stack.item))
        .map(|time| (FuelType::Normal, time))
}

/// `stack.getCraftingRemainingItem()` for the fuels that leave something.
fn remainder(item: &str) -> Option<&'static str> {
    (item == "minecraft:lava_bucket").then_some("minecraft:bucket")
}

/// `stack.getBurnTime(null)`: how long a furnace burns the item (a train's fuel slots read it, `train_cargo.rs`).
pub(crate) fn furnace_burn_time(host: &dyn Host, stack: &ItemStack) -> Option<i32> {
    component_burn_time(host, stack).or_else(|| vanilla_burn_time(&stack.item))
}

/// `stack.getCraftingRemainingItem()` of a fuel (`train_cargo.rs` puts it back after the train burns the fuel).
pub(crate) fn fuel_remainder(item: &str) -> Option<&'static str> {
    remainder(item)
}

/// `BlazeBurnerBlock.tryInsert`: a player's use of an item on a burner that has a blaze.
fn try_insert(host: &mut dyn Host, pos: [i32; 3], stack: &ItemStack, creative_player: bool) -> bool {
    let Some(entity) = host.mod_block_entity(pos) else {
        return false;
    };
    let old = read(&entity.nbt);
    let mut burner = old;
    let heat = heat_of(host, pos);
    if &*stack.item == CREATIVE_CAKE {
        let next = burner.apply_creative_fuel(heat);
        host.change_mod_block_entity(pos, &mut |e| write(e, old, burner));
        play_shoot(host, pos);
        set_heat(host, pos, next);
        spawn_burst(host, pos, next.is_at_least(HeatLevel::Seething));
        return true;
    }
    let Some((fuel, time)) = fuel_of(host, stack) else {
        return false;
    };
    // `forceOverflow` for a real player; a creative player does not consume the item.
    if !burner.try_update_fuel(fuel, time, true, false) {
        return false;
    }
    if !creative_player {
        // The stack is plain, or it can't be taken from the hand here.
        if stack.extra.is_some() || host.take_items(&stack.item, 1) != 1 {
            return false;
        }
        if let Some(left) = remainder(&stack.item) {
            host.give_items(left, 1);
        }
    }
    host.change_mod_block_entity(pos, &mut |e| write(e, old, burner));
    play_shoot(host, pos);
    spawn_burst(host, pos, burner.fuel == FuelType::Special);
    let next = burner.heat_level();
    if next != heat {
        set_heat(host, pos, next);
        host.play_sound(
            "minecraft:entity.blaze.ambient",
            util::centre(pos),
            4,
            0.125 + (util::random() % 1000) as f32 / 8000.0,
            1.0,
        );
    }
    true
}

/// What the Mechanical Arm's `BlazeBurnerPoint.insert` asks of `BlazeBurnerBlock.tryInsert(.., false,
/// false, simulate)` (no player: normal fuel doesn't overflow): `(taken, creative cake, container)`,
/// the container being what the fuel leaves (an empty bucket). Unless `simulate` the fuel is applied.
pub(crate) fn feed_from_arm(
    host: &mut dyn Host,
    pos: [i32; 3],
    stack: &ItemStack,
    simulate: bool,
) -> (bool, bool, Option<&'static str>) {
    let Some(entity) = host.mod_block_entity(pos) else {
        return (false, false, None);
    };
    let old = read(&entity.nbt);
    let mut burner = old;
    let heat = heat_of(host, pos);
    if &*stack.item == CREATIVE_CAKE {
        if !simulate {
            let next = burner.apply_creative_fuel(heat);
            host.change_mod_block_entity(pos, &mut |e| write(e, old, burner));
            play_shoot(host, pos);
            set_heat(host, pos, next);
        }
        return (true, true, None);
    }
    let Some((fuel, time)) = fuel_of(host, stack) else {
        return (false, false, None);
    };
    if !burner.try_update_fuel(fuel, time, false, simulate) {
        return (false, false, None);
    }
    if !simulate {
        host.change_mod_block_entity(pos, &mut |e| write(e, old, burner));
        play_shoot(host, pos);
        let next = burner.heat_level();
        if next != heat {
            set_heat(host, pos, next);
        }
    }
    (true, false, remainder(&stack.item))
}

/// The glue's particle for one of the burners' own.
fn particle_type(fx: fx_rules::Fx) -> ParticleType {
    match fx {
        fx_rules::Fx::LargeSmoke => ParticleType::LargeSmoke,
        fx_rules::Fx::Flame => ParticleType::Flame,
        fx_rules::Fx::SoulFireFlame => ParticleType::SoulFireFlame,
        fx_rules::Fx::Soul => ParticleType::Soul,
        fx_rules::Fx::Lava => ParticleType::Lava,
    }
}

/// `BlazeBurnerBlockEntity.spawnParticleBurst`, from the server: a burst of flames (soul flames when `soul_flame`) each
/// moving as Create gives it, where a client's own copy of the click makes it in Create.
fn spawn_burst(host: &mut dyn Host, pos: [i32; 3], soul_flame: bool) {
    let dimension = host.dimension();
    let puffs = {
        let Some(random) = host.level_random(&dimension) else { return };
        fx_rules::burst(soul_flame, fx_rules::centre_of(pos), &mut || f64::from(random.next_float()))
    };
    for puff in puffs {
        // A count of 0 sends one particle moving along the spread.
        host.send_particles(&ParticleOptions::simple(particle_type(puff.fx)), None, puff.at, puff.motion, 1.0, 0);
    }
}

/// `playSound`: `BLAZE_SHOOT`, quiet and low.
fn play_shoot(host: &mut dyn Host, pos: [i32; 3]) {
    let r = (util::random() % 1000) as f32 / 1000.0;
    host.play_sound(
        "minecraft:entity.blaze.shoot",
        util::centre(pos),
        4,
        0.125 + r * 0.125,
        0.75 - r * 0.25,
    );
}

// --- drawing ---------------------------------------------------------------------------------------------

/// `AngleHelper.horizontalAngle`: the facing's y rotation, negated along x.
fn horizontal_angle(facing: Dir) -> f32 {
    let angle = match facing {
        Dir::South => 0.0,
        Dir::West => 90.0,
        Dir::North => 180.0,
        Dir::East => 270.0,
        _ => return 0.0,
    };
    if facing.axis() == create_kinetics::Axis::X {
        -angle
    } else {
        angle
    }
}

/// What `BlazeBurnerRenderer.renderShared` takes: the heat, where the head faces, the render time, the block's hash, the head's
/// lift and whether it wears the Train Hat.
#[derive(Clone, Copy)]
pub(super) struct Head {
    pub heat: HeatLevel,
    pub facing: Dir,
    pub time: f32,
    pub hash: f32,
    pub animation: f32,
    pub hat: bool,
    /// `be.goggles`.
    pub goggles: bool,
    /// Where the head looks (`headAngle`, degrees), or `None` for the block's own facing.
    pub angle: Option<f32>,
}

/// `BlazeBurnerRenderer.renderShared`'s `hashCode % 13` input, from the block's position.
pub(super) fn hash_of(x: i32, y: i32, z: i32) -> f32 {
    (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ z.wrapping_mul(83_492_791)).unsigned_abs() as f32
}

/// The head, the Train Hat and the rods of a burner, in the block's own frame (`renderShared`).
pub(super) fn draw_head(host: &dyn Host, draw: &mut BlockEntityDraw, head: &Head) {
    let Head { heat, facing, time, hash, animation, hat, goggles, angle } = *head;
    let block_above = animation > 0.125;
    let render_tick = time + (hash % 13.0) * 16.0;
    let offset_mult = if heat.is_at_least(HeatLevel::Fading) { 64.0 } else { 16.0 };
    let phase = (render_tick / 16.0) % (2.0 * std::f32::consts::PI);
    let offset = phase.sin() / offset_mult;
    let offset1 = (phase + std::f32::consts::PI).sin() / offset_mult;
    let offset2 = (phase + std::f32::consts::FRAC_PI_2).sin() / offset_mult;
    let head_y = offset - animation * 0.75;
    let angle = angle.unwrap_or((horizontal_angle(facing) + 180.0) % 360.0);
    let light = draw.light;
    draw.light = FULL_BRIGHT;
    draw.push();
    draw.translate([0.0, head_y, 0.0]);
    draw.rotate_about([0.0, 1.0, 0.0], angle, CENTRE);
    host.draw_model(draw, blaze_model(heat, block_above), 0xFF_FFFF);
    draw.pop();
    if goggles {
        // The goggles ride the head, half a block up (`BLAZE_GOGGLES_SMALL` for the inert head).
        let model = if blaze_model(heat, block_above) == INERT { GOGGLES_SMALL } else { GOGGLES_MODEL };
        draw.push();
        draw.translate([0.0, head_y + 0.5, 0.0]);
        draw.rotate_about([0.0, 1.0, 0.0], angle, CENTRE);
        host.draw_model(draw, model, 0xFF_FFFF);
        draw.pop();
    }
    if hat {
        // The hat sits up the head's height, scaled about the centre for the small head, turned half a turn past the head.
        let placement = create_kinetics::rules::trains::schedule_hand::hat_placement(blaze_model(heat, block_above) == INERT);
        draw.push();
        draw.translate([0.0, head_y + placement.lift, 0.0]);
        if let Some(scale) = placement.scale {
            draw.translate(CENTRE);
            draw.scale([scale; 3]);
            draw.translate([-0.5; 3]);
        }
        draw.rotate_about([0.0, 1.0, 0.0], angle + 180.0, CENTRE);
        draw.translate([0.5, 0.0, 0.5]);
        host.draw_model(draw, create_kinetics::rules::trains::train_hat::MODEL, 0xFF_FFFF);
        draw.pop();
    }
    if heat.is_at_least(HeatLevel::Fading) {
        let (small, large) = if heat == HeatLevel::Seething { (SUPER_RODS, SUPER_RODS_2) } else { (RODS, RODS_2) };
        draw.push();
        draw.translate([0.0, offset1 + animation + 0.125, 0.0]);
        host.draw_model(draw, small, 0xFF_FFFF);
        draw.pop();
        draw.push();
        draw.translate([0.0, offset2 + animation - 3.0 / 16.0, 0.0]);
        host.draw_model(draw, large, 0xFF_FFFF);
        draw.pop();
        if block_above {
            // `canDrawFlame && blockAbove`: the flame under the basin, its sprite scrolling over the scroll sprite.
            let shift = fx_rules::flame_shift(heat, f64::from(time));
            draw.push();
            draw.rotate_about([0.0, 1.0, 0.0], angle, CENTRE);
            crate::draw::draw_shifted(host, draw, FLAME, Some(&shift));
            draw.pop();
        }
    }
    draw.light = light;
}

/// How a moving structure's burners find where to look (`BlazeBurnerMovementBehaviour.getTargetAngle`): the camera in the
/// structure's own frame, the structure's motion in it (a conducting burner follows it) and an id for the head's easing.
#[derive(Clone, Copy, Debug)]
pub(super) struct Aim {
    pub camera: Option<[f64; 3]>,
    pub motion: Option<[f64; 3]>,
    pub initial_along_x: bool,
    /// Tells one structure's burners from another's: the controller's position.
    pub owner: [i32; 3],
}

/// The heads' eased angles, by structure and place (`MovementContext.temporaryData`) or by block position for a burner in the world.
static HEADS: std::sync::LazyLock<Mutex<HashMap<[i32; 6], aim_rules::Head>>> = std::sync::LazyLock::new(Mutex::default);

/// Eases the head of `key` towards `target` and answers where it is now.
fn ease_head(key: [i32; 6], target: f32, now: f64, speed: f32, max_step: f32) -> f32 {
    let mut heads = HEADS.lock().unwrap_or_else(PoisonError::into_inner);
    if heads.len() > 512 {
        heads.retain(|_, head| (now - head.time).abs() < 200.0);
    }
    let head = aim_rules::chase(heads.get(&key).copied(), target, now, speed, max_step);
    heads.insert(key, head);
    head.angle
}

/// `BlazeBurnerRenderer.renderInContraption`: a burner on a moving structure (the block entity doesn't render there), at least
/// the idle head, no lift. With an `aim` the head turns to the camera, or along the way a train goes when it conducts (`hat`);
/// without one it faces the block's own facing.
pub(super) fn draw_in_structure(
    host: &dyn Host,
    draw: &mut BlockEntityDraw,
    state: &create_kinetics::rules::contraption::State,
    local: [i32; 3],
    hat: bool,
    goggles: bool,
    aim: Option<&Aim>,
) {
    if !state.is(ID) {
        return;
    }
    let Some(mut heat) = state.get("blaze").and_then(HeatLevel::from_name) else { return };
    if heat == HeatLevel::None {
        return;
    }
    if !heat.is_at_least(HeatLevel::Fading) {
        heat = HeatLevel::Fading;
    }
    let facing = state.dir("facing").unwrap_or(Dir::South);
    let time = draw.game_time as f32 + draw.partial;
    let angle = aim.and_then(|aim| {
        let towards = aim.camera.map(|c| [c[0] - (f64::from(local[0]) + 0.5), c[2] - (f64::from(local[2]) + 0.5)]);
        let target = aim_rules::target_angle(hat, aim.motion, aim.initial_along_x, towards)?;
        // `shouldRenderHat && moving`: the quick turn of a conductor following the carriage.
        let quick = hat && aim.motion.is_some_and(|m| !aim_rules::is_still(m));
        let (speed, cap) = if quick { (0.5, f32::INFINITY) } else { (0.5, 5.0) };
        let key = [aim.owner[0], aim.owner[1], aim.owner[2], local[0], local[1], local[2]];
        Some(ease_head(key, target, draw.game_time as f64 + f64::from(draw.partial), speed, cap))
    });
    draw_head(host, draw, &Head { heat, facing, time, hash: hash_of(local[0], local[1], local[2]), animation: 0.0, hat, goggles, angle });
}

/// `BlazeBurnerBlockEntity.tickAnimation`: the head of a burner in the world turns to the player while it heats nothing, and to its
/// facing while it does (`active`).
fn world_head_angle(host: &dyn Host, pos: [i32; 3], facing: Dir, active: bool, now: f64) -> Option<f32> {
    let key = [pos[0], pos[1], pos[2], 0, 0, 0];
    if active {
        return Some(ease_head(key, (horizontal_angle(facing) + 180.0) % 360.0, now, 0.125, f32::INFINITY));
    }
    let eye = host.client_state()?.eye_position?;
    let target = aim_rules::angle_towards(eye[0] - (f64::from(pos[0]) + 0.5), eye[2] - (f64::from(pos[2]) + 0.5));
    Some(ease_head(key, target, now, 0.25, 5.0))
}

/// `BlazeBurnerBlockEntity.isValidBlockAbove`: a basin or a fluid tank (the creative one is a `FluidTankBlock` too).
fn valid_block_above(host: &dyn Host, pos: [i32; 3]) -> bool {
    let above = host.block([pos[0], pos[1] + 1, pos[2]]);
    above == super::basin::ID || above == "create:fluid_tank" || above == "create:creative_fluid_tank"
}

/// The heads' `headAnimation` (0 to 1) and the render time it was last eased, by burner.
static RISES: std::sync::LazyLock<Mutex<HashMap<[i32; 3], (f32, f64)>>> = std::sync::LazyLock::new(Mutex::default);

/// `headAnimation.chase(active ? 1 : 0, .25f, Chaser.exp(.25f))` and `tickChaser` for the ticks since the burner was last
/// drawn, answering where the head is now. A burner drawn for the first time starts at 0 (`LerpedFloat.linear()`).
fn ease_rise(pos: [i32; 3], active: bool, now: f64) -> f32 {
    let mut rises = RISES.lock().unwrap_or_else(PoisonError::into_inner);
    if rises.len() > 512 {
        rises.retain(|_, (_, time)| (now - *time).abs() < 200.0);
    }
    let (value, time) = rises.get(&pos).copied().unwrap_or((0.0, now));
    let value = fx_rules::chase_head(value, active, (now - time).clamp(0.0, 20.0) as f32);
    rises.insert(pos, (value, now.max(time)));
    value
}

/// `BlazeBurnerRenderer.getBlazeModel`.
fn blaze_model(heat: HeatLevel, block_above: bool) -> &'static str {
    if heat.is_at_least(HeatLevel::Seething) {
        if block_above { SUPER_ACTIVE } else { SUPER }
    } else if heat.is_at_least(HeatLevel::Fading) {
        if block_above && heat.is_at_least(HeatLevel::Kindled) { ACTIVE } else { IDLE }
    } else {
        INERT
    }
}

// --- the client's effects --------------------------------------------------------------------------------------------

/// Whether a block entity of this id ticks on the client for its effects.
pub(crate) fn listens(id: &str) -> bool {
    id == ID || id == LIT
}

/// The client's own dice for particles and sounds (the game gives a client no level random).
static CLIENT_RNG: Mutex<Option<create_kinetics::rules::ponder_particles::Rng>> = Mutex::new(None);

/// A block state's property, read through the game's facts.
fn state_property(host: &dyn mod_api::Host, state: &mod_api::BlockState, name: &str) -> Option<String> {
    if let Some(value) = host.block_states().property(mod_api::BlockStateRecord::from(state), name).ok().flatten() {
        return Some(value.to_string());
    }
    // The drawing reads the state's text (`block_state_property`), which is known to work on a client.
    let text = host.block_state_string(state.clone())?;
    let inner = text.split_once('[')?.1.strip_suffix(']')?;
    inner.split(',').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == name).then(|| value.to_owned())
    })
}

/// The block the camera is in (`Minecraft.tick` hands `animateTick` the player's block).
fn camera_block(host: &dyn mod_api::ClientHost) -> Option<[i32; 3]> {
    let at = host.camera_entity()?.position(host)?;
    Some(at.map(|v| v.floor() as i32))
}

/// A burner's client tick (`BlazeBurnerBlockEntity.tick` on the client: `spawnParticles`) and the `animateTick` the game would
/// ask of it (`BlazeBurnerBlock`'s crackle, `LitBlazeBurnerBlock`'s smoke, crackle, souls and lava).
pub(crate) fn observe(host: &mut dyn mod_api::ClientHost, event: &mod_api::BlockEntityClientTickEvent<'_>) {
    let lit = match event.entity.id() {
        ID => false,
        LIT => true,
        _ => return,
    };
    let pos = event.pos;
    let (heat, soul) = if lit {
        (HeatLevel::None, state_property(&*host, &event.state, "flame_type").as_deref() == Some("soul"))
    } else {
        let heat = state_property(&*host, &event.state, "blaze").as_deref().and_then(HeatLevel::from_name);
        (heat.unwrap_or(HeatLevel::None), false)
    };
    crate::compat::fx_stats::bump(&crate::compat::fx_stats::BURNER_TICKS);
    // Create has no block entity while a burner has no blaze.
    if !lit && heat == HeatLevel::None {
        crate::compat::fx_stats::bump(&crate::compat::fx_stats::BURNER_NO_HEAT);
        return;
    }
    let camera = camera_block(&*host);
    let above = [pos[0], pos[1] + 1, pos[2]];
    let (puffs, crackles) = {
        let mut guard = CLIENT_RNG.lock().unwrap_or_else(PoisonError::into_inner);
        let rng = guard.get_or_insert_with(|| create_kinetics::rules::ponder_particles::Rng(util::random()));
        let mut next = || rng.float();
        let calls = camera.map_or(0, |c| {
            let chance = fx_rules::animate_chance([pos[0] - c[0], pos[1] - c[1], pos[2] - c[2]]);
            fx_rules::animate_calls(chance, next())
        });
        let mut puffs = Vec::new();
        let mut crackles = Vec::new();
        if lit {
            for _ in 0..calls {
                let made = fx_rules::lit_animate(soul, pos, &mut next);
                puffs.extend(made.puffs);
                crackles.extend(made.crackle);
            }
        } else {
            let view: &dyn mod_api::ClientHost = &*host;
            puffs = fx_rules::burner_particles(heat, fx_rules::centre_of(pos), || view.block_collision(above).is_empty(), &mut next);
            for _ in 0..calls {
                crackles.extend(fx_rules::burner_crackle(heat, &mut next));
            }
        }
        (puffs, crackles)
    };
    for puff in puffs {
        crate::compat::fx_stats::bump(&crate::compat::fx_stats::BURNER_PUFFS);
        crate::compat::add_client_particle(host, particle_type(puff.fx), puff.at, puff.motion);
    }
    // `playLocalSound(x + .5F, y + .5F, z + .5F, CAMPFIRE_CRACKLE, BLOCKS, ..)`.
    let at = fx_rules::centre_of(pos);
    for crackle in crackles {
        let sound = mod_api::SoundPlay::at(fx_rules::CRACKLE, mod_api::SoundSource::Blocks, at)
            .with_volume(crackle.volume)
            .with_pitch(crackle.pitch);
        host.play_local_sound(&sound, 0);
    }
}

impl Hooks for BlazeBurner {
    fn standalone_models(&self, event: &mut StandaloneModelsEvent<'_>) {
        for model in MODELS {
            if !event.models.iter().any(|m| m == model) {
                event.models.push(model.to_owned());
            }
        }
    }

    fn block_entity(
        &self,
        _: &mut dyn Host,
        event: &mut BlockEntityEvent<'_>,
    ) -> Option<(String, Compound)> {
        match event.block {
            ID => {
                let mut nbt = Compound::new();
                nbt.insert(FUEL_LEVEL.into(), Tag::Int(0));
                nbt.insert(BURN_TIME.into(), Tag::Int(0));
                Some((ID.to_owned(), nbt))
            }
            // Create's lit burner has none: this one only ticks on the client, for its smoke and crackle (`observe`).
            LIT => Some((LIT.to_owned(), Compound::new())),
            _ => None,
        }
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == ID {
            event.ticks = true;
        }
    }

    /// `BlazeBurnerBlockEntity.tick` on the server: the fuel burns down and the block's heat follows.
    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.id != ID {
            return;
        }
        let pos = event.pos;
        let heat = heat_of(host, pos);
        // Create has no block entity while the state is `none`.
        if heat == HeatLevel::None {
            return;
        }
        // `hears_projectile_impacts`: a loaded burner is one an egg can be thrown at.
        TICKED.fetch_add(1, Ordering::Relaxed);
        let old = read(&event.entity.nbt);
        let mut burner = old;
        let wanted = burner.tick();
        write(event.entity, old, burner);
        if let Some(next) = wanted
            && next != heat
        {
            set_heat(host, pos, next);
        }
    }

    /// Clients draw from the block's state alone.
    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        (event.entity.id == ID).then(|| {
            let mut tag = Compound::new();
            if util::boolean(&event.entity.nbt, TRAIN_HAT) {
                tag.insert(TRAIN_HAT.into(), Tag::Byte(1));
            }
            // Always sent, so a client that had the goggles drops them.
            tag.insert(GOGGLES.into(), Tag::Byte(i8::from(util::boolean(&event.entity.nbt, GOGGLES))));
            tag
        })
    }

    /// `BlazeBurnerRenderer.renderShared`: the head bobs over the cage, the rods circle it.
    fn block_entity_submit(&self, host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
        if event.block != ID {
            return;
        }
        let heat = host
            .block_state_property(event.state, "blaze")
            .as_deref()
            .and_then(HeatLevel::from_name)
            .unwrap_or(HeatLevel::None);
        if heat == HeatLevel::None {
            return;
        }
        let facing = host
            .block_state_property(event.state, "facing")
            .as_deref()
            .and_then(Dir::from_name)
            .unwrap_or(Dir::South);
        let [x, y, z] = event.pos;
        let draw = &mut *event.draw;
        let ponder = crate::float(&event.entity.nbt, crate::ponder::TICK);
        let (time, above) = if let Some(tick) = ponder {
            (tick, util::boolean(&event.entity.nbt, crate::ponder::BASIN_ABOVE))
        } else {
            (draw.game_time as f32 + draw.partial, valid_block_above(host, event.pos))
        };
        // `headAnimation * .175`: the head lifts, eased, when a basin or tank is above a burner that heats it (a Ponder
        // scene's burner is virtual in Create and never lifts; here the scene says when, and the head goes at once).
        let active = fx_rules::heads_up(heat, above);
        let animation = if ponder.is_some() {
            if active { fx_rules::HEAD_RISE } else { 0.0 }
        } else {
            fx_rules::HEAD_RISE * ease_rise(event.pos, active, draw.game_time as f64 + f64::from(draw.partial))
        };
        // `be.hat` (`TrainHat` in the data, set by Ponder's scenes).
        let hat = util::boolean(&event.entity.nbt, TRAIN_HAT);
        let goggles = util::boolean(&event.entity.nbt, GOGGLES);
        // A Ponder scene keeps the facing; the world's burner looks at the player (`tickAnimation`).
        let angle = if crate::float(&event.entity.nbt, crate::ponder::TICK).is_some() {
            None
        } else {
            let now = draw.game_time as f64 + f64::from(draw.partial);
            world_head_angle(host, event.pos, facing, active, now)
        };
        draw_head(host, draw, &Head { heat, facing, time, hash: hash_of(x, y, z), animation, hat, goggles, angle });
        // The bobbing reads the game time: nothing here is kept.
    }

    /// `BlazeBurnerBlock.getStateForPlacement`: a burner item with a blaze starts smouldering,
    /// the empty one has none, and it faces the player.
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<crate::compat::BlockStateId>> {
        let context = event.context;
        let heat = match context.item.as_str() {
            ID => HeatLevel::Smouldering,
            EMPTY_ITEM => HeatLevel::None,
            _ => return None,
        };
        let facing = create_kinetics::looking(context.yaw, 0.0).opposite();
        let state = level.state_with_property(event.state, "facing", facing.name())?;
        level.state_with_property(state, "blaze", heat.name()).map(Some)
    }

    /// Asked once a tick: only a game with a loaded burner wants to hear impacts.
    fn hears_projectile_impacts(&self, _: &dyn Host, event: &mut HearsProjectileImpactsEvent) {
        let ticked = TICKED.load(Ordering::Relaxed);
        if SEEN.swap(ticked, Ordering::Relaxed) != ticked {
            event.hears = true;
        }
    }

    /// `BlazeBurnerHandler.thrownEggsGetEatenByBurner`: an egg that hits a burner with a blaze is eaten for 80 ticks of fuel.
    fn projectile_impact(&self, host: &mut dyn Host, event: &mut ProjectileImpactEvent<'_>) -> Flow {
        if event.kind != "minecraft:egg" || event.entity.is_some() {
            return Flow::Continue;
        }
        // Create reads the block entity at the hit point's cell; the block hit is the same one but for a rounding.
        let at = event.at.map(|v| v.floor() as i32);
        let Some(pos) = [at, event.block].into_iter().find(|p| host.block(*p) == ID && heat_of(host, *p) != HeatLevel::None) else {
            return Flow::Continue;
        };
        if let Some(entity) = host.mod_block_entity(pos) {
            let old = read(&entity.nbt);
            let mut burner = old;
            let heat = heat_of(host, pos);
            burner.eat_egg();
            if burner != old {
                host.change_mod_block_entity(pos, &mut |e| write(e, old, burner));
                let next = burner.heat_level();
                if next != heat {
                    set_heat(host, pos, next);
                }
            }
        }
        host.remove_entity(event.dimension, event.projectile);
        util::create_sound_at(host, "blaze_munch", pos, 1.0, 1.0);
        Flow::Cancel
    }

    /// `BlazeBurnerBlock.useItemOn` and `LitBlazeBurnerBlock.useItemOn`.
    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        let pos = event.pos;
        let block = host.block(pos);
        if block != ID && block != LIT {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else {
            return Flow::Continue;
        };
        if player.game_mode == util::SPECTATOR {
            return Flow::Continue;
        }
        let uuid = player.uuid;
        let main = host.player_equipment(uuid, EquipmentSlot::MainHand);
        // Sneaking with anything in a hand skips the block's own use.
        if player.sneaking
            && (main.is_some() || host.player_equipment(uuid, EquipmentSlot::OffHand).is_some())
        {
            return Flow::Continue;
        }
        // `BlazeBurnerBlock.useItemOn`: goggles go on a burner with a blaze (the item stays in the hand), and an empty hand
        // takes them off. Each only changes what it should, so the off hand's turn of the same click does nothing.
        if block == ID && heat_of(host, pos) != HeatLevel::None {
            let wearing = host.mod_block_entity(pos).is_some_and(|e| util::boolean(&e.nbt, GOGGLES));
            let put_on = !wearing && main.as_ref().is_some_and(|s| &*s.item == GOGGLES_ITEM);
            let take_off = wearing && main.is_none();
            if put_on || take_off {
                host.change_mod_block_entity(pos, &mut |e| {
                    if put_on {
                        e.nbt.insert(GOGGLES.into(), Tag::Byte(1));
                    } else {
                        util::remove(&mut e.nbt, GOGGLES);
                    }
                });
                return Flow::Cancel;
            }
        }
        let Some(stack) = main else {
            return Flow::Continue;
        };
        // The off hand's turn of a click the burner took (a stack of fuel is used up once more).
        if util::click_repeated(host, uuid, pos) {
            return Flow::Cancel;
        }
        let item = &*stack.item;
        let dimension = host.dimension();
        if block == LIT {
            if item.ends_with("_shovel") {
                // `EXTINGUISH_FLAME_ACTION`: back to an empty burner (no wear on the shovel).
                util::click_taken(host, uuid, pos);
                host.play_sound("minecraft:block.fire.extinguish", util::centre(pos), 4, 0.5, 2.0);
                if let Some(state) = host.default_state(ID) {
                    host.set_block(dimension, pos, state, util::UPDATE_ALL);
                }
                return Flow::Cancel;
            }
            if host.block_property(pos, "flame_type").as_deref() == Some("regular")
                && matches!(item, "minecraft:soul_sand" | "minecraft:soul_soil")
            {
                util::click_taken(host, uuid, pos);
                host.play_sound("minecraft:block.soul_sand.place", util::centre(pos), 4, 1.0, 1.0);
                host.set_block_property(pos, "flame_type", "soul");
                return Flow::Cancel;
            }
            return Flow::Continue;
        }
        let heat = heat_of(host, pos);
        if heat == HeatLevel::None {
            if item == "minecraft:flint_and_steel" {
                util::click_taken(host, uuid, pos);
                host.play_sound("minecraft:item.flintandsteel.use", util::centre(pos), 4, 1.0, 1.0);
                if let Some(state) = host.default_state(LIT) {
                    host.set_block(dimension, pos, state, util::UPDATE_ALL);
                }
                return Flow::Cancel;
            }
            return Flow::Continue;
        }
        if try_insert(host, pos, &stack, player.game_mode == util::CREATIVE) {
            util::click_taken(host, uuid, pos);
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    /// `BlazeBurnerBlockItem.useOn` on a spawner that can spawn Blazes.
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        let pos = event.pos;
        let block = host.block(pos);
        if &*event.stack.item == util::WRENCH && (block == ID || block == LIT) {
            return util::wrench(host, pos, |_| {});
        }
        if &*event.stack.item != EMPTY_ITEM || block != "minecraft:spawner" {
            return Flow::Continue;
        }
        let dimension = host.dimension();
        let capturable = host
            .block_entity_nbt(dimension, pos)
            .is_some_and(|nbt| nbt.contains(CAPTURABLE));
        if !capturable {
            return Flow::Continue;
        }
        give_burner(host, pos);
        Flow::Cancel
    }

    /// `BlazeBurnerBlockItem.interactLivingEntity`: right-click a Blaze with the empty burner.
    fn interact_entity(&self, host: &mut dyn Host, event: &mut InteractEntityEvent<'_>) -> Flow {
        if event.kind != CAPTURABLE || event.stack.is_none_or(|s| &*s.item != EMPTY_ITEM) {
            return Flow::Continue;
        }
        let Ok(id) = u32::try_from(event.entity) else {
            return Flow::Continue;
        };
        let dimension = host.dimension();
        let at = host
            .entity(id)
            .and_then(|entity| host.entity_position(entity))
            .unwrap_or([0.0; 3]);
        if !host.remove_mob(dimension, id) {
            return Flow::Continue;
        }
        capture_sounds(host, at);
        give_burner_item(host);
        Flow::Cancel
    }
}

/// `spawnCaptureEffects` on the server: `BLAZE_HURT` and `FIRE_EXTINGUISH`.
fn capture_sounds(host: &mut dyn Host, at: [f64; 3]) {
    host.play_sound("minecraft:entity.blaze.hurt", at, 5, 0.25, 0.75);
    host.play_sound("minecraft:block.fire.extinguish", at, 5, 0.5, 0.75);
}

fn give_burner(host: &mut dyn Host, pos: [i32; 3]) {
    capture_sounds(host, util::centre(pos));
    give_burner_item(host);
}

/// `giveBurnerItemTo`: one empty burner is spent (not in creative) and a Blaze Burner comes back.
fn give_burner_item(host: &mut dyn Host) {
    let Some(player) = host.acting_player() else {
        return;
    };
    if player.game_mode != util::CREATIVE {
        host.take_items(EMPTY_ITEM, 1);
    }
    let filled = ItemStack::new(ID, 1);
    if let Some(rest) = host.give_stack(player.uuid, filled) {
        util::spawn_item(host, player.position, &rest, [0.0; 3], 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heads_turn_to_the_facing_plus_half_a_turn() {
        assert_eq!((horizontal_angle(Dir::South) + 180.0) % 360.0, 180.0);
        assert_eq!((horizontal_angle(Dir::North) + 180.0) % 360.0, 0.0);
        assert_eq!((horizontal_angle(Dir::West) + 180.0) % 360.0, 90.0);
        assert_eq!((horizontal_angle(Dir::East) + 180.0) % 360.0, -90.0);
    }

    #[test]
    fn the_blaze_model_follows_the_heat() {
        assert_eq!(blaze_model(HeatLevel::Smouldering, true), INERT);
        assert_eq!(blaze_model(HeatLevel::Fading, true), IDLE);
        assert_eq!(blaze_model(HeatLevel::Kindled, true), ACTIVE);
        assert_eq!(blaze_model(HeatLevel::Kindled, false), IDLE);
        assert_eq!(blaze_model(HeatLevel::Seething, true), SUPER_ACTIVE);
        assert_eq!(blaze_model(HeatLevel::Seething, false), SUPER);
    }

    #[test]
    fn the_models_include_the_flame_and_its_sprites() {
        assert!(MODELS.contains(&FLAME) && MODELS.contains(&FLAME_SPRITES));
        assert!(listens(ID) && listens(LIT));
        assert!(!listens("create:basin"));
    }

    #[test]
    fn a_head_that_is_drawn_again_closes_a_quarter_of_the_gap_a_tick() {
        let pos = [900_001, 5, 3];
        // First sight: from 0, no time has passed.
        assert_eq!(ease_rise(pos, true, 100.0), 0.0);
        let one = ease_rise(pos, true, 101.0);
        assert!((one - 0.25).abs() < 1.0e-6);
        // A long gap settles it near the target but not at it; going down is the same chase.
        let up = ease_rise(pos, true, 200.0);
        assert!(up > 0.99 && up < 1.0);
        let down = ease_rise(pos, false, 201.0);
        assert!((down - up * 0.75).abs() < 1.0e-5);
    }

    #[test]
    fn vanilla_fuels_have_their_times() {
        assert_eq!(vanilla_burn_time("minecraft:coal"), Some(1600));
        assert_eq!(vanilla_burn_time("minecraft:oak_planks"), Some(300));
        assert_eq!(vanilla_burn_time("minecraft:stone"), None);
        assert_eq!(vanilla_burn_time("create:cogwheel"), None);
    }

    #[test]
    fn burners_round_trip_through_their_keys() {
        let mut nbt = Compound::new();
        nbt.insert(FUEL_LEVEL.into(), Tag::Int(2));
        nbt.insert(BURN_TIME.into(), Tag::Int(1234));
        nbt.insert(IS_CREATIVE.into(), Tag::Byte(1));
        assert_eq!(
            read(&nbt),
            Burner {
                fuel: FuelType::Special,
                remaining: 1234,
                creative: true
            }
        );
        assert_eq!(rules::MAX_HEAT_CAPACITY, 10_000);
    }
}
