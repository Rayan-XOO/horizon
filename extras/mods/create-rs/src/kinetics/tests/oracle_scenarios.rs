// Parity with Create 6.0.10 on the oracle's kinetic scenarios (`oracle/scenarios.tsv`).
//
// `oracle/run.py` builds each scenario in Create, step by step, and writes what Create computed for every block it
// names into `oracle/results/scenarios.tsv`: its speed and its network (which one, its stress and capacity),
// or that the block isn't there. This test builds the same blocks, maps their states to the rules' kinds
// (`create_kinetics::state::kind`) and solves them as the game would: a block the solver breaks is taken away, the
// network solved again, and it stays away in later steps. Every row must match.
use std::collections::{BTreeMap, BTreeSet};

use create_kinetics::rules::sequenced_gearshift::{Instruction, Modifier, Op};
use create_kinetics::state::Entity;
use create_kinetics::stress::StressValues;
use create_kinetics::{Ends, Joint, Kind, Node, Pos, Solution, solve, state};

const SCENARIOS: &str = include_str!("../../../../oracle/scenarios.tsv");
const RESULTS: &str = include_str!("../../../../oracle/results/scenarios.tsv");

/// A block as a scenario places it: `create:creative_motor[facing=east]{ScrollValue:16}`.
#[derive(Clone, Debug)]
struct Placed {
    id: String,
    properties: Vec<(String, String)>,
    /// Its block entity's data as the scenario gives it, without the braces.
    nbt: String,
}

impl Placed {
    fn parse(text: &str) -> Self {
        let (state, nbt) = text.split_once('{').unwrap_or((text, ""));
        let (id, properties) = state.split_once('[').unwrap_or((state, ""));
        let properties = properties
            .trim_end_matches(']')
            .split(',')
            .filter(|pair| !pair.is_empty())
            .map(|pair| {
                let (key, value) = pair.split_once('=').expect("key=value");
                (key.to_owned(), value.to_owned())
            })
            .collect();
        Placed {
            id: id.to_owned(),
            properties,
            nbt: nbt.strip_suffix('}').unwrap_or(nbt).to_owned(),
        }
    }

    /// The value of the first tag `key` in the block entity's data, quotes taken off: the
    /// scenarios' data is flat, or a list of one compound.
    fn tag(&self, key: &str) -> Option<&str> {
        let at = self
            .nbt
            .match_indices(&format!("{key}:"))
            .map(|(at, _)| at)
            .find(|at| *at == 0 || self.nbt[..*at].ends_with([',', '{', '[']))?;
        let value = &self.nbt[at + key.len() + 1..];
        let end = value.find([',', '}', ']']).unwrap_or(value.len());
        Some(value[..end].trim_matches('"'))
    }

    fn number(&self, key: &str) -> Option<i32> {
        self.tag(key).map(|value| {
            value
                .parse()
                .unwrap_or_else(|_| panic!("{key} isn't a number"))
        })
    }

    /// The running instruction's speed modifier: the scenarios run at most the first of a one-line
    /// program (`InstructionIndex:0`), or none (idle, `-1` or no index).
    fn sequence_modifier(&self) -> i32 {
        if self.number("InstructionIndex").unwrap_or(-1) < 0 {
            return 0;
        }
        let op = self.tag("Type").and_then(Op::from_name).expect("a Type");
        let modifier = self
            .tag("Modifier")
            .and_then(Modifier::from_name)
            .expect("a Modifier");
        Instruction {
            op,
            modifier,
            value: self.number("Value").unwrap_or(1),
        }
        .speed_modifier()
    }

    fn node(&self) -> Node {
        let entity = Entity {
            target: self.number("ScrollValue").unwrap_or(0),
            signal: self.number("Signal").map_or(0, |signal| signal as u8),
            sequence_modifier: self.sequence_modifier(),
        };
        let property = |name: &str| {
            self.properties
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.as_str())
        };
        state::node(&self.id, property, &entity, &StressValues::default()).unwrap_or_else(|| {
            panic!(
                "{} {:?} is no kind the rules know",
                self.id, self.properties
            )
        })
    }
}

