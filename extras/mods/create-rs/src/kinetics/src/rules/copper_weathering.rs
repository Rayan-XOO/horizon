//! Create's copper palette weathering (`CopperBlockSet`: `WeatheringCopperFullBlock`, `WeatheringCopperSlabBlock`
//! and `WeatheringCopperStairBlock` for the shingles and the tiles), waxing and scraping. No game types: the game
//! glue is `machines/copper_weathering.rs`.
//!
//! Vanilla's copper weathers by its block's name (`WeatheringCopper.NEXT_BY_BLOCK`), which a block declared by a
//! content mod never joins, so the palette's own blocks are told apart here by name and the game's random tick
//! hook does the rest.
//!
//! `WeatheringCopper.changeOverTime` (`ChangeOverTimeBlock`):
//! - on a random tick, `random.nextFloat() < 0.05688889` starts it (about once in 17.6 ticks that hit the block);
//! - `getNextState` counts the unwaxed weathering blocks (any mod's, vanilla's included) within a Manhattan distance of 4: one
//!   that is less weathered than this block stops it; the blocks as weathered make `same`, the more weathered
//!   ones `older`; the chance is `((older + 1) / (older + same + 1))^2`, times 0.75 for an unaffected block.
//!
//! Known differences from Create: a sneaking player's axe never reaches the block (vanilla skips a block's use for
//! a sneaking player holding an item, and the axe is not an item of this mod), the axe takes no wear, and waxing
//! and scraping show no particles (the old host has none to send from a player's click).

/// The age prefixes, `WeatheringCopper.WeatherState` in order.
const AGES: [&str; 4] = ["", "exposed_", "weathered_", "oxidized_"];
/// What a palette block is called without its prefixes (`non_plural` in `tools/content/palettes.py`).
const BASES: [&str; 6] = [
    "copper_shingles",
    "copper_shingle_slab",
    "copper_shingle_stairs",
    "copper_tiles",
    "copper_tile_slab",
    "copper_tile_stairs",
];
const WAXED: &str = "waxed_";

/// `ChangeOverTimeBlock.changeOverTime`'s first roll.
pub const CHANCE: f32 = 0.056_888_89;
/// The reach of `getNextState`'s look at other weathering blocks.
pub const REACH: i32 = 4;

/// A block of the palette: which block (an index into [`BASES`]), how weathered (0 to 3) and whether waxed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    base: usize,
    pub age: u8,
    pub waxed: bool,
}

impl Piece {
    /// `create:<waxed_><age_><base>`.
    pub fn name(self) -> String {
        format!(
            "create:{}{}{}",
            if self.waxed { WAXED } else { "" },
            AGES[usize::from(self.age)],
            BASES[self.base]
        )
    }

    /// The state properties a copy of this block keeps when it changes into another of the palette: the
    /// slab's `type` and the stairs' `facing`, `half` and `shape`, and `waterlogged` for both.
    pub fn properties(self) -> &'static [&'static str] {
        match BASES[self.base] {
            "copper_shingle_slab" | "copper_tile_slab" => &["type", "waterlogged"],
            "copper_shingle_stairs" | "copper_tile_stairs" => &["facing", "half", "shape", "waterlogged"],
            _ => &[],
        }
    }

    /// `WeatheringCopper.getNext`: one step more weathered; none for an oxidised or waxed block.
    pub fn next(self) -> Option<Piece> {
        (!self.waxed && self.age < 3).then(|| Piece { age: self.age + 1, ..self })
    }

    /// `WeatheringCopper.getPrevious`: one step less weathered (scraping); none for a waxed or unaffected block.
    pub fn previous(self) -> Option<Piece> {
        (!self.waxed && self.age > 0).then(|| Piece { age: self.age - 1, ..self })
    }

    /// `HoneycombItem.getWaxed`: the waxed block; none for one that is.
    pub fn waxed(self) -> Option<Piece> {
        (!self.waxed).then_some(Piece { waxed: true, ..self })
    }

    /// `HoneycombItem.getUnwaxed`: the block with its wax scraped off; none for one with none.
    pub fn unwaxed(self) -> Option<Piece> {
        self.waxed.then_some(Piece { waxed: false, ..self })
    }

    /// Whether the block takes part in weathering at all (`isRandomlyTicking`): unwaxed and not yet oxidised.
    pub fn weathers(self) -> bool {
        self.next().is_some()
    }
}

