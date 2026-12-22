//! The Cart Assembler (`CartAssemblerBlock`, `CartAssemblerBlockEntity`, `CartAssemblerBlockItem`): a rail that
//! builds a structure onto a minecart passing over it and sets it down again, by its rail type and its
//! redstone signal. The structure and its carrier are `minecart_contraption.rs`; the rules are
//! `create_kinetics::rules::cart_assembler`.
//!
//! Known differences from Create:
//! - A passing cart is found by the block entity looking in its cell each tick (`onMinecartPass` is not
//!   heard), with Create's 8 tick cooldown.
//! - The movement mode (`CartMovementMode`) is a scroll option box on the two sides across the rail
//!   (`value_box*.rs`, `Slot::CartAssembler`), saved as `ScrollValue` like every scroll option.
//! - `powered` is polled from the neighbouring signal each tick (`neighborChanged`).
//! - The item turns the rail clicked into an assembler; it never places as a plain block.
//! - A second assembler in the structure with a cart on it (`connectedCart`) couples the two carts and the
//!   structure spans them (`minecart_contraption.rs`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex};

use create_kinetics::rules::cart_assembler::{self as rules, Action, Mode, RailType};
use create_kinetics::rules::contraption::State;
use create_kinetics::rules::controller_rail::{self as controller, Shape};
use create_kinetics::rules::controller_rail::Rotation;
use create_kinetics::{Axis, Dir, Pos};
use crate::compat::TextExt;
use crate::compat::{
    BlockEntityEvent, BlockEntityTickEvent, BlockEntityTicksEvent, BlockEntityUpdateTagEvent, Compound, Flow, Hooks, Host,
    ServerTickEvent, ServerTickPhase, Tag, Text, UseItemOnEvent,
};

use super::contraption as engine;
use super::minecart_contraption as carts;
use crate::util;

pub const ID: &str = "create:cart_assembler";
/// `ScrollOptionBehaviour`'s saved value; `Mode` is what an earlier build of this port saved.
const MODE: &str = "ScrollValue";
const OLD_MODE: &str = "Mode";

static NOW: AtomicI64 = AtomicI64::new(0);
/// When each assembler last looked at a cart (`ticksSinceMinecartUpdate`).
static LAST: LazyLock<Mutex<HashMap<(String, Pos), i64>>> = LazyLock::new(Default::default);

struct Assemblers;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Assemblers)
}

fn is_minecart(kind: &str) -> bool {
    kind.starts_with("minecraft:") && kind.ends_with("minecart")
}

fn mode_of(nbt: &Compound) -> Mode {
    match util::get(nbt, MODE).or_else(|| util::get(nbt, OLD_MODE)) {
        Some(Tag::Int(i)) => Mode::from_index(*i),
        _ => Mode::default(),
    }
}

/// A full cube, for `isRedstoneConductor`.
fn conducts(host: &dyn Host, pos: Pos) -> bool {
    host.block_collision(pos)
        .iter()
        .any(|b| b[3] - b[0] >= 0.99 && b[4] - b[1] >= 0.99 && b[5] - b[2] >= 0.99)
}

fn motion_direction(motion: [f64; 3]) -> Dir {
    if motion[0].abs() >= motion[2].abs() {
        if motion[0] >= 0.0 { Dir::East } else { Dir::West }
    } else if motion[2] >= 0.0 {
        Dir::South
    } else {
        Dir::North
    }
}

fn rail_item(kind: RailType) -> &'static str {
    kind.block()
}

fn state_of(host: &dyn Host, pos: Pos) -> Option<(String, bool, RailType, bool)> {
    let shape = host.block_property(pos, "shape")?;
    let backwards = host.block_property(pos, "backwards").as_deref() == Some("true");
    let rail = RailType::from_name(&host.block_property(pos, "rail_type")?)?;
    let powered = host.block_property(pos, "powered").as_deref() == Some("true");
    Some((shape, backwards, rail, powered))
}

