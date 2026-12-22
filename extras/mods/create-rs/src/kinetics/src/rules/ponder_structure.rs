//! A Ponder scene's structure (`assets/create/ponder/<path>.nbt`, `PonderLevel`'s schematic) as the scene player
//! needs it, read from Create's own file at run time: the blocks and their states, the kinetic blocks' saved speeds,
//! and the block entity data the scene's renderers read (the Mechanical Arms' points, the Fluid Tanks, the Display
//! Boards, the Train Stations). Then the storyboard's `modifyBlock` instructions resolved against those blocks.
//!
//! The glue gunzips the file and parses the NBT (`schematic_nbt::read`); the block state files the cycling of a
//! property needs come in through a callback.

use std::collections::BTreeMap;

use crate::Pos;
use crate::rules::ponder_fluid::Saved as SavedTank;
use crate::rules::schematic_nbt::Nbt;

pub type Properties = BTreeMap<String, String>;
pub type State = (String, Properties);

/// The parts of a scene's structure file the scene player reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Structure {
    pub size: Pos,
    pub palette: Vec<State>,
    /// Every block but air, with its index in `palette`.
    pub blocks: Vec<(Pos, usize)>,
    /// The kinetic blocks saved turning (`Speed`), in rpm.
    pub speeds: Vec<(Pos, f32)>,
    /// Each Mechanical Arm's interaction points (`InteractionPoints`, saved relative to the arm): the arm, then
    /// (type, mode, absolute position) of each.
    pub arms: Vec<(Pos, Vec<(String, String, Pos)>)>,
    /// The Fluid Tank blocks (`FluidTankBlockEntity.write`).
    pub tanks: Vec<SavedTank>,
    /// Each Display Board's controller and the board's size (`FlapDisplayBlockEntity.write`).
    pub boards: Vec<(Pos, i32, i32)>,
    /// Each Train Station, where its target track is from it, and whether it points the positive way along it
    /// (`TrackTargetingBehaviour.write`).
    pub stations: Vec<(Pos, Pos, bool)>,
}

const TANKS: [&str; 2] = ["create:fluid_tank", "create:creative_fluid_tank"];

/// A position saved as a list of ints, an int array, or `NbtUtils.writeBlockPos`'s `{X, Y, Z}` compound.
fn pos_of(tag: &Nbt) -> Option<Pos> {
    match tag {
        Nbt::List(items) => Some([items.first()?.as_int()?, items.get(1)?.as_int()?, items.get(2)?.as_int()?]),
        Nbt::IntArray(values) => Some([*values.first()?, *values.get(1)?, *values.get(2)?]),
        Nbt::Compound(_) => Some([tag.get("X")?.as_int()?, tag.get("Y")?.as_int()?, tag.get("Z")?.as_int()?]),
        _ => None,
    }
}

fn truthy(tag: Option<&Nbt>) -> bool {
    tag.and_then(Nbt::as_f64).is_some_and(|v| v != 0.0)
}

fn add(a: Pos, b: Pos) -> Pos {
    std::array::from_fn(|axis| a[axis] + b[axis])
}