/// The palette block a name is (with or without `create:`).
pub fn parse(name: &str) -> Option<Piece> {
    let name = name.strip_prefix("create:")?;
    let (waxed, name) = match name.strip_prefix(WAXED) {
        Some(rest) => (true, rest),
        None => (false, name),
    };
    // The unaffected prefix is empty, so try the longer ones first.
    let (age, base) = (1..4)
        .find_map(|age| name.strip_prefix(AGES[age]).map(|rest| (age as u8, rest)))
        .unwrap_or((0, name));
    let base = BASES.iter().position(|candidate| *candidate == base)?;
    Some(Piece { base, age, waxed })
}

/// What `axe` does to a block it is used on (`AxeItem.evaluateNewBlockState`, the copper part): scrape a
/// weathered block one step back, else take the wax off.
pub fn axe_result(piece: Piece) -> Option<(Piece, AxeAction)> {
    if let Some(previous) = piece.previous() {
        return Some((previous, AxeAction::Scrape));
    }
    piece.unwaxed().map(|unwaxed| (unwaxed, AxeAction::WaxOff))
}

/// What `ItemAbilities.AXE_SCRAPE`, then `AXE_WAX_OFF`, make of a block (`SandPaperItem.useOn`: `getToolModifiedState`) for the
/// palette's blocks and vanilla's copper alike: the new block's name and which of the two it was. A weathered block scrapes one
/// stage back; a waxed one loses its wax.
pub fn scrape_result(name: &str) -> Option<(String, AxeAction)> {
    if let Some(piece) = parse(name) {
        return axe_result(piece).map(|(to, action)| (to.name(), action));
    }
    let rest = name.strip_prefix("minecraft:")?;
    let (waxed, rest) = match rest.strip_prefix(WAXED) {
        Some(rest) => (true, rest),
        None => (false, rest),
    };
    let (age, base) = split_vanilla(rest)?;
    if waxed {
        return Some((format!("minecraft:{rest}"), AxeAction::WaxOff));
    }
    (age > 0).then(|| (format!("minecraft:{}", vanilla_name(age - 1, base)), AxeAction::Scrape))
}

/// The vanilla weathering families by their name without age: `copper_block` is the unaffected block of the plain family
/// (`copper`), later ages are `<age>_copper`.
const VANILLA_BASES: [&str; 15] = [
    "copper",
    "cut_copper",
    "cut_copper_slab",
    "cut_copper_stairs",
    "chiseled_copper",
    "copper_grate",
    "copper_bulb",
    "copper_door",
    "copper_trapdoor",
    "lightning_rod",
    "copper_chest",
    "copper_golem_statue",
    "copper_bars",
    "copper_chain",
    "copper_lantern",
];

/// Splits a vanilla copper block's name (no namespace, no wax) into its age and family.
fn split_vanilla(name: &str) -> Option<(u8, &str)> {
    let (age, base) = (1..4)
        .find_map(|age| name.strip_prefix(AGES[age]).map(|rest| (age as u8, rest)))
        .unwrap_or((0, name));
    // The plain block is `copper_block` unaffected and `<age>_copper` after; `copper_block` has no age prefix.
    let base = match (age, base) {
        (0, "copper_block") => "copper",
        (_, "copper_block") | (0, "copper") => return None,
        _ => base,
    };
    VANILLA_BASES.contains(&base).then_some((age, base))
}

fn vanilla_name(age: u8, base: &str) -> String {
    match (age, base) {
        (0, "copper") => "copper_block".to_owned(),
        _ => format!("{}{base}", AGES[usize::from(age)]),
    }
}

/// Which of the axe's two copper effects happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxeAction {
    /// `item.axe.scrape`, level event 3005.
    Scrape,
    /// `item.axe.wax_off`, level event 3004.
    WaxOff,
}

impl AxeAction {
    pub fn sound(self) -> &'static str {
        match self {
            AxeAction::Scrape => "minecraft:item.axe.scrape",
            AxeAction::WaxOff => "minecraft:item.axe.wax_off",
        }
    }
}

/// `HoneycombItem`'s own sound (level event 3003).
pub const WAX_ON_SOUND: &str = "minecraft:item.honeycomb.wax_on";
pub const HONEYCOMB: &str = "minecraft:honeycomb";

/// Whether `item` is one of the axes (`AxeItem`): the vanilla tiers' `<tier>_axe`.
pub fn is_axe(item: &str) -> bool {
    item.strip_prefix("minecraft:").is_some_and(|rest| rest.ends_with("_axe"))
}

