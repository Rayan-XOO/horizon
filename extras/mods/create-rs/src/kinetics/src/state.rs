//! Which [`Kind`] a block is, from its id, its state properties and what its block entity holds,
//! and the [`Node`] it is in its network: what the game glue and the oracle's scenarios hand
//! [`crate::solve`].

use crate::generators::motor_speed;
use crate::rules::sequenced_gearshift::rotation_axis;
use crate::stress::StressValues;
use crate::{Axis, Chain, ChainPart, Dir, Kind, Node};

/// What a block entity holds that decides its block's part in the network. Blocks without one
/// read none of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entity {
    /// A Creative Motor's speed or a Rotation Speed Controller's target, in RPM (its
    /// `ScrollValue`).
    pub target: i32,
    /// The redstone signal an Adjustable Chain Gearshift last read (`Signal`), 0 to 15.
    pub signal: u8,
    /// A Sequenced Gearshift's output speed as a multiple of its input: the running instruction's
    /// (`SequencedGearshiftBlockEntity.getModifier`), 0 while it is idle.
    pub sequence_modifier: i32,
}

/// The kind of the block `id` (`create:shaft`) in the state `property` reads
/// (`property("axis") == Some("x")`) with its block entity's `entity`, or `None` for a block
/// this doesn't know or a state that lacks a property it needs.
pub fn kind<'a>(
    id: &str,
    property: impl Fn(&str) -> Option<&'a str>,
    entity: &Entity,
) -> Option<Kind> {
    let axis = || property("axis").and_then(Axis::from_name);
    let facing = || property("facing").and_then(Dir::from_name);
    let flag = |name: &str| property(name).map(|value| value == "true");
    Some(match id.strip_prefix("create:")? {
        "shaft" | "andesite_encased_shaft" | "brass_encased_shaft" => Kind::Shaft(axis()?),
        "cogwheel" => Kind::Cogwheel(axis()?),
        "large_cogwheel" => Kind::LargeCogwheel(axis()?),
        "gearbox" => Kind::Gearbox(axis()?),
        "creative_motor" => Kind::Motor(facing()?),
        "hand_crank" => Kind::Crank(facing()?),
        "water_wheel" => Kind::WaterWheel(axis()?),
        // `GearshiftBlock`, `ClutchBlock`: unpowered, either is a plain shaft.
        "gearshift" if flag("powered")? => Kind::gearshift(axis()?),
        "clutch" if flag("powered")? => Kind::clutch(axis()?),
        "gearshift" | "clutch" => Kind::Shaft(axis()?),
        "andesite_encased_cogwheel" | "brass_encased_cogwheel" => {
            Kind::encased_cog(axis()?, false, flag("top_shaft")?, flag("bottom_shaft")?)
        }
        "andesite_encased_large_cogwheel" | "brass_encased_large_cogwheel" => {
            Kind::encased_cog(axis()?, true, flag("top_shaft")?, flag("bottom_shaft")?)
        }
        // `ChainDriveBlock`, `ChainGearshiftBlock`: the signal counts whether or not the state
        // says `powered`, as `ChainGearshiftBlockEntity` reads it.
        "encased_chain_drive" | "adjustable_chain_gearshift" => Kind::chain(Chain {
            axis: axis()?,
            along_first: flag("axis_along_first")?,
            part: property("part").and_then(ChainPart::from_name)?,
            signal: if id.ends_with("gearshift") {
                entity.signal.min(15)
            } else {
                0
            },
        }),
        // `SequencedGearshiftBlock`, `SpeedControllerBlock`: `axis` is their horizontal axis.
        "sequenced_gearshift" => Kind::sequenced(
            rotation_axis(axis()?, flag("vertical")?),
            entity.sequence_modifier,
        ),
        "rotation_speed_controller" => Kind::speed_controller(axis()?, entity.target),
        // `DrillBlock`: its shaft comes in from the back.
        "mechanical_drill" => Kind::shafts(&[facing()?.opposite()]),
        _ => return None,
    })
}

