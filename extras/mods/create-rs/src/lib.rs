//! Create for Horizon, rewritten in Rust: the hooks that put `create-kinetics` in the game.
//!
//! Each kinetic block has a block entity. On the server its tick reports the block to the
//! mod's table of networks and reads back its speed; the table is solved at the start of a
//! server tick whenever a block appeared, changed or went away. Clients get the speed in the
//! block entity's update tag and draw the block turning.

//!
//! The blocks of the first slices (the kinetics core, the depot, the belt, the press) are handled
//! by [`Core`] here. Every later machine is a module of its own under `machines/`, a `Hooks` of
//! its own. The Ponder viewer is under `ponder/`. `forward.rs` hands each hook to the modules.

mod belt;
mod clock;
mod compat;
mod depot;
mod draw;
mod forward;
pub(crate) mod kinetic;
mod machines;
mod parts;
mod parts_gen;
mod ponder;
mod press;
pub(crate) mod recipes;
pub(crate) mod signals;
pub mod solid;
pub(crate) mod util;

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex, MutexGuard};

use create_kinetics::generators::{
    CRANK_CAPACITY, CRANK_EXHAUSTION, CRANK_TICKS, WHEEL_CAPACITY, crank_speed, preferred_shaft,
    wheel_score, wheel_speed,
};
use create_kinetics::{Axis, Dir, Kind, Networks, Node, looking};
use crate::compat::{
    BlockEntityContainerEvent, BlockEntityEvent, ContainerAcceptsEvent, BlockEntityRenderBoundingBoxEvent, DestroyBlockEvent, BlockEntitySubmitEvent, BlockEntityTickEvent,
    BlockEntityTicksEvent, BlockEntityUpdateTagEvent, BlockStateId, Compound, Direction,
    EquipmentSlot, Flow, Hooks, Host, LevelHost, ModContainer, PlaceBlockEvent,
    RightClickBlockEvent, ServerTickEvent, ServerTickPhase, StandaloneModelsEvent,
    StateForPlacementEvent, Tag, UseItemOnEvent,
};

pub(crate) fn create_hooks() -> Box<dyn Hooks> {
    let mut modules: Vec<Box<dyn Hooks>> = vec![Box::new(Core)];
    modules.extend(machines::all());
    modules.push(Box::new(ponder::Ponder::default()));
    Box::new(forward::Create { modules })
}

/// Every kinetic block the server ticks, whichever module it belongs to.
static NETWORKS: LazyLock<Mutex<Networks>> = LazyLock::new(Mutex::default);

/// The table, never held across a call into the game: a block breaking runs hooks again.
pub(crate) fn networks() -> MutexGuard<'static, Networks> {
    NETWORKS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The block entity's speed in RPM, saved and sent to clients.
const SPEED: &str = "Speed";
/// The speed a Creative Motor makes, saved with it.
/// `CreativeMotorBlockEntity` saved its speed as the scroll value (`ScrollValueBehaviour.write`); the older
/// `GeneratedSpeed` of this port is still read.
const SCROLL_VALUE: &str = "ScrollValue";
const GENERATED: &str = "GeneratedSpeed";
/// Create's default for a Creative Motor.
const MOTOR_DEFAULT: f32 = 16.0;
/// Stress units a Creative Motor gives per RPM (Create's `creativeMotor` capacity).
const MOTOR_CAPACITY: f32 = 16384.0;
const WRENCH: &str = "create:wrench";
/// Ticks a Hand Crank keeps turning, counting down from each click.
const IN_USE: &str = "InUse";
/// Whether the last click on a Hand Crank was made sneaking: it turns backwards.
const BACKWARDS: &str = "Backwards";
const SURVIVAL: i32 = 0;
const CREATIVE: i32 = 1;
const SPECTATOR: i32 = 3;

/// Which of the mod's kinetic blocks `id` (`create:shaft`) is, without its state.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Block {
    Shaft,
    Cogwheel,
    LargeCogwheel,
    Gearbox,
    Motor,
    HandCrank,
    WaterWheel,
    Press,
}

impl Block {
    fn of(id: &str) -> Option<Self> {
        Some(match id.strip_prefix("create:")? {
            "shaft" => Block::Shaft,
            "cogwheel" => Block::Cogwheel,
            "large_cogwheel" => Block::LargeCogwheel,
            "gearbox" => Block::Gearbox,
            "creative_motor" => Block::Motor,
            "hand_crank" => Block::HandCrank,
            "water_wheel" => Block::WaterWheel,
            "mechanical_press" => Block::Press,
            _ => return None,
        })
    }

