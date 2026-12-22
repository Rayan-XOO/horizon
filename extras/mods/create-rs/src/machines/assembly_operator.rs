//! `AssemblyOperatorBlockItem` in the game: the Mechanical Press, Mechanical Mixer, Spout and Deployer placed on top of
//! a flat belt, a depot, a basin or a weighted ejector go two blocks up, over the gap they work across. The rule is
//! `create_kinetics::rules::assembly_operator`; this is the held item's `use_on` (`ItemPart::use_on`, where
//! `BlockItem.place` starts), called from `parts.rs` before the old modules hear the click.
//!
//! - **Server**: the block is placed two up with the state its own placement gives it, its place sound plays and one
//!   item is taken outside creative (`BlockItem.place`).
//! - **Client**: the same decision from the client's reads, answered without writing, so the game does not predict
//!   the block on the depot itself.
//!
//! Known differences from Create:
//! - The state is worked out here, not by the block's `getStateForPlacement` with Create's adjusted context: the
//!   press faces the player (it doesn't line up with a shaft beside it, as at its ordinary placement here), the
//!   Deployer follows its own look rule, the Mixer and Spout take their default state.
//! - `BlockItem.canPlace` (entities in the way) is left to `place_block`; the placed-block trigger and statistic and
//!   waterlogging are left out.

use create_kinetics::rules::assembly_operator::{self as rules, Outcome};
use create_kinetics::rules::deployer as deployer_rules;
use create_kinetics::{Dir, Pos, looking};

use mod_api::{BlockMetadata, HostBlockStates};

use crate::compat::Hooks;

/// The module list wants a `Hooks` of every file; this one is called from `parts.rs`.
struct Shared;
impl Hooks for Shared {}

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Shared)
}

/// The decision for this click, read from either side's own level.
fn decide(host: &dyn mod_api::Host, stack: &mod_api::ItemStack, pos: Pos, face: [i32; 3]) -> Option<(String, Outcome)> {
    let item = stack.item().id(host);
    if !rules::is_operator(&item) {
        return None;
    }
    let level = host.level(host.dimension())?;
    let clicked = level.block_state(host, pos)?;
    let facts = host.block_states();
    let block = clicked.block().id(host);
    let slope = facts.property(mod_api::BlockStateRecord::from(&clicked), "slope").ok().flatten();
    let operates = rules::operates_on(&block, slope.as_deref());
    let lifted = [pos[0], pos[1] + 2, pos[2]];
    // A position the side doesn't hold counts as taken.
    let free = level.block_state(host, lifted).is_some_and(|state| facts.replaceable(state).unwrap_or(false));
    let outcome = rules::decide(pos, Dir::from_normal(face) == Some(Dir::Up), operates, free)?;
    Some((item, outcome))
}

/// The placed block's state: its default, with the press facing the player and the Deployer as its own placement
/// sets it (`DirectionalAxisKineticBlock`).
fn state_of(host: &dyn mod_api::Host, item: &str, rotation: [f32; 2], sneaking: bool) -> Option<mod_api::BlockState> {
    let default = host.block_state_id(item)?;
    let facts = host.block_states();
    let set = |state: mod_api::BlockState, key: &str, value: &str| -> Option<mod_api::BlockState> {
        facts.with(mod_api::BlockStateRecord::from(&state), key, value).ok().map(Into::into)
    };
    let [yaw, pitch] = rotation;
    match item {
        "create:mechanical_press" => set(default, "facing", looking(yaw, 0.0).opposite().name()),
        "create:deployer" => {
            let look = looking(yaw, pitch);
            let horizontal = deployer_rules::horizontal_direction(yaw);
            let (facing, along_first) = deployer_rules::placement(look, horizontal, sneaking);
            let state = set(default, "facing", facing.name())?;
            set(state, "axis_along_first", if along_first { "true" } else { "false" })
        }
        _ => Some(default),
    }
}

/// `ItemPart::use_on` for a Create item, on either side. `None`: not an assembly operator's lifted placement.
pub(crate) fn use_on(
    host: &mut mod_api::HostSide<'_>,
    event: &mut mod_api::UseOnEvent<'_>,
) -> Option<mod_api::InteractionResult> {
    match host {
        mod_api::HostSide::Client(host) => {
            let host: &dyn mod_api::ClientHost = &**host;
            let (_, outcome) = decide(host, event.stack, event.pos, event.face)?;
            Some(match outcome {
                Outcome::Lifted(_) => mod_api::InteractionResult::Success,
                Outcome::Refused => mod_api::InteractionResult::Fail,
            })
        }
        mod_api::HostSide::Server(host) => place_on_server(&mut **host, event),
    }
}

fn place_on_server(
    host: &mut dyn mod_api::ServerHost,
    event: &mut mod_api::UseOnEvent<'_>,
) -> Option<mod_api::InteractionResult> {
    let (item, outcome) = decide(&*host, event.stack, event.pos, event.face)?;
    let Outcome::Lifted(at) = outcome else { return Some(mod_api::InteractionResult::Fail) };
    let player = host.player(event.player)?;
    // `Player.mayBuild`: an adventure or spectator player builds nothing.
    if matches!(player.game_mode(&*host), Some(mod_api::GameMode::Adventure | mod_api::GameMode::Spectator)) {
        return Some(mod_api::InteractionResult::Fail);
    }
    let sneaking = player.is_secondary_use_active(&*host).unwrap_or(false);
    let rotation = player.entity().rotation(&*host).unwrap_or([0.0; 2]);
    let state = state_of(&*host, &item, rotation, sneaking)?;
    let level = host.level(host.dimension())?;
    if player.place_block(host, level, at, state, true).is_err() {
        return Some(mod_api::InteractionResult::Fail);
    }
    // `BlockItem.place`: the place sound at `(volume + 1) / 2` and `pitch * 0.8`, `SoundSource.BLOCKS`.
    if let Some(sound) = host.block_states().sound(state) {
        let centre = [f64::from(at[0]) + 0.5, f64::from(at[1]) + 0.5, f64::from(at[2]) + 0.5];
        level.play_sound(host, &sound.place, centre, mod_api::SoundSource::Blocks, (sound.volume + 1.0) / 2.0, sound.pitch * 0.8);
    }
    // `itemstack.consume(1, player)`: nothing taken in creative.
    if player.game_mode(&*host) != Some(mod_api::GameMode::Creative) {
        let slot = match event.hand {
            mod_api::Hand::Main => mod_api::EquipmentSlot::MainHand,
            mod_api::Hand::Off => mod_api::EquipmentSlot::OffHand,
        };
        if let Some(living) = host.living(player.entity()) {
            let rest = living.equipment(&*host, slot).and_then(|held| held.shrink(1));
            let _ = living.set_equipment(host, slot, rest);
        }
    }
    Some(mod_api::InteractionResult::Success)
}