impl Structure {
    /// `StructureTemplate.load`'s root tag, as the scene player reads it. None when the file is not a structure.
    pub fn read(root: &Nbt) -> Option<Self> {
        let size = pos_of(root.get("size")?)?;
        let palette: Vec<State> = root
            .get("palette")?
            .as_list()?
            .iter()
            .map(|entry| {
                let name = entry.get("Name")?.as_str()?.to_owned();
                let props = match entry.get("Properties") {
                    Some(Nbt::Compound(map)) => {
                        map.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned()))).collect()
                    }
                    _ => Properties::new(),
                };
                Some((name, props))
            })
            .collect::<Option<_>>()?;
        // (pos, state, nbt) of every saved block, air included.
        let saved: Vec<(Pos, usize, Option<&Nbt>)> = root
            .get("blocks")
            .and_then(Nbt::as_list)
            .unwrap_or(&[])
            .iter()
            .map(|entry| {
                let state = usize::try_from(entry.get("state")?.as_int()?).ok().filter(|s| *s < palette.len())?;
                Some((pos_of(entry.get("pos")?)?, state, entry.get("nbt")))
            })
            .collect::<Option<_>>()?;
        let names: Vec<&str> = palette.iter().map(|(name, _)| name.as_str()).collect();
        let name = |state: usize| names[state];
        let mut structure = Structure { size, ..Structure::default() };
        structure.blocks =
            saved.iter().filter(|(_, state, _)| name(*state) != "minecraft:air").map(|&(pos, state, _)| (pos, state)).collect();
        structure.speeds = saved
            .iter()
            .filter_map(|&(pos, _, nbt)| {
                let speed = nbt?.get("Speed")?.as_f64()? as f32;
                (speed != 0.0).then_some((pos, speed))
            })
            .collect();
        structure.arms = saved
            .iter()
            .filter_map(|&(at, _, nbt)| {
                let points = nbt?.get("InteractionPoints")?.as_list()?;
                (!points.is_empty()).then_some(())?;
                let points = points
                    .iter()
                    .filter_map(|point| {
                        let ty = point.get("Type")?.as_str()?.to_owned();
                        let mode = point.get("Mode").and_then(Nbt::as_str).unwrap_or("DEPOSIT").to_owned();
                        Some((ty, mode, add(at, pos_of(point.get("Pos")?)?)))
                    })
                    .collect();
                Some((at, points))
            })
            .collect();
        structure.tanks = tanks(&saved, &name);
        structure.boards = saved
            .iter()
            .filter_map(|&(pos, state, nbt)| {
                let nbt = nbt?;
                (name(state) == "create:display_board" && truthy(nbt.get("Controller"))).then_some(())?;
                let size = |key| nbt.get(key).and_then(Nbt::as_int).unwrap_or(1);
                Some((pos, size("XSize"), size("YSize")))
            })
            .collect();
        structure.stations = saved
            .iter()
            .filter_map(|&(pos, state, nbt)| {
                let nbt = nbt?;
                (name(state) == "create:track_station").then_some(())?;
                Some((pos, pos_of(nbt.get("TargetTrack")?)?, truthy(nbt.get("TargetDirection"))))
            })
            .collect();
        structure.palette = palette.clone();
        Some(structure)
    }
}

/// Each Fluid Tank block with saved data: the controller's `Size`, `Height`, `Window` and `TankContent`, and for the
/// other blocks its `Controller`, made relative to the scene through `LastKnownPos`. A block that isn't the controller
/// takes the controller's size and content.
fn tanks<'a>(saved: &[(Pos, usize, Option<&'a Nbt>)], name: &dyn Fn(usize) -> &'a str) -> Vec<SavedTank> {
    let mut rows: Vec<SavedTank> = Vec::new();
    for &(pos, state, nbt) in saved {
        let Some(data) = nbt.filter(|_| TANKS.contains(&name(state))) else {
            continue;
        };
        let controller = match (data.get("Controller").and_then(pos_of), data.get("LastKnownPos").and_then(pos_of)) {
            (Some(controller), Some(known)) => std::array::from_fn(|axis| pos[axis] + controller[axis] - known[axis]),
            _ => pos,
        };
        let content = data.get("TankContent");
        let read = |a: &str, b: &str| content.and_then(|c| c.get(a).or_else(|| c.get(b)));
        let fluid = read("FluidName", "id").and_then(Nbt::as_str).unwrap_or("minecraft:empty");
        let int = |key| data.get(key).and_then(Nbt::as_int).unwrap_or(0);
        let row = SavedTank {
            pos,
            controller,
            width: int("Size"),
            height: int("Height"),
            window: data.get("Window").and_then(Nbt::as_int).unwrap_or(1) != 0,
            fluid: if fluid == "minecraft:empty" { String::new() } else { fluid.to_owned() },
            amount: read("Amount", "amount").and_then(Nbt::as_int).unwrap_or(0),
        };
        // A block saved twice keeps its first place and its last data, as a map by position does.
        match rows.iter_mut().find(|known| known.pos == pos) {
            Some(known) => *known = row,
            None => rows.push(row),
        }
    }
    let heads = rows.clone();
    for row in &mut rows {
        if row.width == 0
            && let Some(head) = heads.iter().find(|head| head.pos == row.controller)
        {
            row.width = head.width;
            row.height = head.height;
            row.window = head.window;
            row.fluid.clone_from(&head.fluid);
            row.amount = head.amount;
        }
    }
    rows
}