    /// The block with its state: `property` reads one of the state's properties.
    fn kind<'a>(self, property: impl Fn(&str) -> Option<&'a str>) -> Option<Kind> {
        let axis = || property("axis").and_then(Axis::from_name);
        Some(match self {
            Block::Shaft => Kind::Shaft(axis()?),
            Block::Cogwheel => Kind::Cogwheel(axis()?),
            Block::LargeCogwheel => Kind::LargeCogwheel(axis()?),
            Block::Gearbox => Kind::Gearbox(axis()?),
            Block::Motor => Kind::Motor(property("facing").and_then(Dir::from_name)?),
            Block::HandCrank => Kind::Crank(property("facing").and_then(Dir::from_name)?),
            Block::WaterWheel => Kind::WaterWheel(axis()?),
            Block::Press => press::kind(property("facing").and_then(Dir::from_name)?),
        })
    }
}

fn int<K: Ord + for<'a> From<&'a str>>(nbt: &BTreeMap<K, Tag>, key: &str) -> i32 {
    match nbt.get(&K::from(key)) {
        Some(Tag::Int(value)) => *value,
        Some(Tag::Byte(value)) => i32::from(*value),
        _ => 0,
    }
}

fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// A compound's float, whatever its key type is called.
fn float<K: Ord + for<'a> From<&'a str>>(nbt: &BTreeMap<K, Tag>, key: &str) -> Option<f32> {
    match nbt.get(&K::from(key))? {
        Tag::Float(bits) => Some(f32::from_bits(*bits)),
        _ => None,
    }
}

fn set_float(nbt: &mut Compound, key: &str, value: f32) {
    nbt.insert(key.into(), Tag::Float(value.to_bits()));
}

fn dir(direction: Direction) -> Dir {
    match direction {
        Direction::Down => Dir::Down,
        Direction::Up => Dir::Up,
        Direction::North => Dir::North,
        Direction::South => Dir::South,
        Direction::West => Dir::West,
        Direction::East => Dir::East,
    }
}

/// The first slices: shafts, cogwheels, the gearbox, the generators, the depot, the belt and the
/// press.
struct Core;

impl Core {
    fn networks(&self) -> MutexGuard<'static, Networks> {
        networks()
    }

    fn draw_entity(
        host: &dyn Host,
        draw: &mut crate::compat::BlockEntityDraw,
        name: &str,
        pos: [i32; 3],
        state: BlockStateId,
        entity: &crate::compat::ModBlockEntity,
    ) {
        if name == depot::ID {
            depot::draw(host, draw, entity);
            return;
        }
        if name == belt::ID {
            let facing = host.block_state_property(state, "facing").and_then(Dir::from_name);
            let part = host
                .block_state_property(state, "part")
                .and_then(create_kinetics::belt::Part::from_name);
            let slope = host
                .block_state_property(state, "slope")
                .and_then(create_kinetics::belt::Slope::from_name);
            if let (Some(facing), Some(slope), Some(part)) = (facing, slope, part) {
                belt::draw(host, draw, facing, slope, part, entity);
            }
            return;
        }
        let Some(block) = Block::of(name) else {
            return;
        };
        if block == Block::Press {
            if let Some(facing) = host
                .block_state_property(state, "facing")
                .and_then(Dir::from_name)
            {
                press::draw(host, draw, pos, facing, &entity.nbt);
            }
            return;
        }
        let Some(kind) = block.kind(|key| host.block_state_property(state, key)) else {
            return;
        };
        let speed = float(&entity.nbt, SPEED).unwrap_or(0.0);
        let material = match entity.nbt.get(&"Material".into()) {
            Some(Tag::String(id)) => Some(id.to_string_lossy()),
            _ => None,
        };
        draw::block(host, draw, kind, pos, speed, float(&entity.nbt, ponder::ANGLE), material.as_deref());
    }
}

impl Hooks for Core {
    fn standalone_models(&self, event: &mut StandaloneModelsEvent<'_>) {
        event.models.extend(draw::MODELS.map(str::to_owned));
        event.models.extend(create_kinetics::rules::wheel_material::models(draw::WHEEL));
        event.models.extend(press::MODELS.map(str::to_owned));
        event.models.extend(belt::models());
    }

