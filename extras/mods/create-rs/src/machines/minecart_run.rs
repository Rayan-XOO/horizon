//! The server's tick of a structure on a cart (`OrientedContraptionEntity.tickContraption`, `AbstractContraptionEntity.tick`):
//! the carrier (`minecart_contraption.rs`) calls [`tick`] each tick it rides. This is where the structure is
//! made to behave like Create's entity:
//!
//! - **heading**: `updateOrientation` ([`Heading`]), from the cart's movement, or from the line between two coupled
//!   carts (`isOnCoupling`);
//! - **actors**: drills, saws, harvesters and the rest work on the structure through the engine's one hook
//!   (`actor::tick`, `Pose::Oriented`, `Carrier::Minecart`); the structure's chests and barrels share storage
//!   (`portable_interface_storage`) as they do on a piston or a bearing, and a drop goes into them first;
//!   `ROTATE_PAUSED` holds the actors while the structure turns (`rules::actors_tick`);
//! - **stalling**: an actor that stalls the structure holds the cart still and gives its motion back when it lets go
//!   ([`Stall`], `motionBeforeStall`);
//! - **furnace carts**: fuel is taken from the structure's storage and the cart is pushed along its motion
//!   (`powerFurnaceCartWithFuelFromStorage`, [`FurnaceFuel`]);
//! - **solid**: the structure's pose goes to `solid::registry` (`Sample::Oriented`) each tick, and the level tick's
//!   collider pushes mobs and items with it (`ContraptionCollider`); the local player's half is `minecart_view.rs`.
//!
//! Known differences from Create:
//! - A furnace cart's own `Fuel`, `PushX` and `PushZ` can't be written (Horizon reloads no minecart from NBT): the
//!   fuel taken from the structure is counted here, and the push is a velocity set each tick.
//! - Storage of the cart itself (`addExtraInventories`: a chest cart's chest) is not joined to the structure's:
//!   Horizon has no handle on a minecart's inventory.
//! - Portable Storage Interfaces don't hold a cart's structure still (`PortableStorageInterfaceMovement` is for
//!   the block-entity controllers).
//! - The server never writes the heading to a client: each side works it out from the same carts.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use create_kinetics::rules::actor::{Carrier, Structure};
use create_kinetics::rules::cart_assembler::{self as rules, Heading, Hold, Mode, Stall, FurnaceFuel};
use create_kinetics::rules::solid::Solid;
use create_kinetics::{Axis, Pos};

use crate::compat::{Compound, Holder, Host, ModBlockEntity, Tag};
use crate::solid::registry::{self, Entry, Side};
use crate::solid::{self, Sample};
use crate::util;

use super::actor;
use super::contraption::{self as engine, Live};
use super::coupling;
use super::minecart_contraption::{self as carts, key_of};
use super::minecart_view::CARRIER_LIFT;
use super::portable_interface_motion::Pose;

/// How often a coupled structure looks for its partner cart again, in ticks.
const PARTNER_EVERY: u64 = 20;
/// How often a furnace cart's own fuel is read, in ticks.
const FUEL_EVERY: u64 = 20;

/// One structure's memory between ticks.
struct Runtime {
    /// The carrier's saved structure, as an entity the actors work on (`Contraption` inside).
    entity: ModBlockEntity,
    /// What the carrier's synced attachment holds.
    view: Compound,
    live: Arc<Live>,
    solid: Option<(usize, Arc<Solid>)>,
    mode: Mode,
    initial_yaw: f32,
    width: f32,
    heading: Heading,
    stall: Stall,
    fuel: FurnaceFuel,
    own_fuel: i32,
    coupled: bool,
    cart: Option<u32>,
    partner: Option<u32>,
    prev: Option<[f64; 3]>,
    ticks: u64,
}

static RUNTIMES: LazyLock<Mutex<HashMap<u32, Runtime>>> = LazyLock::new(Default::default);

fn runtimes() -> std::sync::MutexGuard<'static, HashMap<u32, Runtime>> {
    RUNTIMES.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct Run;

pub fn hooks() -> Box<dyn crate::compat::Hooks> {
    Box::new(Run)
}

impl crate::compat::Hooks for Run {}

/// A carrier's structure is gone (set down, picked up): the actors stop (`Contraption.stop`) and what it was doing is
/// forgotten. Returns the structure as the actors left it, when it had been running.
pub fn forget(host: &mut dyn Host, carrier: u32) -> Option<engine::Moving> {
    let dimension = host.dimension();
    let key = key_of(carrier);
    let mut left = None;
    if let Some(rt) = runtimes().remove(&carrier) {
        actor::stop(host, key, &rt.entity.nbt);
        left = engine::live(dimension, key, &rt.entity.nbt).map(|live| live.moving.clone());
    }
    engine::forget_live(dimension, key);
    registry::forget_both(dimension, key);
    left
}

/// The heading a carrier's structure has now, for setting it down turned the way it faces.
pub fn heading_of(carrier: u32) -> Option<f32> {
    runtimes().get(&carrier).map(|rt| rt.heading.yaw)
}

