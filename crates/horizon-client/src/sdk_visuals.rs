use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;

const LAYERS_PER_ENTITY: usize = 64;
const POSES_PER_ENTITY: usize = 64;
const HAND_LAYERS_PER_HAND: usize = 64;

thread_local! {
    static SCALES: RefCell<BTreeMap<u32, f32>> = const { RefCell::new(BTreeMap::new()) };
    static TINTS: RefCell<BTreeMap<u32, u32>> = const { RefCell::new(BTreeMap::new()) };
    static LAYERS: RefCell<BTreeMap<u32, Vec<LayerSpec>>> = const { RefCell::new(BTreeMap::new()) };
    static GLOWS: RefCell<BTreeMap<u32, Vec<GlowSpec>>> = const { RefCell::new(BTreeMap::new()) };
    static PART_POSES: RefCell<BTreeMap<u32, BTreeMap<String, [f32; 9]>>> =
        const { RefCell::new(BTreeMap::new()) };
    static ITEMS_SHOWN: RefCell<[bool; 2]> = const { RefCell::new([true; 2]) };
    static ARMS_SHOWN: RefCell<[bool; 2]> = const { RefCell::new([true; 2]) };
    static ENTITIES_SHOWN: RefCell<BTreeMap<u32, bool>> = const { RefCell::new(BTreeMap::new()) };
    static HAND_LAYERS: RefCell<[Vec<HandLayerSpec>; 2]> =
        const { RefCell::new([Vec::new(), Vec::new()]) };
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
pub fn set_layer(
    entity_id: u32,
    model: &str,
    texture: &str,
    color: Option<u32>,
    full_bright: bool,
) {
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

/// One unlit texture layer over an entity's own model, asked for this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct GlowSpec {
    pub texture: Cow<'static, str>,
    pub color: u32,
}

/// Append one unlit texture layer for an entity's own model this frame.
/// The sprite is drawn with full-bright light and `color` (`None` is white).
pub fn set_glow(entity_id: u32, texture: &str, color: Option<u32>) {
    GLOWS.with(|g| {
        let mut glows = g.borrow_mut();
        let list = glows.entry(entity_id).or_default();
        if list.len() >= LAYERS_PER_ENTITY {
            return;
        }
        list.push(GlowSpec {
            texture: Cow::Owned(texture.to_owned()),
            color: color.map(tint_color).unwrap_or(0xFFFF_FFFF),
        });
    });
}

/// The unlit layers asked for `entity_id`, in the order the mods published them.
pub fn glows(entity_id: u32) -> Vec<GlowSpec> {
    GLOWS.with(|g| g.borrow().get(&entity_id).cloned().unwrap_or_default())
}

/// The model part an extra first-person layer draws over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandLayerPart {
    Arm,
    Sleeve,
}

/// One extra first-person arm layer asked for a hand this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct HandLayerSpec {
    pub left: bool,
    pub part: HandLayerPart,
    pub texture: Cow<'static, str>,
    pub color: u32,
    pub full_bright: bool,
}

/// Append one extra first-person arm layer for a hand (0 main, 1 off) this frame.
/// `color` is `0xAARRGGBB`.
pub fn set_hand_layer(
    hand: usize,
    left: bool,
    texture: &str,
    color: Option<u32>,
    full_bright: bool,
) {
    set_hand_layer_part(hand, left, HandLayerPart::Arm, texture, color, full_bright);
}

/// Append one extra first-person sleeve layer for a hand, using the same pose
/// and limits as an arm layer.
pub fn set_hand_sleeve_layer(
    hand: usize,
    left: bool,
    texture: &str,
    color: Option<u32>,
    full_bright: bool,
) {
    set_hand_layer_part(
        hand,
        left,
        HandLayerPart::Sleeve,
        texture,
        color,
        full_bright,
    );
}

fn set_hand_layer_part(
    hand: usize,
    left: bool,
    part: HandLayerPart,
    texture: &str,
    color: Option<u32>,
    full_bright: bool,
) {
    HAND_LAYERS.with(|layers| {
        let mut layers = layers.borrow_mut();
        let list = &mut layers[hand];
        if list.len() >= HAND_LAYERS_PER_HAND {
            return;
        }
        list.push(HandLayerSpec {
            left,
            part,
            texture: Cow::Owned(texture.to_owned()),
            color: color.map(tint_color).unwrap_or(0xFFFF_FFFF),
            full_bright,
        });
    });
}

/// The extra first-person arm layers asked for a hand, in publication order.
pub fn hand_layers(hand: usize) -> Vec<HandLayerSpec> {
    HAND_LAYERS.with(|layers| layers.borrow()[hand].clone())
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
    let (a, r, g, b) = (
        (argb >> 24) & 255,
        (argb >> 16) & 255,
        (argb >> 8) & 255,
        argb & 255,
    );
    a << 24 | b << 16 | g << 8 | r
}

/// One frame's held-item visibility for a hand (0 main, 1 off). A running mod
/// that hides it wins; mods that are not running have no say.
pub fn set_item_visible(hand: usize, visible: bool) {
    ITEMS_SHOWN.with(|shown| shown.borrow_mut()[hand] &= visible);
}

/// Whether a held item is drawn this frame. The arm has its own choice.
pub fn item_visible(hand: usize) -> bool {
    ITEMS_SHOWN.with(|shown| shown.borrow()[hand])
}

/// One frame's first-person arm visibility for a hand (0 main, 1 off).
pub fn set_arm_visible(hand: usize, visible: bool) {
    ARMS_SHOWN.with(|shown| shown.borrow_mut()[hand] &= visible);
}

