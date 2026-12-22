// Create's default stress values (`oracle/results/stress.tsv`, read by `oracle/run.py` out of the server config
// Create writes) against the rules' table (`create_kinetics::stress`): the same blocks, the same values.
use std::collections::BTreeMap;

use create_kinetics::stress::{DEFAULT_CAPACITIES, DEFAULT_IMPACTS, StressValues};

const RESULTS: &str = include_str!("../../../../oracle/results/stress.tsv");

fn create(kind: &str) -> BTreeMap<String, f64> {
    RESULTS
        .lines()
        .skip(1)
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('\t').collect();
            (cells[0] == kind).then(|| (cells[1].to_owned(), cells[2].parse().unwrap()))
        })
        .collect()
}

fn ours(table: &[(&str, f64)]) -> BTreeMap<String, f64> {
    table
        .iter()
        .map(|(block, value)| (format!("create:{block}"), *value))
        .collect()
}

#[test]
fn the_default_impacts_are_creates() {
    assert_eq!(ours(DEFAULT_IMPACTS), create("impact"));
}

#[test]
fn the_default_capacities_are_creates() {
    assert_eq!(ours(DEFAULT_CAPACITIES), create("capacity"));
}

#[test]
fn every_block_reads_its_value() {
    let values = StressValues::default();
    for (block, value) in create("impact") {
        assert_eq!(values.impact(&block), value as f32, "{block}");
    }
    for (block, value) in create("capacity") {
        assert_eq!(values.capacity(&block), value as f32, "{block}");
    }
}