/// A property value a `modifyBlock` instruction sets: a value, or one it takes from the block's old state
/// (`s.getValue(P)`, turned round, or offset).
#[derive(Clone, Debug, PartialEq)]
pub enum Spec {
    Value(String),
    From { key: String, opposite: bool, add: i32 },
}

/// The storyboard's instructions that change a block, in the order they run.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// `modifyBlock(pos, s -> ...)`: a new block (or the same one), with properties set from values or the old state.
    Update { positions: Vec<Pos>, id: Option<String>, props: Vec<(String, Spec)> },
    /// `cycleBlockProperty` and `modifyBlock(pos, s -> s.setValue(P, v))`: a property cycled (None) or set.
    Properties { positions: Vec<Pos>, props: Vec<(String, Option<String>)> },
    /// `setBlock`: what the blocks are from now on.
    Block { positions: Vec<Pos>, state: State },
    /// The blocks back to the structure's.
    Restore { positions: Vec<Pos> },
}

fn opposite(face: &str) -> &str {
    match face {
        "north" => "south",
        "south" => "north",
        "east" => "west",
        "west" => "east",
        "up" => "down",
        "down" => "up",
        other => other,
    }
}

/// The values a property cycles through: an axis and a redstone power always have theirs, otherwise those the block
/// state file names in the order it names them (`declared`), and failing that four facings or a boolean.
pub fn values(key: &str, declared: Option<Vec<String>>) -> Vec<String> {
    match key {
        "axis" => ["x", "y", "z"].map(str::to_owned).to_vec(),
        "power" => (0..16).map(|v| v.to_string()).collect(),
        _ => match declared {
            Some(seen) if !seen.is_empty() => seen,
            _ if key.ends_with("facing") => ["north", "east", "south", "west"].map(str::to_owned).to_vec(),
            _ => ["false", "true"].map(str::to_owned).to_vec(),
        },
    }
}

/// Every value of `key` a block state file's `variants` keys name, in order and once each.
pub fn declared_values<'a>(variant_keys: impl IntoIterator<Item = &'a str>, key: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for spec in variant_keys {
        for item in spec.split(',') {
            let (name, value) = item.split_once('=').unwrap_or((item, ""));
            if name == key && !seen.iter().any(|known| known == value) {
                seen.push(value.to_owned());
            }
        }
    }
    seen
}