/// One scenario: its steps, each a list of placements in order.
type Steps = Vec<Vec<(Pos, Placed)>>;

fn scenarios() -> BTreeMap<String, Steps> {
    let mut found: BTreeMap<String, Steps> = BTreeMap::new();
    for line in SCENARIOS.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let cells: Vec<&str> = line.split('\t').collect();
        let step: usize = cells[1].parse().unwrap();
        let steps = found.entry(cells[0].to_owned()).or_default();
        steps.resize_with(steps.len().max(step + 1), Vec::new);
        let pos = [2, 3, 4].map(|i| cells[i].parse::<i32>().unwrap());
        steps[step].push((pos, Placed::parse(cells[5])));
    }
    found
}

/// One row of the oracle's results.
#[derive(Debug)]
struct Row {
    scenario: String,
    step: usize,
    pos: Pos,
    /// `None` where the block isn't there.
    seen: Option<Seen>,
}

#[derive(Debug)]
struct Seen {
    block: String,
    speed: f32,
    /// `None` where Create has the block in no network (nothing drives it).
    network: Option<SeenNetwork>,
}

#[derive(Debug)]
struct SeenNetwork {
    label: String,
    stress: f32,
    capacity: f32,
}

fn results() -> Vec<Row> {
    RESULTS
        .lines()
        .skip(1)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let cells: Vec<&str> = line.split('\t').collect();
            let float = |i: usize| cells[i].parse::<f32>().unwrap();
            let seen = (cells[5] != "-").then(|| Seen {
                block: cells[5].to_owned(),
                speed: float(6),
                network: (cells[7] != "-").then(|| SeenNetwork {
                    label: cells[7].to_owned(),
                    stress: float(8),
                    capacity: float(9),
                }),
            });
            Row {
                scenario: cells[0].to_owned(),
                step: cells[1].parse().unwrap(),
                pos: [2, 3, 4].map(|i| cells[i].parse::<i32>().unwrap()),
                seen,
            }
        })
        .collect()
}

/// The world solved as the game's table of networks solves it (`create_kinetics::Networks`): the block that
/// `changed` breaks when its network jams, and the world is solved again until nothing breaks, each broken block
/// taken away.
fn settle(world: &mut BTreeMap<Pos, Placed>, changed: &[Pos]) -> Solution {
    loop {
        let nodes = world
            .iter()
            .map(|(pos, placed)| (*pos, placed.node()))
            .collect();
        let mut solution = solve(&nodes);
        solution.break_changed(changed);
        if solution.breaks.is_empty() {
            return solution;
        }
        solution.breaks.iter().copied().for_each(|pos| {
            world.remove(&pos);
        });
    }
}

/// The world of one scenario after each of its steps. The oracle places blocks a few ticks apart, and the glue
/// solves in every tick something changed, so the world settles after each placement.
fn replay(steps: &Steps) -> Vec<(BTreeMap<Pos, Placed>, Solution)> {
    let mut world: BTreeMap<Pos, Placed> = BTreeMap::new();
    let mut after = Vec::new();
    for step in steps {
        let mut solution = settle(&mut world, &[]);
        for (pos, placed) in step {
            if placed.id == "minecraft:air" {
                world.remove(pos);
            } else if placed.id.starts_with("create:") {
                world.insert(*pos, placed.clone());
            } else {
                continue;
            }
            solution = settle(&mut world, &[*pos]);
        }
        after.push((world.clone(), solution));
    }
    after
}