/// The age (0 to 3) of an unwaxed weathering copper block of `ChangeOverTimeBlock`'s kind: the palette's and vanilla's
/// (`WeatheringCopper.WeatherState` is one enum for all of them). A waxed block is a plain block and counts for nothing.
pub fn neighbour_age(name: &str) -> Option<u8> {
    if let Some(piece) = parse(name) {
        return (!piece.waxed).then_some(piece.age);
    }
    let name = name.strip_prefix("minecraft:")?;
    if name.starts_with(WAXED) {
        return None;
    }
    let (age, base) = (1..4)
        .find_map(|age| name.strip_prefix(AGES[age]).map(|rest| (age as u8, rest)))
        .unwrap_or((0, name));
    const VANILLA: [&str; 15] = [
        // The block itself is `copper_block` unaffected and `<age>_copper` after.
        "copper_block",
        "copper",
        "cut_copper",
        "cut_copper_slab",
        "cut_copper_stairs",
        "chiseled_copper",
        "copper_grate",
        "copper_bulb",
        "copper_door",
        "copper_trapdoor",
        "lightning_rod",
        "copper_chest",
        "copper_golem_statue",
        "copper_bars",
        "copper_chain",
    ];
    (VANILLA.contains(&base) || base == "copper_lantern").then_some(age)
}

/// The offsets `BlockPos.withinManhattanStream(pos, 4, 4, 4)` visits, the block itself left out.
pub fn offsets() -> Vec<[i32; 3]> {
    let mut out = Vec::new();
    for dx in -REACH..=REACH {
        for dy in -REACH..=REACH {
            for dz in -REACH..=REACH {
                let distance = dx.abs() + dy.abs() + dz.abs();
                if distance > 0 && distance <= REACH {
                    out.push([dx, dy, dz]);
                }
            }
        }
    }
    out
}

