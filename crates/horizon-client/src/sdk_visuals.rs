use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;

const LAYERS_PER_ENTITY: usize = 64;
const POSES_PER_ENTITY: usize = 64;

thread_local! {
    static SCALES: RefCell<BTreeMap<u32, f32>> = RefCell::new(BTreeMap::new());
    static TINTS: RefCell<BTreeMap<u32, u32>> = RefCell::new(BTreeMap::new());
    static LAYERS: RefCell<BTreeMap<u32, Vec<LayerSpec>>> = RefCell::new(BTreeMap::new());
    static PART_POSES: RefCell<BTreeMap<u32, BTreeMap<String, [f32; 9]>>> = RefCell::new(BTreeMap::new());
}

/// One frame's render-only scale for an entity, over the entity's own model scale.
pub fn set(entity_id: u32, scale: f32) {
    SCALES.with(|s| {
        s.borrow_mut().insert(entity_id, scale);
    });
}

/// The scale asked for `entity_id`, or 1 when no mod asked.
pub fn scale(entity_id: u32) -> f32 {
    SCALES.with(|s| s.borrow().get(&entity_id).copied().unwrap_or(1.0))
}

/// One frame's render-only model colour for an entity, as `0xAARRGGBB`.
pub fn set_tint(entity_id: u32, argb: u32) {
    TINTS.with(|t| {
        t.borrow_mut().insert(entity_id, argb);
    });
}

/// The model colour asked for `entity_id`, or `None` for vanilla colours.
pub fn tint(entity_id: u32) -> Option<u32> {
    TINTS.with(|t| t.borrow().get(&entity_id).copied())
}

/// One extra model layer asked for an entity this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerSpec {
    pub model: Cow<'static, str>,
    pub texture: Cow<'static, str>,
    pub color: u32,
    pub full_bright: bool,
}

/// Append one extra model layer for `entity_id` this frame. `color` is `0xAARRGGBB`.
pub fn set_layer(entity_id: u32, model: &str, texture: &str, color: Option<u32>, full_bright: bool) {
    LAYERS.with(|l| {
        let mut layers = l.borrow_mut();
        let list = layers.entry(entity_id).or_default();
        if list.len() >= LAYERS_PER_ENTITY {
            return;
        }
        list.push(LayerSpec {
            model: Cow::Owned(model.to_owned()),
            texture: Cow::Owned(texture.to_owned()),
            color: color.map(tint_color).unwrap_or(0xFFFF_FFFF),
            full_bright,
        });
    });
}

/// The extra model layers asked for `entity_id`, in the order the mods published them.
pub fn layers(entity_id: u32) -> Vec<LayerSpec> {
    LAYERS.with(|l| l.borrow().get(&entity_id).cloned().unwrap_or_default())
}

/// Compose one part pose asked by a mod this frame with the poses already
/// asked by other mods: translation and angles add, scale factors multiply.
pub fn set_part_pose(entity_id: u32, part: &str, pose: [f32; 9]) {
    PART_POSES.with(|p| {
        let mut all = p.borrow_mut();
        let parts = all.entry(entity_id).or_default();
        if parts.len() >= POSES_PER_ENTITY && !parts.contains_key(part) {
            return;
        }
        let entry = parts.entry(part.to_owned()).or_insert(IDENTITY_POSE);
        compose_part_pose(entry, pose);
    });
}

/// The named part poses asked for `entity_id` this frame, in name order.
pub fn part_poses(entity_id: u32) -> Vec<(String, [f32; 9])> {
    PART_POSES.with(|p| {
        p.borrow()
            .get(&entity_id)
            .map(|parts| {
                parts
                    .iter()
                    .map(|(name, pose)| (name.clone(), *pose))
                    .collect()
            })
            .unwrap_or_default()
    })
}

const IDENTITY_POSE: [f32; 9] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];

pub fn compose_part_pose(to: &mut [f32; 9], from: [f32; 9]) {
    let add = |value: f32, added: f32, min: f32, max: f32| {
        let value = if value.is_finite() { value } else { 0.0 };
        let added = if added.is_finite() { added } else { 0.0 };
        (value + added).clamp(min, max)
    };
    let scale = |value: f32, factor: f32| {
        let value = if value.is_finite() && value > 0.0 {
            value
        } else {
            1.0
        };
        let factor = if factor.is_finite() && factor > 0.0 {
            factor
        } else {
            1.0
        };
        (value * factor).clamp(0.01, 100.0)
    };
    *to = [
        add(to[0], from[0], -64.0, 64.0),
        add(to[1], from[1], -64.0, 64.0),
        add(to[2], from[2], -64.0, 64.0),
        add(to[3], from[3], -3600.0, 3600.0),
        add(to[4], from[4], -3600.0, 3600.0),
        add(to[5], from[5], -3600.0, 3600.0),
        scale(to[6], from[6]),
        scale(to[7], from[7]),
        scale(to[8], from[8]),
    ];
}

/// Turn the SDK's `0xAARRGGBB` into the ABGR word the model renderer stores.
pub fn tint_color(argb: u32) -> u32 {
    let (a, r, g, b) = ((argb >> 24) & 255, (argb >> 16) & 255, (argb >> 8) & 255, argb & 255);
    a << 24 | b << 16 | g << 8 | r
}

/// Drop every scale, colour, layer and part pose at the start of a frame.
pub fn clear() {
    SCALES.with(|s| s.borrow_mut().clear());
    TINTS.with(|t| t.borrow_mut().clear());
    LAYERS.with(|l| l.borrow_mut().clear());
    PART_POSES.with(|p| p.borrow_mut().clear());
}

#[cfg(test)]
mod tests {
    #[test]
    fn part_poses_compose_across_mods_and_clear_each_frame() {
        super::clear();
        super::set_part_pose(7, "head", [1.0, 2.0, 3.0, 10.0, 0.0, 0.0, 2.0, 1.0, 1.0]);
        super::set_part_pose(7, "head", [1.0, 0.0, 0.0, 20.0, 0.0, 0.0, 3.0, 1.0, 1.0]);
        super::set_part_pose(7, "right_arm", [0.0; 9]);
        assert_eq!(
            super::part_poses(7),
            [
                (
                    "head".to_owned(),
                    [2.0, 2.0, 3.0, 30.0, 0.0, 0.0, 6.0, 1.0, 1.0]
                ),
                ("right_arm".to_owned(), super::IDENTITY_POSE),
            ]
        );
        assert!(super::part_poses(8).is_empty());
        super::clear();
        assert!(super::part_poses(7).is_empty());
    }

    #[test]
    fn part_poses_are_capped_per_entity() {
        super::clear();
        for i in 0..super::POSES_PER_ENTITY + 3 {
            super::set_part_pose(9, &format!("part{i}"), [1.0; 9]);
        }
        assert_eq!(super::part_poses(9).len(), super::POSES_PER_ENTITY);
    }
}