/// Whether the block's own speed is a convention rather than something Create and the rules must agree on: a
/// gearbox or a powered gearshift has ends that turn different ways. Create keeps the speed of the end the
/// rotation came in by, the rules that of the block's positive ends (`create_kinetics::face_sign`); the speeds
/// of the blocks around it are compared as any other.
fn own_speed_is_a_convention(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Gearbox(_)
            | Kind::Shafts(Ends {
                joint: Joint::Reversing,
                ..
            })
    )
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-3 * a.abs().max(b.abs()).max(1.0)
}

/// Every mismatch between Create and the rules, one line each.
fn mismatches() -> Vec<String> {
    let scenarios = scenarios();
    let replays: BTreeMap<&String, _> = scenarios
        .iter()
        .map(|(name, steps)| (name, replay(steps)))
        .collect();
    let mut found = Vec::new();
    // Create's network labels against the rules' network indices, per scenario and step: they must pair up one
    // to one.
    let mut pairs: BTreeMap<(String, usize), BTreeSet<(String, usize)>> = BTreeMap::new();
    for row in results() {
        let (world, solution) = &replays[&row.scenario][row.step];
        let at = format!("{} step {} at {:?}", row.scenario, row.step, row.pos);
        let ours = world.get(&row.pos);
        let (seen, placed) = match (&row.seen, ours) {
            (None, None) => continue,
            (Some(seen), Some(placed)) => (seen, placed),
            (seen, _) => {
                let say = |there: bool| if there { "there" } else { "gone" };
                found.push(format!(
                    "{at}: Create has the block {}, the rules {}",
                    say(seen.is_some()),
                    say(ours.is_some())
                ));
                continue;
            }
        };
        if seen.block != placed.id {
            found.push(format!(
                "{at}: Create has {}, the rules {}",
                seen.block, placed.id
            ));
        }
        let speed = solution.theoretical[&row.pos];
        let same = if own_speed_is_a_convention(placed.node().kind) {
            close(speed.abs(), seen.speed.abs())
        } else {
            close(speed, seen.speed)
        };
        if !same {
            found.push(format!(
                "{at}: speed {} in Create, {speed} in the rules",
                seen.speed
            ));
        }
        let index = solution.network_of[&row.pos];
        let network = &solution.networks[index];
        match &seen.network {
            None => {
                if network.capacity != 0.0 || speed != 0.0 {
                    found.push(format!(
                        "{at}: in no network in Create, driven in the rules ({network:?})"
                    ));
                }
            }
            Some(net) => {
                if !close(network.stress, net.stress) || !close(network.capacity, net.capacity) {
                    found.push(format!(
                        "{at}: stress/capacity {}/{} in Create, {}/{} in the rules",
                        net.stress, net.capacity, network.stress, network.capacity
                    ));
                }
                if network.overstressed != (net.stress > net.capacity) {
                    found.push(format!("{at}: overstress differs"));
                }
                pairs
                    .entry((row.scenario.clone(), row.step))
                    .or_default()
                    .insert((net.label.clone(), index));
            }
        }
    }
    for ((scenario, step), pairs) in pairs {
        let labels: BTreeSet<_> = pairs.iter().map(|(label, _)| label).collect();
        let indices: BTreeSet<_> = pairs.iter().map(|(_, index)| index).collect();
        if labels.len() != pairs.len() || indices.len() != pairs.len() {
            found.push(format!(
                "{scenario} step {step}: the networks split differently (Create's label, the rules' index): {pairs:?}"
            ));
        }
    }
    found
}

#[test]
fn every_scenario_was_run_by_the_oracle() {
    let ran: BTreeSet<(String, usize)> = results()
        .into_iter()
        .map(|row| (row.scenario, row.step))
        .collect();
    for (name, steps) in scenarios() {
        for step in 0..steps.len() {
            assert!(
                ran.contains(&(name.clone(), step)),
                "{name} step {step} has no results: run oracle/run.py"
            );
        }
    }
}

#[test]
fn the_rules_match_create_on_every_scenario() {
    let found = mismatches();
    assert!(
        found.is_empty(),
        "{} mismatches:\n{}",
        found.len(),
        found.join("\n")
    );
}