/// `CartAssemblerBlockEntity.tryAssemble` for one cart.
fn try_assemble(host: &mut dyn Host, pos: Pos, cart: u32, nbt: &Compound) -> Result<(), create_kinetics::rules::contraption::Fail> {
    let Some((shape, backwards, rail, powered)) = state_of(&*host, pos) else { return Ok(()) };
    let has_passengers = !carts::passengers(host, cart).is_empty();
    let action = rules::action_for_cart(rail, powered, has_passengers);
    if action.should_assemble() && !has_passengers {
        carts::assemble(host, pos, cart, &shape, backwards, mode_of(nbt))?;
    }
    if action.should_disassemble() {
        carts::disassemble(host, pos, cart, rules::horizontal_direction(&shape, backwards));
    }
    let Some(entity) = host.entity(cart) else { return Ok(()) };
    let speed = controller::MAX_CART_SPEED;
    match action {
        Action::AssembleAccelerate => {
            let motion = host.entity_velocity(entity).unwrap_or([0.0; 3]);
            if rules::is_moving(motion) {
                let axis = if shape == "east_west" { Axis::X } else { Axis::Z };
                let facing = rules::accelerate_direction(motion_direction(motion), axis, &|d| {
                    conducts(&*host, util::add(pos, d.normal()))
                });
                host.entity_set_velocity(entity, rules::accelerate_to(facing, speed));
            }
        }
        Action::AssembleAccelerateDirectional => {
            if let Some(s) = Shape::from_name(&shape) {
                let v = controller::acceleration_vector(s, backwards);
                host.entity_set_velocity(
                    entity,
                    [f64::from(v[0]) * speed, f64::from(v[1]) * speed, f64::from(v[2]) * speed],
                );
            }
        }
        Action::DisassembleBrake => {
            if let Some(at) = host.entity_position(entity) {
                let c = util::centre(pos);
                host.entity_set_velocity(entity, rules::brake([c[0] - at[0], c[1] - at[1], c[2] - at[2]]));
            }
        }
        _ => {}
    }
    Ok(())
}

/// `CartAssemblerBlockEntity.disassemble`'s check on the other cart of a coupled structure: it stands on a Cart
/// Assembler whose action for it disassembles (`getActionForCart(..).shouldDisassemble()`).
pub(crate) fn cart_on_disassembler(host: &mut dyn Host, cart: u32) -> bool {
    let Some(at) = host.entity(cart).and_then(|e| host.entity_position(e)) else { return false };
    let cell = [at[0].floor() as i32, at[1].floor() as i32, at[2].floor() as i32];
    if host.block(cell) != ID {
        return false;
    }
    let Some((_, _, rail, powered)) = state_of(&*host, cell) else { return false };
    let has_passengers = !carts::passengers(host, cart).is_empty();
    rules::action_for_cart(rail, powered, has_passengers).should_disassemble()
}

/// `CartAssemblerBlockItem.tryPlaceAssembler`: the rail clicked becomes an assembler.
fn place_on_rail(host: &mut dyn Host, pos: Pos, player: u128, facing: Dir, creative: bool) -> bool {
    let block = host.block(pos);
    let Some(kind) = RailType::of_block(&block) else {
        host.action_bar(player, Text::translate_with_fallback("create.block.cart_assembler.invalid", "Place a Cart Assembler on a rail", vec![]));
        return false;
    };
    let Some(shape) = host.block_property(pos, "shape") else { return false };
    if !rules::is_assembler_shape(&shape) {
        return false;
    }
    let backwards = match host.block_property(pos, "backwards") {
        Some(b) => b == "true",
        None => rules::backwards_for_player(facing),
    };
    let state = State::new(ID)
        .with("shape", &shape)
        .with("rail_type", kind.name())
        .with("backwards", if backwards { "true" } else { "false" });
    if !engine::place_state(host, pos, &state) {
        return false;
    }
    if !creative {
        host.take_items(ID, 1);
    }
    true
}

