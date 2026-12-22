//! The client half of minecart contraptions: what the carrier rides along with is drawn here, and made solid.
//! Each client tick the structures the server synced (`minecart_contraption::VIEW`, an attachment on the carrier)
//! are read, and the heading each one has turned to is worked out from how its carrier moved
//! (`OrientedContraptionEntity.updateOrientation`, `rules::cart_assembler::Heading`); `render_living_pre` of the
//! carrier then draws the blocks under a pose turned to that heading and cancels the chicken's own drawing.
//!
//! The same pose is reported to the solid module (`solid::registry`, `Side::Client`, `Sample::Oriented`), so the local
//! player stands on and is pushed by the structure as it is by a bearing's (`ContraptionCollider` for
//! `PlayerType.CLIENT`, run from the mixin on the local player's tick). The shapes ride in the synced palette.
//!
//! Unverified in game: that the pose starts where the structure's anchor should be (`CARRIER_LIFT`), that
//! `render_living_pre` is heard for a mob that rides, and the sign of the turn.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use mod_api::AttachmentQueries;

use create_kinetics::rules::cart_assembler::{Heading, Mode};
use create_kinetics::rules::collider_obb::Aabb;
use create_kinetics::rules::contraption::State as BlockState;
use create_kinetics::rules::solid::Solid;
use create_kinetics::Axis;
use crate::compat::{Adapter, BlockEntityDraw, Compound, Host, Hooks, Tag};
use crate::solid::registry::{self, Entry, Side};
use crate::solid::{self, Sample};

use super::contraption::{self as engine, Parsed};
use super::minecart_contraption::{self as carts, CARRIER};
use crate::util;

/// How far the carrier's feet are above where the structure's anchor cell starts (the cart's own height and the
/// passenger offset), in blocks. A guess, to be measured in game. The server's collider uses the same number.
pub const CARRIER_LIFT: f32 = 0.0;
/// How often the set of structures is read again, in client ticks.
const REFRESH: u64 = 5;

struct Shown {
    data: Compound,
    parsed: Arc<Parsed>,
    solid: Arc<Solid>,
    initial_yaw: f32,
    mode: Mode,
    width: f32,
    heading: Heading,
    coupled: bool,
    partner: Option<u32>,
    anchor: create_kinetics::Pos,
    prev: Option<[f64; 3]>,
}

#[derive(Default)]
struct State {
    ticks: u64,
    shown: HashMap<u32, Shown>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);

fn lock() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

struct View;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(View)
}

/// Reads the synced structures, turns each towards where its cart goes and reports its pose to the solid
/// module: once a client tick.
pub fn client_tick(host: &dyn mod_api::ClientHost) {
    let mut state = lock();
    state.ticks += 1;
    if state.ticks % REFRESH == 0 {
        refresh(host, &mut state);
    }
    let dimension = host.dimension();
    let now = host.level(dimension).and_then(|level| level.game_time(host));
    let adapter = Adapter::Client(host);
    for (id, shown) in state.shown.iter_mut() {
        let Some(at) = adapter.entity(*id).and_then(|e| adapter.entity_position(e)) else { continue };
        let at = [at[0], at[1] - f64::from(CARRIER_LIFT), at[2]];
        let pair = shown.coupled.then(|| {
            let first = adapter.vehicle_of(*id).and_then(|cart| adapter.entity(cart).and_then(|e| adapter.entity_position(e)));
            let second = shown.partner.and_then(|p| adapter.entity(p).and_then(|e| adapter.entity_position(e)));
            first.zip(second)
        });
        match pair.flatten() {
            Some((first, second)) => shown.heading.step_coupled(first, second, true),
            None if shown.coupled => shown.heading.prev_yaw = shown.heading.yaw,
            None => {
                shown.heading.step(at, shown.width, shown.mode == Mode::RotationLocked, false);
            }
        }
        let Some(now) = now else { continue };
        let prev = shown.prev.unwrap_or(at);
        shown.prev = Some(at);
        let h = shown.heading;
        let sample = Sample::Oriented {
            now: at,
            prev,
            initial_yaw: shown.initial_yaw,
            yaw: h.yaw,
            prev_yaw: h.prev_yaw,
            pitch: h.pitch,
            prev_pitch: h.prev_pitch,
        };
        registry::put(
            Side::Client,
            dimension,
            carts::key_of(*id),
            Entry { solid: shown.solid.clone(), anchor: shown.anchor, sample, seen: now, token: 0 },
        );
        solid::client::note_dimension(dimension);
    }
}