    fn block_entity(
        &self,
        _: &mut dyn Host,
        event: &mut BlockEntityEvent<'_>,
    ) -> Option<(String, Compound)> {
        if event.block == depot::ID {
            return Some((depot::ID.to_owned(), Compound::new()));
        }
        if event.block == belt::ID {
            return Some(belt::new_entity());
        }
        let block = Block::of(event.block)?;
        let mut nbt = Compound::new();
        set_float(&mut nbt, SPEED, 0.0);
        match block {
            Block::Motor => {
                nbt.insert(SCROLL_VALUE.into(), Tag::Int(MOTOR_DEFAULT as i32));
            }
            Block::HandCrank => {
                nbt.insert(IN_USE.into(), Tag::Int(0));
                nbt.insert(BACKWARDS.into(), Tag::Byte(0));
            }
            Block::Press => press::new_entity(&mut nbt),
            _ => {}
        }
        Some((event.block.to_owned(), nbt))
    }

    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if Block::of(event.block).is_some() || event.block == depot::ID || event.block == belt::ID {
            event.ticks = true;
        }
    }

    fn block_entity_render_bounding_box(
        &self,
        host: &dyn Host,
        event: &mut BlockEntityRenderBoundingBoxEvent<'_>,
    ) {
        if event.block == belt::ID
            && let Some(facing) = host
                .block_state_property(event.state, "facing")
                .and_then(Dir::from_name)
            && let Some(slope) = host
                .block_state_property(event.state, "slope")
                .and_then(create_kinetics::belt::Slope::from_name)
        {
            belt::bounds(facing, slope, event.entity, event.bounds);
        }
    }

    /// A player breaking a belt block: its items drop first (`BeltBlock.spawnAfterBreak`).
    fn destroy_block(&self, host: &mut dyn Host, event: &mut DestroyBlockEvent) -> Flow {
        belt::destroyed(host, event.pos);
        Flow::Continue
    }

    fn block_entity_container(
        &self,
        _: &dyn Host,
        event: &mut BlockEntityContainerEvent<'_>,
    ) -> Option<ModContainer> {
        depot::container(event.block)
    }

    /// `DepotItemHandler.insertItem`: only into the empty depot's first slot.
    fn container_accepts(&self, _: &dyn Host, event: &mut ContainerAcceptsEvent<'_>) -> Flow {
        depot::container_accepts(event)
    }

    fn server_tick(&self, _: &mut dyn Host, event: &mut ServerTickEvent<'_>) {
        if let ServerTickPhase::ServerTickStart {
            world_running: true,
        } = event.phase
        {
            self.networks().advance();
        }
    }

    fn block_entity_tick(&self, host: &mut dyn Host, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.id == depot::ID {
            depot::tick(host, event.pos, event.entity);
            return;
        }
        if event.entity.id == belt::ID {
            belt::tick(host, event.pos, event.entity, &NETWORKS);
            return;
        }
        let Some(block) = Block::of(&event.entity.id) else {
            return;
        };
        let pos = event.pos;
        let (axis, facing) = (
            host.block_property(pos, "axis"),
            host.block_property(pos, "facing"),
        );
        let property = |key: &str| match key {
            "axis" => axis.as_deref(),
            "facing" => facing.as_deref(),
            _ => None,
        };
        let Some(kind) = block.kind(property) else {
            return;
        };
        let mut node = match (block, facing.as_deref().and_then(Dir::from_name)) {
            (Block::Press, Some(facing)) => press::node(facing),
            _ => Node::passive(kind),
        };
        match kind {
            Kind::Motor(_) => {
                node.generated = if util::has(&event.entity.nbt, SCROLL_VALUE) {
                    int(&event.entity.nbt, SCROLL_VALUE) as f32
                } else {
                    float(&event.entity.nbt, GENERATED).unwrap_or(MOTOR_DEFAULT)
                };
                node.capacity = MOTOR_CAPACITY;
            }
            Kind::Crank(facing) => {
                let left = int(&event.entity.nbt, IN_USE);
                let backwards = int(&event.entity.nbt, BACKWARDS) != 0;
                node.generated = crank_speed(left, backwards, facing);
                node.capacity = CRANK_CAPACITY;
                // `HandCrankBlockEntity.tickAudio`.
                if let Some((volume, pitch)) =
                    create_kinetics::rules::sound_entries::crank_sound(left, util::game_time(host))
                {
                    util::create_sound_at(host, "cranking", pos, volume, pitch);
                }
                // Only written while it counts down: any write marks the entity changed.
                if left > 0 {
                    event.entity.nbt.insert(IN_USE.into(), Tag::Int(left - 1));
                }
            }
            Kind::WaterWheel(axis) => {
                let dimension = host.dimension();
                let score = wheel_score(axis, |offset| {
                    let at = add(pos, offset);
                    // A bubble column pushes straight up, or down over magma
                    // (`WaterWheelBlockEntity.getFlowVectorAtPosition`).
                    if host.block(at) == "minecraft:bubble_column" {
                        let down = host.block_property(at, "drag").as_deref() == Some("true");
                        return [0.0, if down { -1.0 } else { 1.0 }, 0.0];
                    }
                    host.fluid_flow(dimension, at).unwrap_or([0.0; 3])
                });
                node.generated = wheel_speed(score);
                node.capacity = WHEEL_CAPACITY;
            }
            _ => {}
        }
        let (speed, breaks) = self.networks().report(host.dimension(), pos, node);
        if breaks {
            // As Create's blocks do when their network asks them for two speeds at once.
            host.destroy_block(pos, None, false);
            return;
        }
        // Compared first: writing to a block entity, even the same value, counts as a change.
        let speed_changed = float(&event.entity.nbt, SPEED) != Some(speed);
        if speed_changed {
            set_float(&mut event.entity.nbt, SPEED, speed);
        }
        let (over, theory) = kinetic::stress_at(host, pos);
        let mut sync = speed_changed | kinetic::note_stress(&mut event.entity.nbt, over, theory);
        if block == Block::Press {
            sync |= press::tick(host, pos, event.entity, speed, speed_changed);
        }
        if sync {
            host.block_entity_sync(pos);
        }
    }

    fn block_entity_update_tag(
        &self,
        event: &mut BlockEntityUpdateTagEvent<'_>,
    ) -> Option<Compound> {
        if event.entity.id == depot::ID {
            return Some(depot::update_tag(event.entity));
        }
        if event.entity.id == belt::ID {
            return Some(belt::update_tag(event.entity));
        }
        let block = Block::of(&event.entity.id)?;
        let mut tag = Compound::new();
        set_float(
            &mut tag,
            SPEED,
            float(&event.entity.nbt, SPEED).unwrap_or(0.0),
        );
        kinetic::copy_stress(&event.entity.nbt, &mut tag);
        if block == Block::Press {
            press::update_tag(&event.entity.nbt, &mut tag);
        }
        // A bracket on a shaft or a cogwheel (`BracketedBlockEntityBehaviour`).
        if matches!(block, Block::Shaft | Block::Cogwheel | Block::LargeCogwheel) {
            util::copy_bracket(&mut tag, &event.entity.nbt);
        }
        Some(tag)
    }

    fn block_entity_submit(&self, host: &dyn Host, event: &mut BlockEntitySubmitEvent<'_>) {
        Self::draw_entity(host, event.draw, event.block, event.pos, event.state, event.entity);
    }

    fn state_for_placement(
        &self,
        level: &dyn LevelHost,
        event: &mut StateForPlacementEvent<'_>,
    ) -> Option<Option<BlockStateId>> {
        let context = event.context;
        let (key, value) = match Block::of(&context.item)? {
            // The shaft points out of the face clicked, as a log does.
            Block::Shaft | Block::Cogwheel | Block::LargeCogwheel | Block::Gearbox => {
                ("axis", dir(context.face).axis().name())
            }
            // The handle points out of the face clicked; its shaft goes into that block.
            Block::HandCrank => ("facing", dir(context.face).name()),
            // Facing the player (`HorizontalKineticBlock.getStateForPlacement`). Create first
            // lines it up with a shaft beside it, which a placement hook can't read here.
            Block::Press => ("facing", looking(context.yaw, 0.0).opposite().name()),
            // WaterWheelBlock uses DirectionalKineticBlock's look direction as the fallback.
            Block::WaterWheel => ("axis", looking(context.yaw, context.pitch).axis().name()),
            // The shaft points at the player; away from them when sneaking.
            Block::Motor => {
                let look = looking(context.yaw, context.pitch);
                let facing = if context.sneaking {
                    look
                } else {
                    look.opposite()
                };
                ("facing", facing.name())
            }
        };
        level.state_with_property(event.state, key, value).map(Some)
    }

    fn place_block(&self, host: &mut dyn Host, event: &mut PlaceBlockEvent<'_>) {
        let (key, crank) = match Block::of(&event.stack.item) {
            Some(Block::HandCrank) => ("facing", true),
            Some(Block::WaterWheel) => ("axis", false),
            _ => return,
        };
        if host.acting_player().is_none_or(|player| player.sneaking)
            || matches!(event.stack.data().and_then(|data| data.other("minecraft:block_state")),
                Some(Tag::Compound(properties)) if matches!(properties.get(&key.into()), Some(Tag::String(_))))
        {
            return;
        }

        // The placement context's LevelHost can't read block names. Align once
        // after player placement, where Host can inspect each neighbor.
        let preferred = preferred_shaft(|side| {
            let pos = add(event.pos, side.normal());
            let block = Block::of(&host.block(pos))?;
            let axis = host.block_property(pos, "axis");
            let facing = host.block_property(pos, "facing");
            block.kind(|key| match key {
                "axis" => axis.as_deref(),
                "facing" => facing.as_deref(),
                _ => None,
            })
        });
        if let Some(side) = preferred {
            let value = if crank {
                side.opposite().name()
            } else {
                side.axis().name()
            };
            host.set_block_property(event.pos, key, value);
        }
    }

    /// Turning a Hand Crank, with anything in hand or nothing, as Create's `HandCrankBlock.use`.
    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        // A value box takes the click before the block does (`ValueSettingsInputHandler`).
        if let Flow::Cancel = machines::value_box::right_click(host, event) {
            return Flow::Cancel;
        }
        if let Flow::Cancel = depot::right_click(host, event.pos, event.face) {
            return Flow::Cancel;
        }
        if let Flow::Cancel = belt::right_click(host, event.pos) {
            return Flow::Cancel;
        }
        let pos = event.pos;
        if Block::of(&host.block(pos)) != Some(Block::HandCrank) {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else {
            return Flow::Continue;
        };
        if player.game_mode == SPECTATOR {
            return Flow::Continue;
        }
        // Let the held wrench handle sneak-use before the crank can reverse.
        if player.sneaking
            && [EquipmentSlot::MainHand, EquipmentSlot::OffHand]
                .into_iter()
                .any(|slot| {
                    host.player_equipment(player.uuid, slot)
                        .is_some_and(|stack| &*stack.item == WRENCH)
                })
        {
            return Flow::Continue;
        }
        // Once a click: the off hand's turn would charge the exhaustion again.
        if !util::first_click(host, player.uuid, pos) {
            return Flow::Cancel;
        }
        let backwards = i8::from(player.sneaking);
        host.change_mod_block_entity(pos, &mut |entity| {
            entity.nbt.insert(IN_USE.into(), Tag::Int(CRANK_TICKS));
            if int(&entity.nbt, BACKWARDS) != i32::from(backwards) {
                entity.nbt.insert(BACKWARDS.into(), Tag::Byte(backwards));
            }
        });
        // Turning it is work: Player.causeFoodExhaustion, which creative players skip.
        if player.game_mode != CREATIVE
            && let Some((level, saturation, exhaustion)) = host.player_food(player.uuid)
        {
            let exhaustion = (exhaustion + CRANK_EXHAUSTION).min(40.0);
            host.set_player_status(
                player.uuid,
                None,
                Some((level, saturation, exhaustion)),
                None,
            );
        }
        Flow::Cancel
    }

    /// The wrench picks blocks up while sneaking and adjusts them otherwise.
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        if &*event.stack.item == belt::CONNECTOR {
            return belt::use_connector(host, event.pos);
        }
        if &*event.stack.item != WRENCH {
            return Flow::Continue;
        }
        let pos = event.pos;
        let id = host.block(pos);
        let block = Block::of(&id);
        // The Depot can be wrenched too (`DepotBlock implements IWrenchable`), with nothing to turn.
        if block.is_none() && id != depot::ID {
            return Flow::Continue;
        }
        if let Some(player) = host.acting_player()
            && player.sneaking
        {
            // Create's `IWrenchable.onSneakWrenched`: return the drops in survival.
            if matches!(player.game_mode, SURVIVAL | CREATIVE) {
                host.player_break_block(player.uuid, pos, true);
                util::wrench_remove_sound(host, pos);
            }
            return Flow::Cancel;
        }
        let Some(block) = block else {
            return Flow::Continue;
        };
        if block == Block::Motor {
            // The speed is the value box (`machines/value_box.rs`); Create's Wrench only turns a motor.
        } else if block == Block::Press {
            // A quarter turn clockwise seen from above, as Create's wrench turns a horizontal
            // block clicked on its top (`IWrenchable.getRotatedBlockState`); here on any face.
            if let Some(facing) = host
                .block_property(pos, "facing")
                .as_deref()
                .and_then(Dir::from_name)
            {
                let next = match facing {
                    Dir::North => Dir::East,
                    Dir::East => Dir::South,
                    Dir::South => Dir::West,
                    _ => Dir::North,
                };
                host.set_block_property(pos, "facing", next.name());
                util::wrench_rotate_sound(host, pos);
            }
        } else if let Some(axis) = host
            .block_property(pos, "axis")
            .as_deref()
            .and_then(Axis::from_name)
        {
            let next = Axis::ALL[(axis.index() + 1) % 3];
            host.set_block_property(pos, "axis", next.name());
            util::wrench_rotate_sound(host, pos);
        }
        Flow::Cancel
    }
}

