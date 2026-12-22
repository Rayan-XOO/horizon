//! Create's stress values (`CStress`): what a block's rotation costs its network per RPM (its impact)
//! and what a generator provides per RPM (its capacity). Create keeps them in its server config,
//! `create-server.toml`, under `[kinetics.stressValues.v2]`, one key per block, and so does this port: a
//! server owner's section copies across as it is.
//!
//! [`StressValues::read`] reads the section as NeoForge's config spec does: a key it doesn't know is
//! dropped, and a value that isn't a decimal number (`4` rather than `4.0`, as `ConfigValue<Double>`
//! refuses an integer) is put back to its default. Each such correction is reported.
//!
//! The rule crate has no dependencies (a registry crate in a native mod is one more thing every
//! player is asked to trust), so this reads the TOML Create writes, not all of TOML: the section's
//! two tables under their own `[...]` headers, one `key = value` a line, comments after `#`. The
//! rest of the file is skipped unread.

use std::collections::BTreeMap;

/// The table the values live in, as dotted TOML keys.
pub const SECTION: &str = "kinetics.stressValues.v2";

/// Create's defaults (`CStress.setImpact` and `setNoImpact` on each block's registration), by the
/// block's path: what Create 6.0.10 writes into a new `create-server.toml`
/// (checked against the oracle's in `tests/oracle_stress.rs`).
pub const DEFAULT_IMPACTS: &[(&str, f64)] = &[
    ("adjustable_chain_gearshift", 0.0),
    ("andesite_encased_cogwheel", 0.0),
    ("andesite_encased_large_cogwheel", 0.0),
    ("andesite_encased_shaft", 0.0),
    ("belt", 0.0),
    ("brass_encased_cogwheel", 0.0),
    ("brass_encased_large_cogwheel", 0.0),
    ("brass_encased_shaft", 0.0),
    ("chain_conveyor", 1.0),
    ("clockwork_bearing", 4.0),
    ("clutch", 0.0),
    ("cogwheel", 0.0),
    ("copper_backtank", 4.0),
    ("crushing_wheel", 8.0),
    ("cuckoo_clock", 1.0),
    ("deployer", 4.0),
    ("display_board", 0.0),
    ("elevator_pulley", 4.0),
    ("encased_chain_drive", 0.0),
    ("encased_fan", 2.0),
    ("flywheel", 0.0),
    ("gantry_shaft", 0.0),
    ("gearbox", 0.0),
    ("gearshift", 0.0),
    ("hose_pulley", 4.0),
    ("large_cogwheel", 0.0),
    ("mechanical_arm", 2.0),
    ("mechanical_bearing", 4.0),
    ("mechanical_crafter", 2.0),
    ("mechanical_drill", 4.0),
    ("mechanical_mixer", 4.0),
    ("mechanical_piston", 4.0),
    ("mechanical_press", 8.0),
    ("mechanical_pump", 4.0),
    ("mechanical_saw", 4.0),
    ("millstone", 4.0),
    ("mysterious_cuckoo_clock", 1.0),
    ("netherite_backtank", 4.0),
    ("rope_pulley", 4.0),
    ("rotation_speed_controller", 0.0),
    ("sequenced_gearshift", 0.0),
    ("shaft", 0.0),
    ("speedometer", 0.0),
    ("sticky_mechanical_piston", 4.0),
    ("stressometer", 0.0),
    ("turntable", 4.0),
    ("weighted_ejector", 2.0),
];

/// Create's default capacities (`CStress.setCapacity`).
pub const DEFAULT_CAPACITIES: &[(&str, f64)] = &[
    ("copper_valve_handle", 8.0),
    ("creative_motor", 16384.0),
    ("hand_crank", 8.0),
    ("large_water_wheel", 128.0),
    ("steam_engine", 1024.0),
    ("water_wheel", 32.0),
    ("windmill_bearing", 512.0),
];

/// The path of a Create block's id: only Create's own blocks are in its config
/// (`CStress.assertFromCreate`).
fn path(block: &str) -> Option<&str> {
    block.strip_prefix("create:")
}

fn lookup(table: &[(&str, f64)], block: &str) -> f32 {
    path(block)
        .and_then(|path| table.iter().find(|(key, _)| *key == path))
        .map_or(0.0, |(_, value)| *value as f32)
}

