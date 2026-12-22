//! The Controller Rail (`ControllerRailBlock`): a rail whose signal strength sets how fast it drives a cart
//! (`power / 15` of the cart's rail speed) and whose `backwards` flag sets which way. A powered line carries
//! its signal to the rails between (`calculatePower`), and an unpowered rail brings a cart to rest in its
//! middle. The Wrench turns it or flips it. The rules are `create_kinetics::rules::controller_rail`.
//!
//! Known differences from Create:
//! - `onMinecartPass` is polled: each rail is a block entity that looks for carts in its cell every tick, and
//!   the power is worked out every fourth tick (Create does it on neighbour updates).
//! - The block copies `minecraft:powered_rail` as a template, so the vanilla `powered` property exists and
//!   changes on it too; it has no effect on a cart because only the vanilla powered rail block boosts one.
//! - A furnace cart's push (`xPush`, `zPush`) is not set (Horizon reloads no minecart from NBT, so the fields can't
//!   be written); the cart is driven by its velocity alone.
//! - A comparator reads the rail's `power` (`getAnalogOutputSignal`), from the state alone.
//! - The rail doesn't snap to neighbouring rails' direction when curving (`updateDir`) and the item doesn't
//!   copy `backwards` from a neighbour: it faces the placing player's direction.


use std::cell::RefCell;
use std::sync::atomic::{AtomicI64, Ordering};

use create_kinetics::rules::cart_assembler::dir_of_yaw;
use create_kinetics::rules::controller_rail::{self as rules, Pass, Shape, World};
use create_kinetics::{Dir, Pos};
use crate::compat::{
    AnalogOutputEvent, HasAnalogOutputEvent, BlockEntityEvent, BlockEntityTickEvent, BlockEntityTicksEvent, BlockStateId, Compound, Flow, Hooks, Host,
    LevelHost, ServerTickEvent, ServerTickPhase, StateForPlacementEvent, UseItemOnEvent,
};

use crate::util;

pub const ID: &str = rules::ID;
/// How often a rail works its power out, in ticks.
const POWER_EVERY: i64 = 4;

static NOW: AtomicI64 = AtomicI64::new(0);

struct Rails;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Rails)
}

/// What `calculatePower` reads of the level, through the host.
struct Level<'a> {
    host: RefCell<&'a mut dyn Host>,
}

impl World for Level<'_> {
    fn signal(&self, pos: Pos) -> i32 {
        let mut host = self.host.borrow_mut();
        let dimension = host.dimension();
        host.neighbor_signal(dimension, pos)
    }

    fn rail(&self, pos: Pos) -> Option<(Shape, bool)> {
        let host = self.host.borrow();
        if host.block(pos) != ID {
            return None;
        }
        Some((shape_at(&**host, pos)?, host.block_property(pos, "backwards").as_deref() == Some("true")))
    }
}

fn shape_at(host: &dyn Host, pos: Pos) -> Option<Shape> {
    host.block_property(pos, "shape").as_deref().and_then(Shape::from_name)
}

/// The `power` of a state of the Controller Rail (it alone has both `backwards` and `power`); none for any
/// other block's state.
fn power_of(level: &dyn LevelHost, state: BlockStateId) -> Option<i32> {
    let is_rail = ["true", "false"].iter().any(|b| level.state_with_property(state, "backwards", b) == Some(state))
        && level.state_with_property(state, "power", "0").is_some();
    rules::analog_output(is_rail, &|p| level.state_with_property(state, "power", &p.to_string()) == Some(state))
}

fn is_minecart(kind: &str) -> bool {
    kind.starts_with("minecraft:") && kind.ends_with("minecart")
}

/// `canSupportRigidBlock`: the cell holds a block with a full upward face.
fn supports_rigid(host: &dyn Host, pos: Pos) -> bool {
    host.block_collision(pos).iter().any(|b| b[4] >= 0.999 && b[3] - b[0] >= 0.99 && b[5] - b[2] >= 0.99)
}

/// `isStableWith`.
fn stable(host: &dyn Host, pos: Pos, shape: Shape) -> bool {
    let below = util::add(pos, [0, -1, 0]);
    let uphill = util::add(pos, rules::pointing_towards(shape).normal());
    rules::is_stable(shape, supports_rigid(host, below), supports_rigid(host, uphill))
}

