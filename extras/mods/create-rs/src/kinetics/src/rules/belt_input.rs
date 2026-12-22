//! Which block takes items from a belt end, a chute, a funnel, an ejector or a tunnel, from which
//! face, and how much (`DirectBeltInputBehaviour`, Create 6.0.10). The glue is `belt.rs`
//! (`can_insert_from_side`, `handle_insertion`, the one entry point every giver calls) and each
//! block's module, which registers itself with `belt::register_input`.
//!
//! What Create's source says, block by block (`side` is the way the item moves):
//!
//! | block | `canInsertFromSide` | what `handleInsertion` takes |
//! |---|---|---|
//! | Belt | slope carries, speed not 0, not from its own front | one stack, at the entry cell |
//! | Depot, Ejector | any | the free stack, one stack at most (`DepotBehaviour`) |
//! | Basin | any | its item handler (`insertItemStacked`) |
//! | Chute, Smart Chute | `canDirectlyInsertCached` | the one item slot |
//! | Funnel | `supportsDirectBeltInput` (a funnel on top of a belt, no side) | `FunnelBlock.tryInsert` |
//! | Item Drain | any | the one slot (`tryInsertingFromSide`) |
//! | Saw | any, whatever its facing | its inventory, slot 0 when empty ([`saw_takes_from`]: not an item moving down) |
//! | Millstone | any (the default behaviour) | [`input_taken`] into the one input slot, recipes only |
//! | Crushing Wheel Controller | [`controller_takes_from`] | [`controller_taken`] into slot 0 |
//! | Mechanical Crafter, Drill | no behaviour: these only READ one (the crafter's output, the drill's cobble generator) | nothing |
//!
//! The Crusher Controller's own output goes through the same behaviour ([`controller_output_cell`]).

use crate::{Dir, Pos};

/// What the one input slot of a block holds, for [`input_taken`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Empty,
    /// The same item (and components) as the stack offered, this many of it.
    Same(u32),
    /// Another item.
    Other,
}

/// `ItemHandlerHelper.insertItemStacked` into a block with one input slot (the Millstone, whose
/// `MillstoneInventoryHandler` refuses its output slots): how many of `count` go in, `limit`
/// being the smaller of the slot limit and the item's stack size. The caller has already made
/// sure the item is one the block takes (a milling recipe).
pub fn input_taken(held: Held, count: u32, limit: u32) -> u32 {
    match held {
        Held::Empty => count.min(limit),
        Held::Same(have) => limit.saturating_sub(have).min(count),
        Held::Other => 0,
    }
}

/// `CrushingWheelControllerBlockEntity.supportsDirectBeltInput`: a controller facing down takes
/// items from any side; any other facing takes only those moving along its own facing (the way it
/// throws its results). An upward one takes none, since no belt moves "up" onto it.
pub fn controller_takes_from(facing: Dir, side: Dir) -> bool {
    facing == Dir::Down || facing == side
}

/// `SawBlockEntity`'s `DirectBeltInputBehaviour` is the plain one (always `canInsertFromSide`), whose insertion
/// asks the saw's item capability for the side the item moves towards; the saw gives its inventory to every side but
/// `DOWN` (`registerCapabilities`), whatever its facing. So an item moving down onto it (a chute, a funnel above)
/// is not taken, one moving sideways or up is, from any belt, funnel or tunnel.
pub fn saw_takes_from(side: Dir) -> bool {
    side != Dir::Down
}

/// The controller's `ProcessingInventory.insertItem` through `insertItemStacked`: how many of
/// `count` it takes. Only a controller with nothing in it and no mob being crushed takes
/// anything (`isItemValid` is `slot == 0 && isEmpty() && processingEntity == null`), and then up
/// to `limit` into slot 0.
///
/// This is Create's own rule, not a simplification: `ItemStackHandler.insertItem` asks
/// `isItemValid` first, so a half-filled slot 0 refuses more (it is not empty) and the overflow of
/// a full stack cannot go to slot 1 (`slot == 0` only). The rest stays on the belt.
pub fn controller_taken(empty: bool, crushing_entity: bool, count: u32, limit: u32) -> u32 {
    if !empty || crushing_entity {
        return 0;
    }
    count.min(limit)
}