/// A block's impact with the default config: 0 for one that has none (`BlockStressValues.getImpact`
/// finds no value).
pub fn default_impact(block: &str) -> f32 {
    lookup(DEFAULT_IMPACTS, block)
}

/// A block's capacity with the default config.
pub fn default_capacity(block: &str) -> f32 {
    lookup(DEFAULT_CAPACITIES, block)
}

/// The stress values a world's server config sets.
#[derive(Clone, Debug, PartialEq)]
pub struct StressValues {
    impacts: BTreeMap<String, f64>,
    capacities: BTreeMap<String, f64>,
}

impl Default for StressValues {
    fn default() -> Self {
        let table = |defaults: &[(&str, f64)]| {
            defaults
                .iter()
                .map(|(key, value)| ((*key).to_owned(), *value))
                .collect()
        };
        StressValues {
            impacts: table(DEFAULT_IMPACTS),
            capacities: table(DEFAULT_CAPACITIES),
        }
    }
}

/// Something [`StressValues::read`] put right, as NeoForge logs "Incorrect key ... was corrected".
#[derive(Clone, Debug, PartialEq)]
pub enum Correction {
    /// A key no Create block has: dropped.
    Unknown(String),
    /// A value that isn't a decimal number: the default kept.
    NotADecimal(String),
    /// A line of the section that isn't `key = value` (its number, from 1): skipped.
    Unreadable(usize),
}

impl std::fmt::Display for Correction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown(key) => write!(f, "{key} is no block's: dropped"),
            Self::NotADecimal(key) => write!(f, "{key} isn't a decimal number: its default kept"),
            Self::Unreadable(line) => write!(f, "line {line} isn't `key = value`: skipped"),
        }
    }
}

/// A TOML float: a decimal point or an exponent, or `inf` or `nan`; an integer isn't one.
fn decimal(value: &str) -> Option<f64> {
    let unsigned = value.trim_start_matches(['+', '-']);
    let float = unsigned.contains(['.', 'e', 'E']) || unsigned == "inf" || unsigned == "nan";
    float.then(|| value.replace('_', "").parse().ok()).flatten()
}

impl StressValues {
    /// The impact of `block` (`create:mechanical_drill`) per RPM; 0 for a block without one.
    pub fn impact(&self, block: &str) -> f32 {
        Self::get(&self.impacts, block)
    }

    /// The capacity of `block` per RPM; 0 for a block that generates nothing.
    pub fn capacity(&self, block: &str) -> f32 {
        Self::get(&self.capacities, block)
    }

    fn get(table: &BTreeMap<String, f64>, block: &str) -> f32 {
        path(block)
            .and_then(|path| table.get(path))
            .map_or(0.0, |value| *value as f32)
    }

    /// The values a server config's text sets, starting from the defaults, and what had to be
    /// corrected. A config without the section (or a part of it) keeps the defaults.
    pub fn read(server_config: &str) -> (Self, Vec<Correction>) {
        let mut values = StressValues::default();
        let mut corrections = Vec::new();
        // The table the lines are in, while it is one of the section's.
        let mut table: Option<(&str, &mut BTreeMap<String, f64>)> = None;
        for (index, line) in server_config.lines().enumerate() {
            let line = line.split('#').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            if let Some(header) = line.strip_prefix('[') {
                let header: String = header.trim_end_matches(']').split_whitespace().collect();
                table = match header.strip_prefix(SECTION) {
                    Some(".impact") => Some(("impact", &mut values.impacts)),
                    Some(".capacity") => Some(("capacity", &mut values.capacities)),
                    _ => None,
                };
                continue;
            }
            let Some((name, table)) = table.as_mut() else {
                continue;
            };
            let Some((key, value)) = line.split_once('=') else {
                corrections.push(Correction::Unreadable(index + 1));
                continue;
            };
            let key = key.trim().trim_matches('"');
            let at = format!("{SECTION}.{name}.{key}");
            match (table.get_mut(key), decimal(value.trim())) {
                (None, _) => corrections.push(Correction::Unknown(at)),
                (Some(_), None) => corrections.push(Correction::NotADecimal(at)),
                (Some(slot), Some(value)) => *slot = value,
            }
        }
        (values, corrections)
    }