/// The cart a coupled structure's carrier has as a partner, and whether `cart` is one of the pair
/// (`MinecartController.isCoupledThroughContraption`).
pub fn is_coupled_through_contraption(cart: u32) -> bool {
    runtimes().values().any(|rt| rt.coupled && (rt.cart == Some(cart) || rt.partner == Some(cart)))
}

/// The partner cart of the coupled structure on `carrier`.
pub fn partner_of(carrier: u32) -> Option<u32> {
    runtimes().get(&carrier).and_then(|rt| rt.partner)
}

/// Asks the game for the collision shape of each state of a structure not asked about yet, so the synced
/// attachment (and so a client's collision) carries them. Whether any was new.
pub fn fill_shapes(host: &mut dyn Host, cell: Pos, moving: &engine::Moving) -> bool {
    let dimension = host.dimension();
    let server = host.new_server();
    let Some(level) = server.level(dimension) else { return false };
    solid::shapes::fill(&*server, level, cell, moving.blocks.iter().map(|b| &b.state))
}

impl Runtime {
    fn load(host: &mut dyn Host, carrier: u32) -> Option<Runtime> {
        let dimension = host.dimension();
        let nbt = carts::DATA.get_existing(host.new_server(), Holder::Entity(carrier)).ok().flatten()?;
        let carried = carts::read(&nbt)?;
        let view = carts::VIEW
            .get_existing(host.new_server(), Holder::Entity(carrier))
            .ok()
            .flatten()
            .unwrap_or_default();
        let live = engine::live(dimension, key_of(carrier), &nbt)?;
        let extent = live.moving.extent();
        let start = carried.start_yaw.unwrap_or(carried.initial_yaw) as f32;
        Some(Runtime {
            entity: ModBlockEntity { id: "create:cart_contraption".to_owned(), nbt, items: Vec::new(), data: Vec::new() },
            view,
            live,
            solid: None,
            mode: carried.mode,
            initial_yaw: carried.initial_yaw as f32,
            width: (extent[3] - extent[0] + 1) as f32,
            heading: Heading::new(start),
            stall: Stall::default(),
            fuel: FurnaceFuel::default(),
            own_fuel: 0,
            coupled: carried.coupled,
            cart: None,
            partner: None,
            prev: None,
            ticks: 0,
        })
    }

    /// Writes the structure back into the carrier's attachments after an actor changed it.
    fn persist(&mut self, host: &mut dyn Host, carrier: u32) {
        let server = host.new_server();
        let _ = carts::DATA.set(&mut *server, Holder::Entity(carrier), self.entity.nbt.clone());
        self.write_view(host, carrier, true);
    }

    /// Rewrites the synced half when it differs from what is there.
    fn write_view(&mut self, host: &mut dyn Host, carrier: u32, structure_changed: bool) {
        let mut view = self.view.clone();
        if structure_changed {
            view.insert("Contraption".into(), Tag::Compound(self.live.moving.to_nbt(true)));
        }
        match self.partner {
            Some(p) => {
                view.insert("PartnerId".into(), Tag::Int(p as i32));
            }
            None => {
                util::remove(&mut view, "PartnerId");
            }
        }
        if view != self.view {
            let _ = carts::VIEW.set(host.new_server(), Holder::Entity(carrier), view.clone());
            self.view = view;
        }
    }
}

/// One server tick of the structure on `carrier` (which rides a cart). Called from the carrier's entity tick.
pub fn tick(host: &mut dyn Host, carrier: u32) {
    let Some(cart) = host.vehicle_of(carrier) else { return };
    let Some(existing) = runtimes().remove(&carrier) else {
        // First sight: load now, work from the next tick.
        if let Some(rt) = Runtime::load(host, carrier) {
            runtimes().insert(carrier, rt);
        }
        return;
    };
    let mut rt = existing;
    step(host, carrier, cart, &mut rt);
    runtimes().insert(carrier, rt);
}

fn position(host: &mut dyn Host, id: u32) -> Option<[f64; 3]> {
    let entity = host.entity(id)?;
    host.entity_position(entity)
}