/// The old dispatcher: `Core`, the machine modules and Ponder, behind the old `Hooks`.
static CREATE: LazyLock<Box<dyn Hooks>> = LazyLock::new(create_hooks);

pub(crate) fn create() -> &'static dyn Hooks {
    &**CREATE
}

/// The new API's one `impl Hooks`, which has to be at the crate root. It attaches a Part to every Create block and
/// forwards the global hooks through `compat::events` to the old dispatcher (MIGRATION.md has the table).
#[derive(Default)]
struct Mod;

/// Every `create:` recipe type in `data/create/recipe` (`tools/check_content.py` lists what the data uses).
const CREATE_RECIPE_TYPES: &[&str] = &[
    "create:compacting",
    "create:crushing",
    "create:cutting",
    "create:deploying",
    "create:emptying",
    "create:filling",
    "create:haunting",
    "create:item_application",
    "create:mechanical_crafting",
    "create:milling",
    "create:mixing",
    "create:pressing",
    "create:sandpaper_polishing",
    "create:sequenced_assembly",
    "create:splashing",
];

/// The mod's id up to 0.1.5 (beta1, beta2). It became `create_rs`: the registry keeps `create` for an archived port.
const OLD_ID: &str = "create";

/// Whether a world names the old id as a mod that is no longer loaded.
fn renamed_from_old_id(mismatches: &[mod_api::ModMismatch]) -> bool {
    mismatches.iter().any(|m| m.mod_id == OLD_ID && m.current_version.is_none())
}