impl Hooks for Rails {
    fn block_entity(&self, _: &mut dyn Host, event: &mut BlockEntityEvent<'_>) -> Option<(String, Compound)> {
        (event.block == ID).then(|| (ID.to_owned(), Compound::new()))
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == ID {
            event.ticks = true;
        }
    }

    fn server_tick(&self, _: &mut dyn Host, event: &mut ServerTickEvent<'_>) {
        if let ServerTickPhase::ServerTickStart { world_running: true } = event.phase {
            NOW.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// `ControllerRailBlock.updateState` and `onMinecartPass`.
    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.id != ID {
            return;
        }
        let pos = event.pos;
        let Some(shape) = shape_at(&*host, pos) else { return };
        let backwards = host.block_property(pos, "backwards").as_deref() == Some("true");
        let mut power: i32 = host.block_property(pos, "power").and_then(|p| p.parse().ok()).unwrap_or(0);

        let phase = i64::from(pos[0]).wrapping_mul(31).wrapping_add(i64::from(pos[2]));
        if (NOW.load(Ordering::Relaxed) + phase).rem_euclid(POWER_EVERY) == 0 {
            let level = Level { host: RefCell::new(&mut *host) };
            let next = rules::calculate_power(&level, pos).clamp(0, 15);
            if next != power {
                power = next;
                host.set_block_property(pos, "power", &power.to_string());
                // `placeAndNotify`: comparators below and above hear of it.
                let dimension = host.dimension();
                host.update_signal_neighbors(dimension, pos);
            }
        }

        let dimension = host.dimension();
        let (x, y, z) = (f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2]));
        let carts = host.entities_in(dimension, [x, y, z], [x + 1.0, y + 1.0, z + 1.0]);
        if carts.is_empty() {
            return;
        }
        let acceleration = rules::acceleration_vector(shape, backwards);
        let target = rules::target_speed(rules::MAX_CART_SPEED, power);
        for id in carts {
            let Some(entity) = host.entity(id) else { continue };
            if !host.entity_kind(entity).is_some_and(|kind| is_minecart(&kind)) {
                continue;
            }
            let (Some(motion), Some(at)) = (host.entity_velocity(entity), host.entity_position(entity)) else {
                continue;
            };
            let next = match rules::on_pass(motion, acceleration, target) {
                Pass::Accelerate(v) => v,
                Pass::Decelerate => rules::decelerate([x + 0.5 - at[0], y + 0.5 - at[1], z + 0.5 - at[2]]),
            };
            if next != motion {
                host.entity_set_velocity(entity, next);
            }
        }
    }

    /// `hasAnalogOutputSignal`: always, for a Controller Rail's state.
    fn has_analog_output(&self, level: &dyn LevelHost, event: &mut HasAnalogOutputEvent) {
        if power_of(level, event.state).is_some() {
            event.output = true;
        }
    }

    /// `getAnalogOutputSignal`: the rail's `power`.
    fn analog_output(&self, level: &dyn LevelHost, event: &mut AnalogOutputEvent) {
        if let Some(power) = power_of(level, event.state) {
            event.output = power;
        }
    }

    /// `getStateForPlacement`: facing a positive direction sets `backwards`.
    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockStateId>> {
        let context = event.context;
        if &*context.item != ID {
            return None;
        }
        let backwards = rules::backwards_for_placement(dir_of_yaw(context.yaw));
        level
            .state_with_property(event.state, "backwards", if backwards { "true" } else { "false" })
            .map(Some)
    }

    /// `onWrenched`: the first of the turns the rail would stand on, else the flip; sneaking picks it up.
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        if &*event.stack.item != util::WRENCH || host.block(event.pos) != ID {
            return Flow::Continue;
        }
        let pos = event.pos;
        util::wrench(host, pos, |host| {
            let Some(shape) = shape_at(&*host, pos) else { return };
            let backwards = host.block_property(pos, "backwards").as_deref() == Some("true");
            let Some((next, back)) = rules::wrench(shape, backwards, &|s| stable(&*host, pos, s)) else {
                return;
            };
            if next != shape {
                host.set_block_property(pos, "shape", next.name());
            }
            if back != backwards {
                host.set_block_property(pos, "backwards", if back { "true" } else { "false" });
            }
            // `placeAndNotify`.
            let dimension = host.dimension();
            host.update_signal_neighbors(dimension, pos);
        })
    }
}

/// The direction a rail drives carts, for the assembler that stands for it.
pub fn drives(shape: Shape, backwards: bool) -> Dir {
    rules::acceleration_direction(shape, backwards)
}