impl Hooks for Assemblers {
    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        (event.block == ID).then(|| (ID.to_owned(), Compound::new()))
    }

    /// An empty tag: the value boxes add the saved `ScrollValue` to every block's tag (`value_box::decorate`).
    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        (event.entity.id == ID).then(Compound::new)
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == ID {
            event.ticks = true;
        }
    }

    fn server_tick(&self, _: &mut dyn Host, event: &mut ServerTickEvent<'_>) {
        if let ServerTickPhase::ServerTickStart { world_running: true } = event.phase {
            let now = NOW.fetch_add(1, Ordering::Relaxed) + 1;
            if now % 1200 == 0 {
                if let Ok(mut last) = LAST.lock() {
                    last.retain(|_, seen| now - *seen < 1200);
                }
            }
        }
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.id != ID {
            return;
        }
        let pos = event.pos;
        let dimension = host.dimension();
        // `neighborChanged`: POWERED follows the signal.
        let powered_now = host.neighbor_signal(dimension, pos) > 0;
        let powered = host.block_property(pos, "powered").as_deref() == Some("true");
        if powered_now != powered {
            host.set_block_property(pos, "powered", if powered_now { "true" } else { "false" });
        }
        // `onMinecartPass`: a cart in the cell.
        let (x, y, z) = (f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]));
        let mut cart = None;
        for id in host.entities_in(dimension, [x, y, z], [x + 1.0, y + 1.0, z + 1.0]) {
            let Some(entity) = host.entity(id) else { continue };
            let Some(kind) = host.entity_kind(entity) else { continue };
            if is_minecart(&kind) && rules::can_assemble_to(&kind, kind == "minecraft:minecart") {
                cart = Some(id);
                break;
            }
        }
        let Some(cart) = cart else { return };
        let now = NOW.load(Ordering::Relaxed);
        let key = (dimension.to_owned(), pos);
        {
            let Ok(mut last) = LAST.lock() else { return };
            if last.get(&key).is_some_and(|seen| now - seen < i64::from(rules::ASSEMBLY_COOLDOWN)) {
                return;
            }
            last.insert(key, now);
        }
        let result = try_assemble(host, pos, cart, &event.entity.nbt);
        let changed = engine::store_exception(&mut *event.entity, result.as_ref().err());
        if changed {
            host.block_entity_sync(pos);
        }
    }

    /// The item makes a rail into an assembler; a rail item swaps the rail type; the Wrench turns it.
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        let pos = event.pos;
        let item: &str = &event.stack.item;
        if item == ID {
            let Some(player) = host.acting_player() else { return Flow::Cancel };
            if util::click_repeated_anywhere(host, player.uuid) {
                return Flow::Cancel;
            }
            util::click_taken(host, player.uuid, pos);
            let facing = rules::dir_of_yaw(player.yaw);
            if place_on_rail(host, pos, player.uuid, facing, player.game_mode == util::CREATIVE) {
                util::create_sound_at(host, "wrench_rotate", pos, 0.5, 1.0);
            }
            return Flow::Cancel;
        }
        if host.block(pos) != ID {
            return Flow::Continue;
        }
        if item == util::WRENCH {
            return wrench(host, pos);
        }
        // `useItemOn`: another rail replaces the one the assembler stands for.
        let Some(held) = RailType::of_block(item) else { return Flow::Continue };
        let Some((_, _, current, _)) = state_of(&*host, pos) else { return Flow::Continue };
        if held == current {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        if util::click_repeated_anywhere(host, player.uuid) {
            return Flow::Cancel;
        }
        util::click_taken(host, player.uuid, pos);
        host.set_block_property(pos, "rail_type", held.name());
        if player.game_mode != util::CREATIVE {
            host.take_items(item, 1);
            host.give_items(rail_item(current), 1);
        }
        Flow::Cancel
    }
}

/// `onWrenched`: a quarter turn of the assembler (shape and `backwards`).
fn rotate(host: &mut dyn Host, pos: Pos) {
    let Some(shape) = host.block_property(pos, "shape").as_deref().and_then(Shape::from_name) else { return };
    let backwards = host.block_property(pos, "backwards").as_deref() == Some("true");
    let (next, back) = controller::rotate(shape, backwards, Rotation::Clockwise90);
    host.set_block_property(pos, "shape", next.name());
    host.set_block_property(pos, "backwards", if back { "true" } else { "false" });
    let dimension = host.dimension();
    host.update_signal_neighbors(dimension, util::add(pos, [0, -1, 0]));
}

/// `onSneakWrenched`: back to the plain rail, the assembler item returned to a survival player.
fn pick_up(host: &mut dyn Host, pos: Pos) {
    let Some((shape, backwards, rail, _)) = state_of(&*host, pos) else { return };
    if let Some(player) = host.acting_player() {
        if player.game_mode != util::CREATIVE {
            host.give_items(ID, 1);
        }
    }
    let (block, props) = rules::rail_state(rail, &shape, backwards);
    let mut state = State::new(&block);
    for (k, v) in &props {
        state = state.with(k, v);
    }
    engine::place_state(host, pos, &state);
}

/// What the Wrench does to an assembler, called from `use_item_on`.
pub(crate) fn wrench(host: &mut dyn Host, pos: Pos) -> Flow {
    let sneaking = host.acting_player().is_some_and(|p| p.sneaking);
    if sneaking {
        pick_up(host, pos);
        util::wrench_remove_sound(host, pos);
    } else {
        rotate(host, pos);
        util::wrench_rotate_sound(host, pos);
    }
    Flow::Cancel
}