#[mod_api::horizon_mod]
impl mod_api::Hooks for Mod {
    fn register(&self, r: &mut dyn mod_api::Registrar, _: &mod_api::RegistrationContext) {
        // The recipe types the data files name: the loader refuses a recipe whose serializer no mod registered.
        for id in CREATE_RECIPE_TYPES {
            r.register_recipe_type(id);
            r.register_raw_recipe_serializer(id, id);
        }
        compat::world::register_net(r);
        // Particle keys are issued at registration only; the glue's `send_particles` needs them later.
        compat::register_particles(r);
        // Item slots and fluid tanks are declared per block entity below (`compat::containers::register_entity`),
        // with the handler that asks `container_accepts`.
        for &id in parts_gen::BLOCKS {
            let full: &'static str = Box::leak(format!("create:{id}").into_boxed_str());
            let key = r.block_key(full);
            r.block_part(key, parts::CreateBlock { id: full });
            compat::containers::register_block(r, full);
        }
        for &id in parts_gen::ITEMS {
            let full: &'static str = Box::leak(format!("create:{id}").into_boxed_str());
            let key = r.item_key(full);
            compat::events::note_item(key, full);
            r.item_part(key, parts::CreateItem { id: full });
        }
        for &id in parts_gen::BLOCK_ENTITIES {
            let full: &'static str = Box::leak(format!("create:{id}").into_boxed_str());
            // Qualified: a bare name would get the mod's id (`create_rs:`), not Create's namespace.
            let kind = r.block_entity_type(full).blocks(&[full]).build();
            r.block_entity_part(&kind, parts::CreateEntity { id: full })
                .expect("a native block entity type");
            compat::containers::register_entity(r, full, &kind);
        }
    }

