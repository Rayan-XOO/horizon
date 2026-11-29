//! Every block state's baked models, for the states no blockstate file gives a
//! model: those blocks are invisible in the world (a "hole", a block without a
//! texture) though the registry, blockstate file and models all load.
//!
//! model_audit RESOURCES
//!
//! RESOURCES is a prepared root (`--resources`). Prints the number of block
//! states, how many have no model at all, how many bake to zero quads, and one
//! line per such state. Exits nonzero when any state is invisible so a check
//! can gate on it.
extern crate horizon_client_lib as horizon_client;
use horizon_client::{assets::Assets, models, sprites::Sprites};
use horizon_core::{geometry::Direction, position::BlockPos};
use std::{collections::BTreeMap, fs, path::PathBuf};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// `can_occlude` per state id, from `gameplay-facts.json` (states in registry
/// order, as the client reads them): an occluding state culls the face of the
/// neighbour it touches, so its own drawn model has to cover that face.
fn occluding_states(root: &std::path::Path) -> Result<Vec<bool>> {
    let text = fs::read_to_string(root.join("gameplay-facts.json"))?;
    let value: serde_json::Value = serde_json::from_str(&text)?;
    Ok(value["states"]
        .as_array()
        .ok_or("gameplay-facts states")?
        .iter()
        .map(|state| state["can_occlude"].as_bool().unwrap_or(false))
        .collect())
}

/// Directions the model draws a full boundary quad on (a quad with that `cull`
/// face): the sides a neighbour's touching face gets hidden behind.
fn covered_sides(faces: &[models::catalog::BakedFace]) -> [bool; 6] {
    let mut covered = [false; 6];
    for face in faces {
        if let Some(cull) = face.quad.cull {
            covered[cull as usize] = true;
        }
    }
    covered
}

/// The two in-plane axes of a face direction, and the axis it is normal to.
fn face_axes(dir: horizon_assets::model::Direction) -> (usize, usize, usize) {
    use horizon_assets::model::Direction;
    match dir {
        Direction::Down | Direction::Up => (0, 2, 1),
        Direction::North | Direction::South => (0, 1, 2),
        Direction::West | Direction::East => (1, 2, 0),
    }
}