fn refresh(host: &dyn mod_api::ClientHost, state: &mut State) {
    let dimension = host.dimension();
    let Ok(query) = host.query(&carts::VIEW) else {
        for id in state.shown.keys() {
            registry::forget(Side::Client, dimension, carts::key_of(*id));
        }
        state.shown.clear();
        return;
    };
    let mut seen = Vec::new();
    for row in query.iter().flatten() {
        let mod_api::AttachmentHolder::Entity(entity) = row.holder else { continue };
        let id = entity.id();
        seen.push(id);
        let Some(carried) = carts::read(row.value) else { continue };
        let partner = carried.partner.and_then(|p| u32::try_from(p).ok());
        if let Some(known) = state.shown.get_mut(&id) {
            known.partner = partner;
            if known.data == *row.value {
                continue;
            }
        }
        let extent = carried.moving.extent();
        let start = carried.start_yaw.unwrap_or(carried.initial_yaw) as f32;
        let heading = state.shown.get(&id).map_or_else(|| Heading::new(start), |s| s.heading);
        let prev = state.shown.get(&id).and_then(|s| s.prev);
        let shapes = match util::get(row.value, "Contraption") {
            Some(Tag::Compound(contraption)) => solid::client::palette_shapes(contraption, "Shape"),
            _ => HashMap::new(),
        };
        let solid = Arc::new(solid::build_solid(&carried.moving, Some(Axis::Y), &|s: &BlockState| {
            let boxes: Option<Arc<[Aabb]>> = shapes.get(&solid::shapes::text(s)).cloned();
            boxes.unwrap_or_else(|| solid::shapes::boxes_of(s))
        }));
        state.shown.insert(
            id,
            Shown {
                data: row.value.clone(),
                width: (extent[3] - extent[0] + 1) as f32,
                anchor: carried.moving.anchor,
                parsed: Arc::new(Parsed { extent, moving: carried.moving }),
                solid,
                initial_yaw: carried.initial_yaw as f32,
                mode: carried.mode,
                heading,
                coupled: carried.coupled,
                partner,
                prev,
            },
        );
    }
    state.shown.retain(|id, _| {
        let keep = seen.contains(id);
        if !keep {
            registry::forget(Side::Client, dimension, carts::key_of(*id));
        }
        keep
    });
}

/// Draws the structure of a carrier in its frame and cancels the chicken's own drawing.
pub fn render_living_pre(host: &dyn mod_api::ClientHost, event: &mut mod_api::RenderLivingPreEvent<'_>) -> mod_api::Flow {
    if event.entity.kind != CARRIER {
        return mod_api::Flow::Continue;
    }
    let (parsed, outer, pitch, initial) = {
        let state = lock();
        let Some(shown) = state.shown.get(&event.entity.id) else { return mod_api::Flow::Continue };
        // The pose is turned with the carrier's body (R(-body)); the structure wants, in Create's order, the initial
        // yaw, then the pitch about z, then -yaw: undo the body's turn in the outermost one.
        let yaw = shown.heading.view_yaw(event.entity.partial);
        let pitch = shown.heading.prev_pitch + (shown.heading.pitch - shown.heading.prev_pitch) * event.entity.partial;
        (shown.parsed.clone(), event.entity.body_yaw - yaw, pitch, shown.initial_yaw)
    };
    // SAFETY: `draw` is dropped before this function returns, inside the borrow of `event.draw`.
    let mut draw = unsafe { BlockEntityDraw::new(&mut *event.draw) };
    let adapter = Adapter::Client(host);
    draw.push();
    draw.translate([0.0, -CARRIER_LIFT, 0.0]);
    draw.rotate_about([0.0, 1.0, 0.0], outer, [0.0; 3]);
    if pitch != 0.0 {
        draw.rotate_about([0.0, 0.0, 1.0], pitch, [0.0; 3]);
    }
    draw.rotate_about([0.0, 1.0, 0.0], initial, [0.0; 3]);
    engine::draw_blocks(&adapter, &mut draw, &parsed, [-0.5, 0.0, -0.5]);
    draw.pop();
    mod_api::Flow::Cancel
}

impl Hooks for View {}