    /// Worlds saved with beta1 or beta2 list this mod under its old id, `create`: they are this mod's, and their
    /// `create:` blocks are still registered, so the world opens without asking about a missing mod.
    fn mod_mismatch(&self, _: mod_api::HostSide, event: &mut mod_api::ModMismatchEvent<'_>) {
        if renamed_from_old_id(event.mismatches) {
            event.resolved.push(OLD_ID.to_owned().into());
        }
    }

    fn standalone_models(&self, _: &mod_api::RegistrationContext, event: &mut mod_api::StandaloneModelsEvent<'_>) {
        compat::events::standalone_models(event)
    }

    fn component_types(&self, _: &mod_api::RegistrationContext, event: &mut mod_api::ComponentTypesEvent<'_>) {
        compat::events::component_types(event)
    }

    fn server_tick(&self, host: &mut dyn mod_api::ServerHost, event: &mut mod_api::ServerTickEvent<'_>) {
        compat::events::server_tick(host, event)
    }

    fn level_tick_post(&self, mut host: mod_api::HostSide<'_>, event: &mut mod_api::LevelTickPostEvent) {
        // Create's `ContraptionHandler.tick`: the entities near each moving structure, at the end of the level tick.
        if let mod_api::HostSide::Server(server) = &mut host {
            solid::server::level_tick(&mut **server, event.level);
            machines::structure_click::level_tick(&mut **server);
        }
        compat::events::level_tick_post(host)
    }

    fn client_tick_post(&self, host: &mut dyn mod_api::ClientHost, _: &mut mod_api::ClientTickPostEvent) {
        machines::cog_placement::client_tick(&*host);
        machines::train_hat::client_tick(&*host);
        machines::train_overlay::client_tick(&mut *host);
        machines::soundscape::client_tick(&*host);
        machines::train_sounds::client_tick(&*host);
        machines::minecart_view::client_tick(&*host);
        compat::events::client_tick_post(host)
    }

    fn right_click_block(&self, mut host: mod_api::HostSide<'_>, event: &mut mod_api::RightClickBlockEvent<'_>) -> mod_api::Flow {
        if let mod_api::Flow::Cancel = machines::train_overlay::right_click_block(&mut host, event) {
            return mod_api::Flow::Cancel;
        }
        if let mod_api::Flow::Cancel = machines::cog_placement::right_click_block(&mut host, event) {
            return mod_api::Flow::Cancel;
        }
        if let mod_api::Flow::Cancel = machines::structure_click::right_click_block(&mut host, event) {
            return mod_api::Flow::Cancel;
        }
        let flow = compat::events::right_click_block(host, event);
        if let mod_api::Flow::Cancel = flow
            && matches!(*event.cancellation_result, mod_api::InteractionResult::Pass)
        {
            // A cancel that answers PASS goes on to the held item's own use (Horizon: "its PASS goes on to Item.use"):
            // a lava bucket clicked on a value box's filter slot placed its lava. Create's modules took the click, so
            // it is consumed.
            *event.cancellation_result = mod_api::InteractionResult::Consume;
        }
        flow
    }