/// The block `id` as a node of its network: its [`kind`], the speed it makes (a Creative Motor's,
/// from `entity`), and what it costs and adds per RPM by `stress`. `None` where [`kind`] is.
pub fn node<'a>(
    id: &str,
    property: impl Fn(&str) -> Option<&'a str>,
    entity: &Entity,
    stress: &StressValues,
) -> Option<Node> {
    let kind = kind(id, property, entity)?;
    let generated = match kind {
        Kind::Motor(facing) => motor_speed(entity.target, facing),
        _ => 0.0,
    };
    Some(Node {
        kind,
        generated,
        capacity: stress.capacity(id),
        impact: stress.impact(id),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ends, Joint};

    fn of(id: &str, properties: &[(&'static str, &'static str)]) -> Option<Kind> {
        with(id, properties, &Entity::default())
    }

    fn with(
        id: &str,
        properties: &[(&'static str, &'static str)],
        entity: &Entity,
    ) -> Option<Kind> {
        kind(
            id,
            |name| {
                properties
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| *value)
            },
            entity,
        )
    }

    #[test]
    fn encased_shafts_are_shafts() {
        for id in [
            "create:andesite_encased_shaft",
            "create:brass_encased_shaft",
        ] {
            assert_eq!(of(id, &[("axis", "z")]), Some(Kind::Shaft(Axis::Z)));
        }
    }

    #[test]
    fn unpowered_gearshifts_and_clutches_are_shafts() {
        for id in ["create:gearshift", "create:clutch"] {
            let unpowered = of(id, &[("axis", "x"), ("powered", "false")]);
            assert_eq!(unpowered, Some(Kind::Shaft(Axis::X)));
        }
        let gearshift = of("create:gearshift", &[("axis", "x"), ("powered", "true")]);
        assert_eq!(gearshift, Some(Kind::gearshift(Axis::X)));
        let clutch = of("create:clutch", &[("axis", "y"), ("powered", "true")]);
        assert_eq!(clutch, Some(Kind::clutch(Axis::Y)));
    }

    #[test]
    fn encased_cogwheels_have_shafts_where_their_state_says() {
        let cog = of(
            "create:brass_encased_large_cogwheel",
            &[
                ("axis", "x"),
                ("top_shaft", "true"),
                ("bottom_shaft", "false"),
            ],
        )
        .unwrap();
        assert_eq!(cog.cog(), Some((Axis::X, true)));
        assert!(cog.has_shaft(Dir::East));
        assert!(!cog.has_shaft(Dir::West));
    }

    #[test]
    fn a_drill_takes_its_shaft_from_the_back() {
        let drill = of("create:mechanical_drill", &[("facing", "north")]).unwrap();
        assert!(drill.has_shaft(Dir::South));
        assert!(!drill.has_shaft(Dir::North));
    }

    #[test]
    fn only_the_adjustable_chain_gearshift_reads_the_signal() {
        let state = [
            ("axis", "x"),
            ("axis_along_first", "false"),
            ("part", "start"),
        ];
        let entity = Entity {
            signal: 13,
            ..Entity::default()
        };
        let chain = |kind: Kind| match kind {
            Kind::Shafts(Ends {
                joint: Joint::Chain(chain),
                ..
            }) => chain,
            other => panic!("{other:?} is no chain drive"),
        };
        let gearshift = with("create:adjustable_chain_gearshift", &state, &entity).unwrap();
        assert_eq!(chain(gearshift).signal, 13);
        let drive = with("create:encased_chain_drive", &state, &entity).unwrap();
        assert_eq!(chain(drive).signal, 0);
    }

    #[test]
    fn a_sequenced_gearshift_turns_its_output_by_the_running_instruction() {
        let entity = Entity {
            sequence_modifier: -2,
            ..Entity::default()
        };
        let state = [("axis", "z"), ("vertical", "true")];
        assert_eq!(
            with("create:sequenced_gearshift", &state, &entity),
            Some(Kind::sequenced(Axis::Y, -2))
        );
    }

    #[test]
    fn a_speed_controller_conveys_its_target() {
        let entity = Entity {
            target: 64,
            ..Entity::default()
        };
        assert_eq!(
            with(
                "create:rotation_speed_controller",
                &[("axis", "x")],
                &entity
            ),
            Some(Kind::speed_controller(Axis::X, 64))
        );
    }

    #[test]
    fn unknown_blocks_and_missing_properties_are_none() {
        assert_eq!(of("create:andesite_casing", &[]), None);
        assert_eq!(of("minecraft:stone", &[]), None);
        assert_eq!(of("create:shaft", &[]), None);
        assert_eq!(of("create:clutch", &[("axis", "x")]), None);
    }

    fn node_of(id: &str, properties: &[(&'static str, &'static str)], entity: &Entity) -> Node {
        let property = |name: &str| {
            properties
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| *value)
        };
        node(id, property, entity, &StressValues::default()).expect("a kinetic block")
    }

    #[test]
    fn a_creative_motor_makes_its_scroll_value_and_its_capacity() {
        let entity = Entity {
            target: 64,
            ..Entity::default()
        };
        let east = node_of("create:creative_motor", &[("facing", "east")], &entity);
        assert_eq!(east.kind, Kind::Motor(Dir::East));
        assert_eq!(east.generated, 64.0);
        assert_eq!(east.capacity, 16384.0);
        assert_eq!(east.impact, 0.0);
        let west = node_of("create:creative_motor", &[("facing", "west")], &entity);
        assert_eq!(west.generated, -64.0);
    }

    #[test]
    fn a_relay_makes_nothing_and_costs_what_the_stress_values_say() {
        let entity = Entity {
            target: 64,
            ..Entity::default()
        };
        let controller = node_of(
            "create:rotation_speed_controller",
            &[("axis", "z")],
            &entity,
        );
        assert_eq!(controller.generated, 0.0);
        assert_eq!(controller.capacity, 0.0);
        let (stress, _) = StressValues::read(
            "[kinetics.stressValues.v2.impact]\nrotation_speed_controller = 2.0\n",
        );
        let property = |name: &str| (name == "axis").then_some("z");
        let costly = node(
            "create:rotation_speed_controller",
            property,
            &entity,
            &stress,
        );
        assert_eq!(costly.map(|node| node.impact), Some(2.0));
    }

    #[test]
    fn no_node_where_there_is_no_kind() {
        let stress = StressValues::default();
        assert_eq!(
            node("create:shaft", |_| None, &Entity::default(), &stress),
            None
        );
    }
}