/// Whether a point lies inside the quad projected onto the face plane (its `u`
/// and `v` axes), by the crossing number of its edges. A point on an edge
/// counts as inside: adjacent quads share an edge, and a sample that lands on
/// the seam belongs to both.
fn point_in_quad(p: [f64; 2], q: &[[f32; 3]; 4], u: usize, v: usize) -> bool {
    const EDGE: f64 = 1.0e-4;
    let poly: [[f64; 2]; 4] = std::array::from_fn(|i| [f64::from(q[i][u]), f64::from(q[i][v])]);
    let mut inside = false;
    let mut j = 3;
    for i in 0..4 {
        let (xi, yi) = (poly[i][0], poly[i][1]);
        let (xj, yj) = (poly[j][0], poly[j][1]);
        // On the edge segment: inside (within a hair) counts as covered.
        let (ex, ey) = (xj - xi, yj - yi);
        let len2 = ex * ex + ey * ey;
        if len2 > 0.0 {
            let t = (((p[0] - xi) * ex + (p[1] - yi) * ey) / len2).clamp(0.0, 1.0);
            let (cx, cy) = (xi + t * ex, yi + t * ey);
            if (p[0] - cx).hypot(p[1] - cy) <= EDGE {
                return true;
            }
        }
        if (yi > p[1]) != (yj > p[1])
            && p[0] < (xj - xi) * (p[1] - yi) / (yj - yi) + xi
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Sides of an occluding state's own model that it culls but does not fully
/// cover: a face with a `cull` quad whose projected quads leave part of the
/// unit square uncovered, so the neighbour's hidden face shows a gap there.
fn partially_covered_sides(faces: &[models::catalog::BakedFace]) -> [bool; 6] {
    let mut missing = [false; 6];
    for dir in horizon_assets::model::Direction::ALL {
        let quads: Vec<&[[f32; 3]; 4]> = faces
            .iter()
            .filter(|f| f.quad.cull == Some(dir))
            .map(|f| &f.quad.positions)
            .collect();
        if !quads.is_empty() && !covers_full_face(&quads, dir) {
            missing[dir as usize] = true;
        }
    }
    missing
}

/// Whether the quads culling `dir` cover the whole unit square of that face: a
/// hole when a 9×9 interior sample misses every quad, so a neighbour's hidden
/// face would show a gap.
fn covers_full_face(quads: &[&[[f32; 3]; 4]], dir: horizon_assets::model::Direction) -> bool {
    const SAMPLES: usize = 9;
    let (u, v, _normal) = face_axes(dir);
    for i in 0..SAMPLES {
        for j in 0..SAMPLES {
            let p = [
                (i as f64 + 0.5) / SAMPLES as f64,
                (j as f64 + 0.5) / SAMPLES as f64,
            ];
            if !quads.iter().any(|q| point_in_quad(p, q, u, v)) {
                return false;
            }
        }
    }
    true
}

/// A quad's four positions are in the face plane of `dir` at coordinate
/// `plane`, spanning `u`/`v` from `lo` to `hi`: the geometry a partial model
/// leaves when it does not reach a face's edge.
fn plane_quad(
    dir: horizon_assets::model::Direction,
    plane: f32,
    lo: f32,
    hi: f32,
) -> [[f32; 3]; 4] {
    plane_rect(dir, plane, lo, hi, lo, hi)
}

/// A quad in the face plane of `dir` spanning `u` in `u0..u1` and `v` in
/// `v0..v1`: two of these split a face along one axis.
fn plane_rect(
    dir: horizon_assets::model::Direction,
    plane: f32,
    u0: f32,
    u1: f32,
    v0: f32,
    v1: f32,
) -> [[f32; 3]; 4] {
    let (u, v, normal) = face_axes(dir);
    let p = |a: f32, b: f32| {
        let mut q = [0.0f32; 3];
        q[normal] = plane;
        q[u] = a;
        q[v] = b;
        q
    };
    [p(u0, v0), p(u1, v0), p(u1, v1), p(u0, v1)]
}

/// Proves the coverage check separates a full face from one with a gap.
fn self_test() -> Result<()> {
    use horizon_assets::model::Direction;
    let full = plane_quad(Direction::Up, 1.0, 0.0, 1.0);
    assert!(covers_full_face(&[&full], Direction::Up), "a full face covers");
    let partial = plane_quad(Direction::Up, 1.0, 0.0, 0.75);
    assert!(
        !covers_full_face(&[&partial], Direction::Up),
        "a three-quarter face leaves a gap"
    );
    let left = plane_rect(Direction::Up, 1.0, 0.0, 0.5, 0.0, 1.0);
    let right = plane_rect(Direction::Up, 1.0, 0.5, 1.0, 0.0, 1.0);
    assert!(
        covers_full_face(&[&left, &right], Direction::Up),
        "two halves together cover the face"
    );
    println!("model_audit self-test passed");
    Ok(())
}

fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--self-test") {
        return self_test();
    }
    let root = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("usage: model_audit RESOURCES | --self-test")?,
    );
    let assets = Assets::load(&root)?;
    let registry = assets.registry;
    let mut sprites = Sprites::default();
    let prepared = models::prepare(&root, registry, &mut sprites)?;
    let catalog = &prepared.catalog;

    // Group the invisible states by block name so the output names the block
    // once, then the properties of each state without a model.
    let mut invisible: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut zero_quads: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // States whose baked faces name a sprite the atlas could not load: those
    // faces draw vanilla's magenta/black missing texture (a "block without a
    // texture") even though the model and blockstate files are present.
    let mut missing_sprite: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // An occluding state culls the face of the neighbour on each side it
    // touches (`FaceVisibility` reads the neighbour's `canOcclude`). If its own
    // model does not draw a full boundary quad with that `cull` face, the
    // neighbour's face is hidden and nothing replaces it: a hole in the world.
    // Vanilla's full cubes draw all six; a partial model that still occludes
    // (a chest, a bed) must cover each side it hides.
    let mut hole_side: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let occludes = occluding_states(&root)?;
    let mut total = 0usize;
    for index in 0..registry.len() {
        let id = horizon_world::registry::BlockStateId(index as u32);
        let Some(state) = registry.state(id) else {
            continue;
        };
        total += 1;
        let properties = state
            .properties
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join(",");
        let position = BlockPos::new(0, 0, 0);
        match catalog.collect(id, position) {
            Ok(models) if models.is_empty() => {
                zero_quads
                    .entry(state.name.to_string())
                    .or_default()
                    .push(properties);
            }
            Ok(models) => {
                let quads: usize = models.iter().map(|(_, model)| model.faces.len()).sum();
                if quads == 0 {
                    zero_quads
                        .entry(state.name.to_string())
                        .or_default()
                        .push(properties.clone());
                }
                let broken = models
                    .iter()
                    .flat_map(|(_, model)| &model.faces)
                    .any(|face| {
                        let sprite = &face.quad.material.sprite;
                        sprite == "minecraft:missingno" || !sprites.layers.contains_key(sprite)
                    });
                if broken {
                    missing_sprite
                        .entry(state.name.to_string())
                        .or_default()
                        .push(properties.clone());
                }
                // Only definitions that answer one model cover the state's
                // sides exactly; a positional/weighted pick cannot be audited
                // face by face here (its alternatives are checked on their own).
                // A block whose model bakes no quads is drawn by a block-entity
                // renderer (a chest, a shulker, a skull, a banner, a sign): its
                // empty blockstate model is vanilla, and so is occluding a
                // neighbour's face, so it is not a hole (the block entity covers
                // the block the neighbour looks at).
                if quads > 0
                    && occludes.get(index).copied().unwrap_or(false)
                    && let [(_, model)] = models.as_slice()
                {
                    let covered = covered_sides(&model.faces);
                    let partial = partially_covered_sides(&model.faces);
                    let missing: Vec<&str> = Direction::ALL
                        .iter()
                        .filter(|dir| !covered[**dir as usize] || partial[**dir as usize])
                        .map(|dir| match dir {
                            Direction::Down => "down",
                            Direction::Up => "up",
                            Direction::North => "north",
                            Direction::South => "south",
                            Direction::West => "west",
                            Direction::East => "east",
                        })
                        .collect();
                    if !missing.is_empty() {
                        hole_side
                            .entry(state.name.to_string())
                            .or_default()
                            .push(format!("{properties} [{}]", missing.join(",")));
                    }
                }
            }
            Err(_) => {
                invisible
                    .entry(state.name.to_string())
                    .or_default()
                    .push(properties);
            }
        }
    }

    let hidden: usize = invisible.values().map(Vec::len).sum();
    let empty: usize = zero_quads.values().map(Vec::len).sum();
    let untextured: usize = missing_sprite.values().map(Vec::len).sum();
    let holes: usize = hole_side.values().map(Vec::len).sum();
    println!(
        "{total} block states; {hidden} with no model ({} blocks); {empty} baking to zero quads ({} blocks); {untextured} with a missing sprite ({} blocks); {holes} occluding states hiding a side they draw nothing on ({} blocks)",
        invisible.len(),
        zero_quads.len(),
        missing_sprite.len(),
        hole_side.len()
    );
    for (block, states) in &invisible {
        println!(
            "no-model {block}: {} states [{}, ...]",
            states.len(),
            states[0]
        );
    }
    for (block, states) in &zero_quads {
        println!(
            "zero-quad {block}: {} states [{}, ...]",
            states.len(),
            states[0]
        );
    }
    for (block, states) in &missing_sprite {
        println!(
            "missing-sprite {block}: {} states [{}, ...]",
            states.len(),
            states[0]
        );
    }
    for (block, states) in &hole_side {
        println!(
            "hole-side {block}: {} states [{}, ...]",
            states.len(),
            states[0]
        );
    }
    if hidden > 0 || empty > 0 || untextured > 0 || holes > 0 {
        std::process::exit(1);
    }
    Ok(())
}