    fn right_click_item(&self, mut host: mod_api::HostSide<'_>, event: &mut mod_api::RightClickItemEvent<'_>) -> mod_api::Flow {
        if let mod_api::Flow::Cancel = machines::train_overlay::right_click_item(&mut host, event) {
            return mod_api::Flow::Cancel;
        }
        machines::structure_click::right_click_item(&mut host, event)
    }

    fn right_click_empty(&self, host: &mut dyn mod_api::ClientHost, event: &mut mod_api::RightClickEmptyEvent) {
        machines::structure_click::right_click_empty(host, event)
    }

    fn mouse_scrolling(&self, host: &mut dyn mod_api::ClientHost, event: &mut mod_api::MouseScrollingEvent) -> mod_api::Flow {
        machines::structure_click::mouse_scrolling(host, event)
    }

    fn left_click_block(&self, host: &mut dyn mod_api::ServerHost, event: &mut mod_api::LeftClickBlockEvent) -> mod_api::Flow {
        compat::events::left_click_block(host, event)
    }

    fn model_baking_completed(&self, host: &mut dyn mod_api::ClientHost, _: &mut mod_api::ModelBakingCompletedEvent) {
        compat::events::model_baking_completed(host)
    }

    fn block_step_on(&self, event: &mut mod_api::BlockStepOnEvent<'_>) {
        compat::events::block_step_on(event)
    }

    fn render_gui_post(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::RenderGuiPostEvent<'_>) {
        machines::cog_placement::render_gui_post(host, event);
        compat::client::render_gui_post(host, event)
    }

    fn submit_custom_geometry(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::SubmitCustomGeometryEvent<'_>) {
        machines::cog_placement::submit_custom_geometry(host, event);
        machines::train_overlay::submit_custom_geometry(host, event)
    }

    fn render_living_pre(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::RenderLivingPreEvent<'_>) -> mod_api::Flow {
        machines::minecart_view::render_living_pre(host, event)
    }

    fn render_tooltip_pre(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::RenderTooltipPreEvent<'_>,
    ) -> mod_api::Flow {
        compat::client::render_tooltip_pre(host, event)
    }

    fn input_key(&self, host: &mut dyn mod_api::ClientHost, event: &mut mod_api::InputKeyEvent<'_>) {
        compat::client::input_key(host, event)
    }

    fn mouse_button_post(&self, host: &mut dyn mod_api::ClientHost, event: &mut mod_api::MouseButtonPostEvent) {
        compat::client::mouse_button_post(host, event)
    }

    fn movement_input(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::MovementInputEvent) {
        compat::client::movement_input(host, event)
    }

    fn screen_render_post(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::ScreenRenderPostEvent<'_>) {
        compat::client::screen_render_post(host, event)
    }

    fn screen_closing(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::ScreenClosingEvent<'_>) {
        compat::client::screen_closing(host, event)
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenKeyPressedPreEvent<'_>,
    ) -> mod_api::Flow {
        compat::client::screen_key_pressed_pre(host, event)
    }

    fn screen_char_typed_pre(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenCharTypedPreEvent<'_>,
    ) -> mod_api::Flow {
        compat::client::screen_char_typed_pre(host, event)
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenMouseButtonPressedPreEvent<'_>,
    ) -> mod_api::Flow {
        compat::client::screen_mouse_button_pressed_pre(host, event)
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> mod_api::Flow {
        compat::client::screen_mouse_button_released_pre(host, event)
    }

    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenMouseScrolledPreEvent<'_>,
    ) -> mod_api::Flow {
        compat::client::screen_mouse_scrolled_pre(host, event)
    }

    fn break_block(&self, host: &mut dyn mod_api::ServerHost, event: &mut mod_api::BreakBlockEvent<'_>) -> mod_api::Flow {
        compat::world::break_block(host, event)
    }

    fn entity_place(&self, host: &mut dyn mod_api::ServerHost, event: &mut mod_api::EntityPlaceEvent) -> mod_api::Flow {
        compat::world::entity_place(host, event)
    }

    fn entity_interact(
        &self,
        host: mod_api::HostSide<'_>,
        event: &mut mod_api::EntityInteractEvent<'_>,
    ) -> Option<mod_api::InteractionResult> {
        compat::world::entity_interact(host, event)
    }

    fn player_tick_pre(&self, host: mod_api::HostSide<'_>, event: &mut mod_api::PlayerTickPreEvent) {
        compat::world::player_tick_pre(host, event)
    }

    fn entity_tick_listened(&self, host: &mut dyn mod_api::ServerHost, event: &mut mod_api::EntityTickListenedEvent) {
        compat::world::entity_tick_listened(host, event)
    }

    fn entity_tick_post(&self, host: &mut dyn mod_api::ServerHost, event: &mut mod_api::EntityTickPostEvent<'_>) {
        compat::world::entity_tick_post(host, event)
    }

    fn living_breathe(&self, host: &mut dyn mod_api::ServerHost, event: &mut mod_api::LivingBreatheEvent) {
        compat::world::living_breathe(host, event)
    }