    /// The section as Create writes it into a new `create-server.toml`, with these values: the
    /// default text of the port's server config.
    pub fn write(&self) -> String {
        let mut text = String::from(
            "#.\n#Fine tune the kinetic stats of individual components\n[kinetics.stressValues.v2]\n",
        );
        for (name, comment, table) in [
            (
                "impact",
                "Configure the individual stress impact of mechanical blocks. Note that this cost is doubled for every speed increase it receives.",
                &self.impacts,
            ),
            (
                "capacity",
                "Configure how much stress a source can accommodate for.",
                &self.capacities,
            ),
        ] {
            text.push_str(&format!(
                "\n\t#.\n\t#[in Stress Units]\n\t#{comment}\n\t[{SECTION}.{name}]\n"
            ));
            for (key, value) in table {
                text.push_str(&format!("\t\t{key} = {value:?}\n"));
            }
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_outside_the_config_have_none() {
        assert_eq!(default_impact("create:mechanical_press"), 8.0);
        assert_eq!(default_impact("create:andesite_casing"), 0.0);
        assert_eq!(default_impact("mechanical_press"), 0.0);
        assert_eq!(default_capacity("create:creative_motor"), 16384.0);
        assert_eq!(default_capacity("create:shaft"), 0.0);
    }

    #[test]
    fn the_written_defaults_read_back_as_the_defaults() {
        let written = StressValues::default().write();
        let (read, corrections) = StressValues::read(&written);
        assert_eq!(read, StressValues::default());
        assert!(corrections.is_empty(), "{corrections:?}");
    }

    #[test]
    fn a_server_config_sets_values_and_is_corrected_where_wrong() {
        let config = "[kinetics.stressValues.v2.impact]\n\
                      mechanical_drill = 6.5\n\
                      mechanical_press = 4\n\
                      lava_pump = 1.0\n\
                      [kinetics.stressValues.v2.capacity]\n\
                      water_wheel = 64.0\n";
        let (values, corrections) = StressValues::read(config);
        assert_eq!(values.impact("create:mechanical_drill"), 6.5);
        assert_eq!(values.impact("create:mechanical_press"), 8.0);
        assert_eq!(values.capacity("create:water_wheel"), 64.0);
        assert_eq!(values.capacity("create:hand_crank"), 8.0);
        assert_eq!(
            corrections,
            [
                Correction::NotADecimal(format!("{SECTION}.impact.mechanical_press")),
                Correction::Unknown(format!("{SECTION}.impact.lava_pump")),
            ]
        );
    }

    #[test]
    fn a_config_without_the_section_keeps_the_defaults() {
        let config = "[kinetics]\n\
                      \tmaxBeltLength = 20\n\
                      [kinetics.stressValues.v2]\n\
                      \tshaft = 4.0\n";
        let (values, corrections) = StressValues::read(config);
        assert_eq!(values, StressValues::default());
        assert!(corrections.is_empty(), "{corrections:?}");
    }

    #[test]
    fn values_are_toml_floats_and_lines_may_end_in_comments() {
        let config = "[ kinetics.stressValues.v2.impact ]\n\
                      \"mechanical_saw\" = 1e1 # ten\n\
                      mechanical_drill = +1_0.5\n\
                      mechanical_press\n\
                      [logistics]\n\
                      mechanical_mixer = 1.0\n";
        let (values, corrections) = StressValues::read(config);
        assert_eq!(values.impact("create:mechanical_saw"), 10.0);
        assert_eq!(values.impact("create:mechanical_drill"), 10.5);
        assert_eq!(values.impact("create:mechanical_mixer"), 4.0);
        assert_eq!(corrections, [Correction::Unreadable(4)]);
    }

    #[test]
    fn corrections_say_what_was_put_right() {
        let unknown = Correction::Unknown(format!("{SECTION}.impact.lava_pump"));
        assert_eq!(
            unknown.to_string(),
            "kinetics.stressValues.v2.impact.lava_pump is no block's: dropped"
        );
        assert_eq!(
            Correction::Unreadable(4).to_string(),
            "line 4 isn't `key = value`: skipped"
        );
    }
}