fn step(host: &mut dyn Host, carrier: u32, cart: u32, rt: &mut Runtime) {
    rt.ticks += 1;
    rt.cart = Some(cart);
    let dimension = host.dimension();
    let key = key_of(carrier);
    let now = util::game_time(host);
    let Some(carrier_at) = position(host, carrier) else { return };
    let at = [carrier_at[0], carrier_at[1] - f64::from(CARRIER_LIFT), carrier_at[2]];
    let cart_at = position(host, cart).unwrap_or(carrier_at);

    // The partner of a coupled structure.
    if rt.coupled && (rt.partner.is_none() || rt.ticks % PARTNER_EVERY == 0) {
        let partners = coupling::partners_of(host, cart);
        let next = rt.partner.filter(|p| partners.contains(p)).or_else(|| partners.first().copied());
        if next != rt.partner {
            rt.partner = next;
            rt.write_view(host, carrier, false);
        }
    }

    // `updateOrientation`.
    let partner_at = rt.partner.and_then(|p| position(host, p));
    let mut rotating = false;
    match (rt.coupled, partner_at) {
        (true, Some(second)) => rt.heading.step_coupled(cart_at, second, true),
        // `getCoupledCartsIfPresent() == null`: the heading stays.
        (true, None) => rt.heading.prev_yaw = rt.heading.yaw,
        (false, _) => rotating = rt.heading.step(at, rt.width, rt.mode == Mode::RotationLocked, rt.stall.stalled),
    }

    // `tickActors`, unless `ROTATE_PAUSED` and turning.
    let initial = f64::from(rt.initial_yaw);
    let yaw = f64::from(rt.heading.yaw);
    let origin = |_: f64| [at[0] - 0.5, at[1], at[2] - 0.5];
    let angle = |_: f64| initial - yaw;
    let pose = Pose::Oriented { origin: &origin, angle: &angle };
    let mut stalled = rt.stall.stalled;
    if rules::actors_tick(rt.mode, rotating) {
        stalled = actor::tick(host, key, &mut rt.entity, &pose, now, Carrier::Minecart, Structure::Other);
    }

    // A stalled structure holds its cart.
    let velocity = host.entity(cart).and_then(|e| host.entity_velocity(e)).unwrap_or([0.0; 3]);
    match rt.stall.step(stalled, velocity) {
        Hold::Free => {}
        Hold::Stop => {
            if velocity != [0.0; 3] {
                if let Some(entity) = host.entity(cart) {
                    host.entity_set_velocity(entity, [0.0; 3]);
                }
            }
        }
        Hold::Restore(motion) => {
            if let Some(entity) = host.entity(cart) {
                host.entity_set_velocity(entity, motion);
            }
        }
    }

    // A furnace cart burns the structure's coal and is pushed.
    if !stalled && host.entity(cart).and_then(|e| host.entity_kind(e)).as_deref() == Some("minecraft:furnace_minecart") {
        if rt.ticks % FUEL_EVERY == 1 {
            rt.own_fuel = own_fuel(host, cart);
        }
        let mut take = || actor::take_one(host, key, &mut rt.entity, &rules::FUEL_ITEMS);
        let push = rt.fuel.step(rt.own_fuel, &mut take);
        if push {
            if let Some(motion) = rules::furnace_push(velocity) {
                if motion != velocity {
                    if let Some(entity) = host.entity(cart) {
                        host.entity_set_velocity(entity, motion);
                    }
                }
            }
        }
    }

    // What the actors changed goes back into the carrier.
    if let Some(live) = engine::live(dimension, key, &rt.entity.nbt) {
        if !Arc::ptr_eq(&live, &rt.live) {
            rt.live = live;
            rt.persist(host, carrier);
        }
    }

    // The solid.
    let cell = [at[0].floor() as i32, at[1].floor() as i32, at[2].floor() as i32];
    let solid = solid_of(host, rt, cell);
    let prev = rt.prev.unwrap_or(at);
    rt.prev = Some(at);
    let h = rt.heading;
    let sample = Sample::Oriented {
        now: at,
        prev,
        initial_yaw: rt.initial_yaw,
        yaw: h.yaw,
        prev_yaw: h.prev_yaw,
        pitch: h.pitch,
        prev_pitch: h.prev_pitch,
    };
    registry::put(Side::Server, dimension, key, Entry { solid, anchor: rt.live.moving.anchor, sample, seen: now, token: 0 });
}

/// A furnace cart's own `Fuel`, from its saved data.
fn own_fuel(host: &mut dyn Host, cart: u32) -> i32 {
    let Some(entity) = host.entity(cart) else { return 0 };
    let Some(nbt) = host.entity_nbt(entity) else { return 0 };
    match util::get(&nbt, "Fuel") {
        Some(Tag::Short(v)) => i32::from(*v),
        Some(Tag::Int(v)) => *v,
        _ => 0,
    }
}

/// The structure's solid, built once for each state of the structure.
fn solid_of(host: &mut dyn Host, rt: &mut Runtime, cell: Pos) -> Arc<Solid> {
    let token = Arc::as_ptr(&rt.live) as usize;
    if let Some((known, solid)) = &rt.solid {
        if *known == token {
            return solid.clone();
        }
    }
    fill_shapes(host, cell, &rt.live.moving);
    let solid = Arc::new(solid::build_solid(&rt.live.moving, Some(Axis::Y), &solid::shapes::boxes_of));
    rt.solid = Some((token, solid.clone()));
    solid
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_carrier_is_known_to_nothing_before_it_ticks() {
        assert!(heading_of(u32::MAX - 1).is_none());
        assert!(!is_coupled_through_contraption(u32::MAX - 1));
        assert!(partner_of(u32::MAX - 1).is_none());
    }

    #[test]
    fn each_carrier_has_its_own_key_in_the_engine() {
        assert_ne!(key_of(1), key_of(2));
        assert_eq!(key_of(7), key_of(7));
    }
}