/// `ChangeOverTimeBlock.changeOverTime` and `getNextState`: whether a block of `age` takes its next step, for the
/// ages of the weathering blocks near it and the two rolls (`nextFloat` for the start, `nextFloat` for the chance).
pub fn steps(age: u8, near: impl IntoIterator<Item = u8>, start_roll: f32, chance_roll: f32) -> bool {
    if start_roll >= CHANCE {
        return false;
    }
    let (mut same, mut older) = (0u32, 0u32);
    for other in near {
        if other < age {
            return false;
        }
        if other > age {
            older += 1;
        } else {
            same += 1;
        }
    }
    let f = (older + 1) as f32 / (older + same + 1) as f32;
    let modifier = if age == 0 { 0.75 } else { 1.0 };
    chance_roll < f * f * modifier
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sand_paper_scrapes_a_stage_or_the_wax_off_both_palette_and_vanilla() {
        let scrape = |name: &str| scrape_result(name);
        assert_eq!(scrape("create:exposed_copper_shingles"), Some(("create:copper_shingles".into(), AxeAction::Scrape)));
        assert_eq!(
            scrape("create:waxed_weathered_copper_tile_slab"),
            Some(("create:weathered_copper_tile_slab".into(), AxeAction::WaxOff))
        );
        assert_eq!(scrape("create:copper_shingles"), None);
        assert_eq!(scrape("minecraft:exposed_copper"), Some(("minecraft:copper_block".into(), AxeAction::Scrape)));
        assert_eq!(
            scrape("minecraft:oxidized_cut_copper_stairs"),
            Some(("minecraft:weathered_cut_copper_stairs".into(), AxeAction::Scrape))
        );
        assert_eq!(scrape("minecraft:waxed_copper_block"), Some(("minecraft:copper_block".into(), AxeAction::WaxOff)));
        assert_eq!(
            scrape("minecraft:waxed_oxidized_copper_door"),
            Some(("minecraft:oxidized_copper_door".into(), AxeAction::WaxOff))
        );
        assert_eq!(scrape("minecraft:copper_block"), None);
        assert_eq!(scrape("minecraft:stone"), None);
        // No such blocks.
        assert_eq!(scrape("minecraft:exposed_copper_block"), None);
        assert_eq!(scrape("minecraft:copper"), None);
    }

    #[test]
    fn every_name_of_the_palette_is_read_and_written_back() {
        let mut count = 0;
        for waxed in ["", "waxed_"] {
            for age in AGES {
                for base in BASES {
                    let name = format!("create:{waxed}{age}{base}");
                    let piece = parse(&name).unwrap_or_else(|| panic!("{name}"));
                    assert_eq!(piece.name(), name);
                    count += 1;
                }
            }
        }
        assert_eq!(count, 48);
        assert!(parse("create:copper_shingle").is_none());
        assert!(parse("minecraft:copper_block").is_none());
        assert!(parse("create:oxidized_copper_tile_wall").is_none());
    }

    #[test]
    fn shingles_weather_through_the_four_states_and_stop() {
        let mut piece = parse("create:copper_shingles").unwrap();
        let mut names = vec![piece.name()];
        while let Some(next) = piece.next() {
            piece = next;
            names.push(piece.name());
        }
        assert_eq!(
            names,
            [
                "create:copper_shingles",
                "create:exposed_copper_shingles",
                "create:weathered_copper_shingles",
                "create:oxidized_copper_shingles"
            ]
        );
        assert!(!piece.weathers());
        // The slab and the stairs name their base in the singular.
        assert_eq!(
            parse("create:exposed_copper_tile_slab").unwrap().next().unwrap().name(),
            "create:weathered_copper_tile_slab"
        );
    }

    #[test]
    fn wax_stops_weathering_and_scraping_goes_back_one_step() {
        let exposed = parse("create:exposed_copper_shingle_stairs").unwrap();
        let waxed = exposed.waxed().unwrap();
        assert_eq!(waxed.name(), "create:waxed_exposed_copper_shingle_stairs");
        assert!(!waxed.weathers() && waxed.next().is_none() && waxed.previous().is_none());
        assert!(waxed.waxed().is_none());
        // An axe on a weathered block scrapes it; on a waxed one it takes the wax off; on a bare one nothing.
        assert_eq!(axe_result(exposed).map(|(p, a)| (p.name(), a)), Some(("create:copper_shingle_stairs".into(), AxeAction::Scrape)));
        assert_eq!(
            axe_result(waxed).map(|(p, a)| (p.name(), a)),
            Some(("create:exposed_copper_shingle_stairs".into(), AxeAction::WaxOff))
        );
        assert_eq!(axe_result(parse("create:copper_tiles").unwrap()), None);
        assert_eq!(waxed.properties(), ["facing", "half", "shape", "waterlogged"]);
    }

    #[test]
    fn vanilla_and_palette_blocks_count_as_neighbours_unless_waxed() {
        assert_eq!(neighbour_age("create:weathered_copper_tiles"), Some(2));
        assert_eq!(neighbour_age("create:waxed_weathered_copper_tiles"), None);
        assert_eq!(neighbour_age("minecraft:copper_block"), Some(0));
        assert_eq!(neighbour_age("minecraft:oxidized_copper"), Some(3));
        assert_eq!(neighbour_age("minecraft:exposed_cut_copper_stairs"), Some(1));
        assert_eq!(neighbour_age("minecraft:waxed_copper_block"), None);
        assert_eq!(neighbour_age("minecraft:stone"), None);
        assert_eq!(neighbour_age("minecraft:copper_ore"), None);
    }

    #[test]
    fn the_search_covers_the_manhattan_ball_of_four() {
        assert_eq!(offsets().len(), 128);
        assert!(offsets().iter().all(|o| o.iter().map(|c| c.abs()).sum::<i32>() <= 4));
    }

    #[test]
    fn the_chance_follows_the_neighbours() {
        // The first roll must be under 0.05688889.
        assert!(!steps(1, [], 0.06, 0.0));
        // Alone, an unaffected block steps on a second roll under 0.75, a weathered one on any under 1.
        assert!(steps(0, [], 0.0, 0.74));
        assert!(!steps(0, [], 0.0, 0.76));
        assert!(steps(1, [], 0.0, 0.99));
        // A less weathered neighbour holds it back, whatever the rolls.
        assert!(!steps(2, [1], 0.0, 0.0));
        // Three of the same age: (1/4)^2 = 0.0625; two older ones and one of the same: (3/4)^2 = 0.5625.
        assert!(steps(1, [1, 1, 1], 0.0, 0.06));
        assert!(!steps(1, [1, 1, 1], 0.0, 0.07));
        assert!(steps(1, [2, 2, 1], 0.0, 0.56));
        assert!(!steps(1, [2, 2, 1], 0.0, 0.57));
    }

    #[test]
    fn only_vanilla_axes_are_axes() {
        assert!(is_axe("minecraft:iron_axe"));
        assert!(is_axe("minecraft:netherite_axe"));
        assert!(!is_axe("minecraft:iron_pickaxe"));
        assert!(!is_axe("create:wrench"));
    }
}