/// What each change does to the structure's blocks: `Update` and `Properties` resolved against the state each block
/// has at that point, as `Block` changes grouped by the state they set (a block that stays as it was is left out).
/// `values(id, key)` is the cycle of a property ([`values`]). `Block` and `Restore` are passed on as they are.
pub fn expand(blocks: &[(Pos, State)], changes: Vec<Change>, values: &dyn Fn(&str, &str) -> Vec<String>) -> Vec<Vec<Change>> {
    let original: BTreeMap<Pos, &State> = blocks.iter().map(|(pos, state)| (*pos, state)).collect();
    let mut changed: BTreeMap<Pos, State> = BTreeMap::new();
    let mut out = Vec::new();
    for change in changes {
        let current = |changed: &BTreeMap<Pos, State>, pos: &Pos| changed.get(pos).or(original.get(pos).copied()).cloned();
        match change {
            Change::Update { positions, id, props } => {
                let mut groups: Vec<(State, Vec<Pos>)> = Vec::new();
                for pos in positions {
                    let Some((old_id, old_props)) = current(&changed, &pos) else { continue };
                    let new_id = id.clone().unwrap_or_else(|| old_id.clone());
                    let mut next = if new_id == old_id { old_props.clone() } else { Properties::new() };
                    for (key, spec) in &props {
                        let value = match spec {
                            Spec::Value(value) => Some(value.clone()),
                            Spec::From { key: from, opposite: turn, add } => old_props.get(from).and_then(|value| {
                                if *turn {
                                    Some(opposite(value).to_owned())
                                } else if *add != 0 {
                                    value.parse::<i32>().ok().map(|n| (n + add).to_string())
                                } else {
                                    Some(value.clone())
                                }
                            }),
                        };
                        if let Some(value) = value {
                            next.insert(key.clone(), value);
                        }
                    }
                    let state = (new_id, next);
                    if state == (old_id, old_props) {
                        continue;
                    }
                    changed.insert(pos, state.clone());
                    group(&mut groups, state, pos);
                }
                out.push(blocks_of(groups));
            }
            Change::Properties { positions, props } => {
                let mut groups: Vec<(State, Vec<Pos>)> = Vec::new();
                for pos in positions {
                    let Some(state) = current(&changed, &pos) else { continue };
                    let (id, mut next) = state.clone();
                    for (key, value) in &props {
                        let value = match value {
                            Some(value) => value.clone(),
                            None => {
                                let cycle = values(&id, key);
                                match next.get(key) {
                                    Some(now) if cycle.contains(now) => {
                                        let at = cycle.iter().position(|v| v == now).unwrap_or(0);
                                        cycle[(at + 1) % cycle.len()].clone()
                                    }
                                    Some(_) => continue,
                                    None if cycle.len() < 2 => continue,
                                    None => cycle[1].clone(),
                                }
                            }
                        };
                        next.insert(key.clone(), value);
                    }
                    let next = (id, next);
                    if next == state {
                        continue;
                    }
                    changed.insert(pos, next.clone());
                    group(&mut groups, next, pos);
                }
                out.push(blocks_of(groups));
            }
            Change::Block { positions, state } => {
                for &pos in &positions {
                    changed.insert(pos, state.clone());
                }
                out.push(vec![Change::Block { positions, state }]);
            }
            Change::Restore { positions } => {
                for pos in &positions {
                    changed.remove(pos);
                }
                out.push(vec![Change::Restore { positions }]);
            }
        }
    }
    out
}

fn group(groups: &mut Vec<(State, Vec<Pos>)>, state: State, pos: Pos) {
    match groups.iter_mut().find(|(known, _)| *known == state) {
        Some((_, positions)) => positions.push(pos),
        None => groups.push((state, vec![pos])),
    }
}

