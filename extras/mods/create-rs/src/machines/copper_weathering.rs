//! Create's copper shingles and tiles weather, wax and scrape like vanilla's copper (`WeatheringCopper`). The rules are
//! `create_kinetics::rules::copper_weathering` (its header lists the differences from Create); this is the glue:
//!
//! - `random_tick` (a `BlockPart` hook, called from `parts.rs`): an unwaxed block that isn't oxidised takes its
//!   next stage by `ChangeOverTimeBlock.changeOverTime`'s chances, which count the weathering blocks within a
//!   Manhattan distance of 4, vanilla's included.
//! - A Honeycomb on a block waxes it, an axe scrapes a weathered one back a stage or takes the wax off
//!   (`HoneycombItem.useOn`, `AxeItem.useOn`), through the old `use_item_on` hook.
//!
//! Vanilla weathers by block name, which a mod's block never joins (`recipes_of_type` and friends have the same gap), so
//! none of this happens by itself on a template of `minecraft:copper_block`.

use create_kinetics::rules::copper_weathering::{self as rules, Piece};
use crate::compat::{Flow, Hooks, Host, RandomSource, UseItemOnEvent};
use mod_api::{BlockUpdateFlags, LevelWriteHost, RandomTickEvent};

use crate::util;

struct CopperWeathering;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(CopperWeathering)
}

/// `SoundSource.BLOCKS`.
const BLOCKS: usize = 4;

/// `BlockState.randomTick` of a palette block: weathers it. `Cancel` says the tick was handled (the template's own
/// weathering, by vanilla names, would find nothing to do anyway).
pub fn random_tick(level: &mut dyn LevelWriteHost, event: &mut RandomTickEvent) -> mod_api::Flow {
    let Some(piece) = level.state_block(event.state).and_then(rules::parse) else {
        return mod_api::Flow::Continue;
    };
    if !piece.weathers() {
        return mod_api::Flow::Cancel;
    }
    let Some(mut random) = level.random() else {
        return mod_api::Flow::Cancel;
    };
    let start = random.next_float();
    let chance = random.next_float();
    level.set_random(random);
    if start >= rules::CHANCE {
        return mod_api::Flow::Cancel;
    }
    let pos = [event.pos.x, event.pos.y, event.pos.z];
    let mut near = Vec::new();
    for [dx, dy, dz] in rules::offsets() {
        let at = [pos[0] + dx, pos[1] + dy, pos[2] + dz];
        if let Some(age) = level.block_state(at).and_then(|state| level.state_block(state)).and_then(rules::neighbour_age) {
            near.push(age);
        }
    }
    if !rules::steps(piece.age, near, start, chance) {
        return mod_api::Flow::Cancel;
    }
    let Some(next) = piece.next() else {
        return mod_api::Flow::Cancel;
    };
    // The same state of the next block: its text is the old one with the name swapped.
    let Some(text) = level.state_string(event.state) else {
        return mod_api::Flow::Cancel;
    };
    let properties = text.find('[').map_or("", |at| &text[at..]);
    if let Some(state) = level.block_state_id(&format!("{}{properties}", next.name())) {
        level.set_block(pos, state, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
    }
    mod_api::Flow::Cancel
}

/// Turns the block at `pos` into `to`, keeping the properties a slab or a stairs has.
fn change(host: &mut dyn Host, pos: [i32; 3], from: Piece, to: Piece) {
    let kept: Vec<(&str, String)> =
        from.properties().iter().filter_map(|key| host.block_property(pos, key).map(|value| (*key, value))).collect();
    let dimension = host.dimension();
    let Some(state) = host.default_state(&to.name()) else {
        return;
    };
    host.set_block(dimension, pos, state, util::UPDATE_ALL);
    for (key, value) in kept {
        host.set_block_property(pos, key, &value);
    }
}

impl Hooks for CopperWeathering {
    /// `HoneycombItem.useOn` and `AxeItem.useOn` on a palette block.
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        let honeycomb = &*event.stack.item == rules::HONEYCOMB;
        if !honeycomb && !rules::is_axe(&event.stack.item) {
            return Flow::Continue;
        }
        let pos = event.pos;
        let Some(piece) = rules::parse(&host.block(pos)) else {
            return Flow::Continue;
        };
        let (to, sound) = if honeycomb {
            match piece.waxed() {
                Some(to) => (to, rules::WAX_ON_SOUND),
                None => return Flow::Continue,
            }
        } else {
            match rules::axe_result(piece) {
                Some((to, action)) => (to, action.sound()),
                None => return Flow::Continue,
            }
        };
        let Some(player) = host.acting_player() else {
            return Flow::Continue;
        };
        if player.game_mode == util::SPECTATOR {
            return Flow::Continue;
        }
        if !util::first_click(host, player.uuid, pos) {
            return Flow::Cancel;
        }
        // The honeycomb is used up outside creative (`stack.shrink(1)`).
        if honeycomb && player.game_mode != util::CREATIVE && host.take_items(rules::HONEYCOMB, 1) != 1 {
            return Flow::Cancel;
        }
        change(host, pos, piece, to);
        host.play_sound(sound, util::centre(pos), BLOCKS, 1.0, 1.0);
        Flow::Cancel
    }
}