    fn living_incoming_damage(
        &self,
        _: &mut dyn mod_api::LevelRandomHost,
        event: &mut mod_api::LivingIncomingDamageEvent<'_>,
    ) -> mod_api::Flow {
        compat::world::living_incoming_damage(event)
    }

    fn living_knockback(
        &self,
        _: &mut dyn mod_api::LevelRandomHost,
        event: &mut mod_api::LivingKnockbackEvent<'_>,
    ) -> mod_api::Flow {
        compat::world::living_knockback(event)
    }

    /// A bell at `pos` is about to ring: a Create bell's ring is taken over (`machines/bell.rs`).
    fn bell_ring(&self, level: &dyn mod_api::LevelHost, event: &mut mod_api::BellRingEvent) -> mod_api::Flow {
        machines::bell::bell_ring(level, event)
    }

    fn hears_projectile_impacts(&self, host: &dyn mod_api::Host, event: &mut mod_api::HearsProjectileImpactsEvent) {
        compat::world::hears_projectile_impacts(host, event)
    }

    fn projectile_impact(
        &self,
        host: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::ProjectileImpactEvent<'_>,
    ) -> mod_api::Flow {
        compat::world::projectile_impact(host, event)
    }

    fn loot_drops(&self, host: &mut dyn mod_api::ServerHost, event: &mut mod_api::LootDropsEvent<'_>) {
        compat::world::loot_drops(host, event)
    }

    fn menu_clicked(&self, host: &mut dyn mod_api::ServerHost, event: &mut mod_api::MenuClickedEvent) {
        compat::world::menu_clicked(host, event)
    }

    fn menu_closed(&self, host: &mut dyn mod_api::ServerHost, event: &mut mod_api::MenuClosedEvent) {
        compat::world::menu_closed(host, event)
    }

    fn register_commands(&self, host: &mut dyn mod_api::ServerHost, event: &mut mod_api::RegisterCommandsEvent<'_>) {
        compat::world::register_commands(host, event)
    }

    fn run_mod_command(
        &self,
        host: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::RunModCommandEvent<'_>,
    ) -> mod_api::Flow {
        compat::world::run_mod_command(host, event)
    }

    fn register_entity_layers(&self, _: &mod_api::RegistrationContext, event: &mut mod_api::RegisterEntityLayersEvent<'_>) {
        machines::train_hat::register_entity_layers(event)
    }

    fn render_level_stage(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::RenderLevelStageEvent<'_>) {

        compat::client::render_level_stage(host, event)
    }

    fn living_entity_use_item_tick(
        &self,
        host: mod_api::HostSide<'_>,
        event: &mut mod_api::LivingEntityUseItemTickEvent<'_>,
    ) -> mod_api::Flow {
        compat::items::living_entity_use_item_tick(host, event)
    }

    fn living_entity_use_item_finish(
        &self,
        host: mod_api::HostSide<'_>,
        event: &mut mod_api::LivingEntityUseItemFinishEvent<'_>,
    ) {
        compat::items::living_entity_use_item_finish(host, event)
    }
}

#[cfg(test)]
mod old_id {
    use super::*;

    fn mismatch(id: &str, current: Option<&str>) -> mod_api::ModMismatch {
        mod_api::ModMismatch {
            mod_id: id.into(),
            saved_version: "0.1.5".into(),
            current_version: current.map(Into::into),
        }
    }

    #[test]
    fn a_world_saved_with_the_old_id_is_this_mods() {
        assert!(renamed_from_old_id(&[mismatch("other", None), mismatch("create", None)]));
    }

    #[test]
    fn other_mods_and_a_loaded_create_are_left_alone() {
        assert!(!renamed_from_old_id(&[mismatch("other", None)]));
        assert!(!renamed_from_old_id(&[mismatch("create", Some("1.0.0"))]));
        assert!(!renamed_from_old_id(&[]));
    }
}

#[cfg(test)]
mod dump_block_entities {
    use super::*;

    struct NoHost;
    impl compat::Host for NoHost {}

    /// Asks every module, for every block the content declares, whether it has a block entity, and writes the
    /// names to `$CREATE_BLOCK_ENTITIES_OUT` (tools/block_entities.txt, via tools/dump_block_entities.sh).
    #[test]
    #[ignore = "writes tools/block_entities.txt; run by tools/dump_block_entities.sh"]
    fn dump_block_entities() {
        let mut names = Vec::new();
        for &id in parts_gen::BLOCKS {
            let full = format!("create:{id}");
            let mut event = compat::BlockEntityEvent { block: &full };
            if create().block_entity(&mut NoHost, &mut event).is_some() {
                names.push(id);
            }
        }
        let text = names.join("
") + "
";
        match std::env::var("CREATE_BLOCK_ENTITIES_OUT") {
            Ok(path) => std::fs::write(path, text).expect("writing the list"),
            Err(_) => print!("{text}"),
        }
    }
}