/// Whether a first-person arm is drawn this frame. The held item has its own choice.
pub fn arm_visible(hand: usize) -> bool {
    ARMS_SHOWN.with(|shown| shown.borrow()[hand])
}

/// One frame's render-only visibility for an entity. A running mod that hides
/// the model wins; a show from another mod does not undo it.
pub fn set_entity_visible(entity_id: u32, visible: bool) {
    ENTITIES_SHOWN.with(|shown| {
        let mut shown = shown.borrow_mut();
        let entry = shown.entry(entity_id).or_insert(true);
        *entry &= visible;
    });
}

/// Whether an entity's model is drawn this frame. No ask means vanilla's draw.
pub fn entity_visible(entity_id: u32) -> bool {
    ENTITIES_SHOWN.with(|shown| shown.borrow().get(&entity_id).copied().unwrap_or(true))
}

/// Publish one started mod's hand choices for the frame.
pub fn set_hands(item: [bool; 2], arm: [bool; 2]) {
    for hand in 0..2 {
        set_item_visible(hand, item[hand]);
        set_arm_visible(hand, arm[hand]);
    }
}

/// A running mod that hides a hand wins; mods that are not running have no say.
pub fn hand_shown(asks: impl IntoIterator<Item = Option<bool>>) -> bool {
    asks.into_iter().all(|ask| ask != Some(false))
}

/// The last mod that chose a hand's glint wins; mods that did not ask have no say.
pub fn last_glint(asks: impl IntoIterator<Item = Option<bool>>) -> Option<bool> {
    asks.into_iter().flatten().last()
}

/// The last mod that chose a held item's tint wins; mods that did not ask have no say.
pub fn last_tint(asks: impl IntoIterator<Item = Option<u32>>) -> Option<u32> {
    asks.into_iter().flatten().last()
}

/// A layer is hidden when some running mod asked to hide it (`Some(false)`);
/// `None` (a mod that didn't ask) and `Some(true)` (a mod that shows it) do not.
pub fn layer_hidden(asks: impl IntoIterator<Item = Option<bool>>) -> bool {
    asks.into_iter().any(|ask| ask == Some(false))
}

/// Drop every scale, colour, layer, pose and one-frame visibility at the start of a frame.
pub fn clear() {
    SCALES.with(|s| s.borrow_mut().clear());
    TINTS.with(|t| t.borrow_mut().clear());
    LAYERS.with(|l| l.borrow_mut().clear());
    GLOWS.with(|g| g.borrow_mut().clear());
    HAND_LAYERS.with(|layers| {
        layers.borrow_mut()[0].clear();
        layers.borrow_mut()[1].clear();
    });
    PART_POSES.with(|p| p.borrow_mut().clear());
    ITEMS_SHOWN.with(|shown| *shown.borrow_mut() = [true; 2]);
    ARMS_SHOWN.with(|shown| *shown.borrow_mut() = [true; 2]);
    ENTITIES_SHOWN.with(|shown| shown.borrow_mut().clear());
}

#[cfg(test)]
mod tests {
    #[test]
    fn entity_glows_are_bounded_and_clear_each_frame() {
        super::clear();
        for _ in 0..64 {
            super::set_glow(11, "entity/cape", Some(0x40FF_0080));
        }
        super::set_glow(11, "entity/spark", None);
        let got = super::glows(11);
        assert_eq!(got.len(), 64);
        assert_eq!(
            got[0],
            super::GlowSpec {
                texture: std::borrow::Cow::Borrowed("entity/cape"),
                color: 0x4080_00FF,
            }
        );
        assert!(got.iter().all(|glow| glow.texture != "entity/spark"));
        super::clear();
        assert!(super::glows(11).is_empty());
    }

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

    #[test]
    fn hiding_an_item_does_not_hide_the_arm_and_a_show_does_not_undo_a_hide() {
        super::clear();
        super::set_item_visible(0, false);
        assert!(!super::item_visible(0));
        assert!(super::arm_visible(0));
        super::set_item_visible(0, true);
        assert!(!super::item_visible(0));
        super::set_arm_visible(1, false);
        assert!(!super::arm_visible(1));
        assert!(super::item_visible(1));
        super::clear();
        assert!(super::item_visible(0));
        assert!(super::arm_visible(1));
    }

    #[test]
    fn the_last_running_mods_tint_wins_and_a_missing_ask_has_no_say() {
        assert_eq!(super::last_tint([None, None]), None);
        assert_eq!(
            super::last_tint([Some(0xFFFF_0000), None]),
            Some(0xFFFF_0000)
        );
        assert_eq!(
            super::last_tint([Some(0xFFFF_0000), Some(0xFF00_FF00)]),
            Some(0xFF00_FF00)
        );
        assert_eq!(super::last_tint([None, Some(1), None]), Some(1));
    }

    #[test]
    fn hand_layers_keep_their_part_and_clear_each_frame() {
        super::clear();
        super::set_hand_layer(0, true, "entity/cape", Some(0x80FF_0080), true);
        super::set_hand_sleeve_layer(0, false, "entity/sleeve", None, false);
        let layers = super::hand_layers(0);
        assert_eq!(layers.len(), 2);
        assert!(layers[0].left);
        assert_eq!(layers[0].part, super::HandLayerPart::Arm);
        assert_eq!(layers[0].color, super::tint_color(0x80FF_0080));
        assert!(layers[0].full_bright);
        assert!(!layers[1].left);
        assert_eq!(layers[1].part, super::HandLayerPart::Sleeve);
        assert_eq!(&*layers[1].texture, "entity/sleeve");
        assert_eq!(layers[1].color, 0xFFFF_FFFF);
        assert!(super::hand_layers(1).is_empty());
        super::clear();
        assert!(super::hand_layers(0).is_empty());
    }
}