/// The cell a controller hands its results to (`worldPosition.below().relative(facing, ...)`), none
/// for an upward one, which throws them. A horizontal one reaches one cell out and down, a
/// downward one the cell below.
pub fn controller_output_cell(pos: Pos, facing: Dir) -> Option<Pos> {
    if facing == Dir::Up {
        return None;
    }
    let mut cell = [pos[0], pos[1] - 1, pos[2]];
    if facing != Dir::Down {
        let step = facing.sign();
        match facing.axis() {
            crate::Axis::X => cell[0] += step,
            crate::Axis::Z => cell[2] += step,
            crate::Axis::Y => {}
        }
    }
    Some(cell)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_millstone_fills_its_one_slot_and_tops_it_up() {
        assert_eq!(input_taken(Held::Empty, 10, 64), 10);
        assert_eq!(input_taken(Held::Empty, 100, 64), 64);
        assert_eq!(input_taken(Held::Same(60), 10, 64), 4);
        assert_eq!(input_taken(Held::Same(64), 10, 64), 0);
        // A stack that holds 16 at most.
        assert_eq!(input_taken(Held::Empty, 30, 16), 16);
        assert_eq!(input_taken(Held::Same(15), 30, 16), 1);
    }

    #[test]
    fn a_millstone_with_another_item_takes_nothing() {
        assert_eq!(input_taken(Held::Other, 5, 64), 0);
    }

    #[test]
    fn a_downward_controller_takes_from_every_side() {
        for side in Dir::ALL {
            assert!(controller_takes_from(Dir::Down, side));
        }
    }

    #[test]
    fn a_sideways_controller_takes_only_items_moving_its_way() {
        assert!(controller_takes_from(Dir::East, Dir::East));
        assert!(!controller_takes_from(Dir::East, Dir::West));
        assert!(!controller_takes_from(Dir::East, Dir::North));
        assert!(!controller_takes_from(Dir::North, Dir::Down));
    }

    #[test]
    fn an_upward_controller_takes_nothing_moving_horizontally() {
        for side in [Dir::North, Dir::South, Dir::East, Dir::West, Dir::Down] {
            assert!(!controller_takes_from(Dir::Up, side));
        }
    }

    #[test]
    fn a_saw_takes_every_side_but_down() {
        for side in [Dir::North, Dir::South, Dir::East, Dir::West, Dir::Up] {
            assert!(saw_takes_from(side));
        }
        assert!(!saw_takes_from(Dir::Down));
    }

    #[test]
    fn a_controller_refuses_a_half_filled_slot_as_create_does() {
        // Slot 0 holds 10: `isItemValid` is false for it (not empty) and for slot 1 (not slot 0).
        assert_eq!(controller_taken(false, false, 20, 64), 0);
        // A full offer into an empty one takes only the slot limit; the rest stays with the giver.
        assert_eq!(controller_taken(true, false, 100, 64), 64);
    }

    #[test]
    fn a_controller_takes_one_batch_when_empty_and_free() {
        assert_eq!(controller_taken(true, false, 10, 64), 10);
        assert_eq!(controller_taken(true, false, 100, 64), 64);
        assert_eq!(controller_taken(false, false, 10, 64), 0);
        assert_eq!(controller_taken(true, true, 10, 64), 0);
    }

    #[test]
    fn a_controller_hands_its_results_one_cell_out_and_down() {
        let at = [10, 70, -3];
        assert_eq!(controller_output_cell(at, Dir::Down), Some([10, 69, -3]));
        assert_eq!(controller_output_cell(at, Dir::East), Some([11, 69, -3]));
        assert_eq!(controller_output_cell(at, Dir::West), Some([9, 69, -3]));
        assert_eq!(controller_output_cell(at, Dir::North), Some([10, 69, -4]));
        assert_eq!(controller_output_cell(at, Dir::South), Some([10, 69, -2]));
        assert_eq!(controller_output_cell(at, Dir::Up), None);
    }
}