fn blocks_of(groups: Vec<(State, Vec<Pos>)>) -> Vec<Change> {
    groups.into_iter().map(|(state, positions)| Change::Block { positions, state }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compound(entries: &[(&str, Nbt)]) -> Nbt {
        Nbt::Compound(entries.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect())
    }

    fn state(name: &str, props: &[(&str, &str)]) -> Nbt {
        let props = compound(&props.iter().map(|(k, v)| (*k, Nbt::string(v))).collect::<Vec<_>>());
        compound(&[("Name", Nbt::string(name)), ("Properties", props)])
    }

    fn block(pos: Pos, state: i32, nbt: Option<Nbt>) -> Nbt {
        let mut entries = vec![("pos", Nbt::ints(&pos)), ("state", Nbt::Int(state))];
        if let Some(nbt) = nbt {
            entries.push(("nbt", nbt));
        }
        compound(&entries)
    }

    fn xyz(pos: Pos) -> Nbt {
        compound(&[("X", Nbt::Int(pos[0])), ("Y", Nbt::Int(pos[1])), ("Z", Nbt::Int(pos[2]))])
    }

    fn root(palette: Vec<Nbt>, blocks: Vec<Nbt>) -> Nbt {
        compound(&[("size", Nbt::ints(&[5, 4, 5])), ("palette", Nbt::List(palette)), ("blocks", Nbt::List(blocks))])
    }

    fn props(pairs: &[(&str, &str)]) -> Properties {
        pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
    }

    #[test]
    fn air_is_left_out_and_a_saved_speed_is_kept() {
        let structure = Structure::read(&root(
            vec![state("minecraft:air", &[]), state("create:shaft", &[("axis", "x")])],
            vec![
                block([0, 0, 0], 0, None),
                block([1, 0, 0], 1, Some(compound(&[("Speed", Nbt::Float(16.0))]))),
                block([2, 0, 0], 1, Some(compound(&[("Speed", Nbt::Float(0.0))]))),
            ],
        ))
        .unwrap();
        assert_eq!(structure.size, [5, 4, 5]);
        assert_eq!(structure.palette[1], ("create:shaft".to_owned(), props(&[("axis", "x")])));
        assert_eq!(structure.blocks, vec![([1, 0, 0], 1), ([2, 0, 0], 1)]);
        assert_eq!(structure.speeds, vec![([1, 0, 0], 16.0)]);
    }

    #[test]
    fn an_arms_points_are_made_absolute_and_take_deposit_by_default() {
        let points = Nbt::List(vec![
            compound(&[("Type", Nbt::string("create:depot")), ("Pos", xyz([-2, 0, 0]))]),
            compound(&[("Type", Nbt::string("create:belt")), ("Mode", Nbt::string("TAKE")), ("Pos", Nbt::IntArray(vec![0, 0, 2]))]),
        ]);
        let structure = Structure::read(&root(
            vec![state("create:mechanical_arm", &[])],
            vec![block([3, 1, 2], 0, Some(compound(&[("InteractionPoints", points)])))],
        ))
        .unwrap();
        assert_eq!(
            structure.arms,
            vec![(
                [3, 1, 2],
                vec![
                    ("create:depot".to_owned(), "DEPOSIT".to_owned(), [1, 1, 2]),
                    ("create:belt".to_owned(), "TAKE".to_owned(), [3, 1, 4])
                ]
            )]
        );
    }

    #[test]
    fn a_tank_block_takes_its_controllers_size_and_fluid() {
        let head = compound(&[
            ("Size", Nbt::Int(2)),
            ("Height", Nbt::Int(3)),
            ("Window", Nbt::Byte(0)),
            ("TankContent", compound(&[("id", Nbt::string("minecraft:water")), ("amount", Nbt::Int(8000))])),
        ]);
        // The other block's controller was saved where the tank stood when it was built (`LastKnownPos`).
        let other = compound(&[("Controller", xyz([11, 10, 10])), ("LastKnownPos", xyz([10, 11, 10]))]);
        let structure = Structure::read(&root(
            vec![state("create:fluid_tank", &[])],
            vec![block([2, 1, 2], 0, Some(head)), block([1, 2, 2], 0, Some(other))],
        ))
        .unwrap();
        let tank = |pos, controller| SavedTank {
            pos,
            controller,
            width: 2,
            height: 3,
            window: false,
            fluid: "minecraft:water".to_owned(),
            amount: 8000,
        };
        assert_eq!(structure.tanks, vec![tank([2, 1, 2], [2, 1, 2]), tank([1, 2, 2], [2, 1, 2])]);
    }

    #[test]
    fn a_board_is_its_controller_and_a_station_its_target() {
        let structure = Structure::read(&root(
            vec![state("create:display_board", &[]), state("create:track_station", &[])],
            vec![
                block([1, 1, 1], 0, Some(compound(&[("Controller", Nbt::Byte(1)), ("XSize", Nbt::Int(3))]))),
                block([2, 1, 1], 0, Some(compound(&[("Controller", Nbt::Byte(0))]))),
                block([4, 1, 1], 1, Some(compound(&[("TargetTrack", xyz([0, 0, -1])), ("TargetDirection", Nbt::Byte(1))]))),
            ],
        ))
        .unwrap();
        assert_eq!(structure.boards, vec![([1, 1, 1], 3, 1)]);
        assert_eq!(structure.stations, vec![([4, 1, 1], [0, 0, -1], true)]);
    }

    fn block_state(id: &str, pairs: &[(&str, &str)]) -> State {
        (id.to_owned(), props(pairs))
    }

    fn no_file(_: &str, key: &str) -> Vec<String> {
        values(key, None)
    }

    #[test]
    fn a_cycled_property_takes_the_next_value_and_a_missing_one_the_second() {
        let blocks = [
            ([0, 0, 0], block_state("create:gearshift", &[("powered", "false")])),
            ([1, 0, 0], block_state("create:shaft", &[])),
        ];
        let cycle = Change::Properties { positions: vec![[0, 0, 0], [1, 0, 0], [9, 9, 9]], props: vec![("powered".into(), None)] };
        let out = expand(&blocks, vec![cycle.clone(), cycle], &no_file);
        // The shaft had no `powered`: it takes the second value, `true`, as a state of its own.
        assert_eq!(
            out[0],
            vec![
                Change::Block { positions: vec![[0, 0, 0]], state: block_state("create:gearshift", &[("powered", "true")]) },
                Change::Block { positions: vec![[1, 0, 0]], state: block_state("create:shaft", &[("powered", "true")]) },
            ]
        );
        assert_eq!(out[1][0], Change::Block { positions: vec![[0, 0, 0]], state: block_state("create:gearshift", &[("powered", "false")]) });
    }

    #[test]
    fn an_update_reads_the_old_state_and_a_new_block_starts_bare() {
        let blocks = [([0, 0, 0], block_state("create:sail_frame", &[("facing", "up"), ("level", "2")]))];
        let update = |id: Option<&str>, spec| Change::Update {
            positions: vec![[0, 0, 0]],
            id: id.map(str::to_owned),
            props: vec![("facing".into(), spec)],
        };
        let turned = Spec::From { key: "facing".into(), opposite: true, add: 0 };
        let out = expand(&blocks, vec![update(Some("create:white_sail"), turned)], &no_file);
        assert_eq!(out[0], vec![Change::Block { positions: vec![[0, 0, 0]], state: block_state("create:white_sail", &[("facing", "down")]) }]);
        let more = Change::Update {
            positions: vec![[0, 0, 0]],
            id: None,
            props: vec![("level".into(), Spec::From { key: "level".into(), opposite: false, add: 1 })],
        };
        let out = expand(&blocks, vec![more], &no_file);
        assert_eq!(out[0], vec![Change::Block { positions: vec![[0, 0, 0]], state: block_state("create:sail_frame", &[("facing", "up"), ("level", "3")]) }]);
    }

    #[test]
    fn a_set_block_is_what_later_changes_read_until_restored() {
        let blocks = [([0, 0, 0], block_state("create:shaft", &[("axis", "x")]))];
        let set = Change::Block { positions: vec![[0, 0, 0]], state: block_state("create:cogwheel", &[("axis", "y")]) };
        let cycle = Change::Properties { positions: vec![[0, 0, 0]], props: vec![("axis".into(), None)] };
        let out = expand(
            &blocks,
            vec![set, cycle.clone(), Change::Restore { positions: vec![[0, 0, 0]] }, cycle],
            &no_file,
        );
        assert_eq!(out[1], vec![Change::Block { positions: vec![[0, 0, 0]], state: block_state("create:cogwheel", &[("axis", "z")]) }]);
        assert_eq!(out[3], vec![Change::Block { positions: vec![[0, 0, 0]], state: block_state("create:shaft", &[("axis", "y")]) }]);
    }

    #[test]
    fn a_cycle_follows_the_block_state_file() {
        let keys = ["facing=down,powered=false", "facing=up,powered=false", "facing=down,powered=true"];
        assert_eq!(declared_values(keys, "facing"), vec!["down", "up"]);
        assert_eq!(values("facing", Some(Vec::new())), vec!["north", "east", "south", "west"]);
        assert_eq!(values("axis", Some(vec!["y".into()])), vec!["x", "y", "z"]);
        assert_eq!(values("power", None).len(), 16);
    }
}
