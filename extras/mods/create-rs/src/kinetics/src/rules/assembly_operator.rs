//! `AssemblyOperatorBlockItem`: the item of the Mechanical Press, Mechanical Mixer, Spout and Deployer. Placed on the
//! top face of something it works on (a flat belt, a depot, a basin or a weighted ejector), the block goes two blocks
//! up, leaving the one-block gap these machines work across, instead of directly on top.
//!
//! The item's `place` runs after the clicked block's own use, so a depot or basin that takes the item from the hand
//! (a click without sneaking) gets it first, as in Create.

use crate::Pos;

/// The blocks registered with `.item(AssemblyOperatorBlockItem::new)`.
pub const OPERATORS: [&str; 4] = ["create:mechanical_press", "create:mechanical_mixer", "create:spout", "create:deployer"];

pub fn is_operator(item: &str) -> bool {
    OPERATORS.contains(&item)
}

/// `operatesOn`: a belt only while flat (`BeltSlope.HORIZONTAL`), a basin, a depot or a weighted ejector.
/// `slope` is the belt's `slope` property.
pub fn operates_on(block: &str, slope: Option<&str>) -> bool {
    match block {
        "create:belt" => slope == Some("horizontal"),
        "create:basin" | "create:depot" | "create:weighted_ejector" => true,
        _ => false,
    }
}

/// What `AssemblyOperatorBlockItem.place` does with a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The block goes at this position, two above the block clicked.
    Lifted(Pos),
    /// The spot two up is taken: `InteractionResult.FAIL`, nothing placed.
    Refused,
}

/// `place`: `clicked` is the block clicked, `face_up` whether its top face was clicked, `operates` its
/// [`operates_on`], and `lifted_free` whether the block two above it can be replaced. `None`: an ordinary placement.
pub fn decide(clicked: Pos, face_up: bool, operates: bool, lifted_free: bool) -> Option<Outcome> {
    if !(operates && face_up) {
        return None;
    }
    if lifted_free {
        Some(Outcome::Lifted([clicked[0], clicked[1] + 2, clicked[2]]))
    } else {
        Some(Outcome::Refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_machines_are_operators() {
        for item in OPERATORS {
            assert!(is_operator(item));
        }
        assert!(!is_operator("create:mechanical_saw"));
        assert!(!is_operator("create:depot"));
    }

    #[test]
    fn works_on_flat_belts_depots_basins_and_ejectors() {
        assert!(operates_on("create:depot", None));
        assert!(operates_on("create:basin", None));
        assert!(operates_on("create:weighted_ejector", None));
        assert!(operates_on("create:belt", Some("horizontal")));
        assert!(!operates_on("create:belt", Some("upward")));
        assert!(!operates_on("create:belt", Some("vertical")));
        assert!(!operates_on("create:belt", None));
        assert!(!operates_on("minecraft:stone", None));
    }

    #[test]
    fn the_top_of_a_depot_lifts_the_block_two_up() {
        assert_eq!(decide([4, 64, -2], true, true, true), Some(Outcome::Lifted([4, 66, -2])));
    }

    #[test]
    fn a_taken_spot_refuses() {
        assert_eq!(decide([0, 64, 0], true, true, false), Some(Outcome::Refused));
    }

    #[test]
    fn other_faces_and_blocks_place_as_usual() {
        assert_eq!(decide([0, 64, 0], false, true, true), None);
        assert_eq!(decide([0, 64, 0], true, false, true), None);
        assert_eq!(decide([0, 64, 0], false, false, false), None);
    }
}
