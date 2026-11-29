use super::hand_visual::{engine_use_animation, hand_index, last_running_mod};
use super::{ids, with_mod};
use crate::game::Game;
use horizon_client::sdk_visuals::HandLayerPart;
use horizon_mod_sdk::__host;
use horizon_mod_sdk::render::Hand;
use std::sync::Arc;

pub(super) const HAND_LAYERS_PER_MOD: usize = 4;
const HELD_ITEM_LAYERS_PER_FRAME: usize = 64;
pub(super) const IDENTITY_POSE: [f32; 7] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HandLayer {
    pub left: bool,
    pub part: HandLayerPart,
    pub texture: String,
    pub color: Option<u32>,
    pub full_bright: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::game) struct ItemLayer {
    pub item: Arc<str>,
    pub color: Option<u32>,
    pub full_bright: bool,
    pub pose: [f32; 7],
}

/// Remember one extra model drawn with a first-person held item. The SDK
/// validates the id, and the host checks it again for libraries that bypass
/// the SDK. At the cap a frame's later layers are ignored.
pub(super) fn remember_item_layer(
    layers: &mut [Vec<ItemLayer>; 2],
    hand: Hand,
    item: &str,
    color: Option<u32>,
    full_bright: bool,
) {
    let valid = item.len() <= __host::LAYER_NAME_MAX
        && item.split_once(':').is_some_and(|(ns, path)| {
            !ns.is_empty()
                && !path.is_empty()
                && item.bytes().all(|b| {
                    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'/' | b':')
                })
        });
    if !valid {
        return;
    }
    let layers = &mut layers[super::hand_index(hand)];
    if layers.len() >= HAND_LAYERS_PER_MOD {
        return;
    }
    layers.push(ItemLayer {
        item: Arc::from(item),
        color,
        full_bright,
        pose: IDENTITY_POSE,
    });
}

/// Keep one mod's first-person arm or sleeve layer. Other model names cannot
/// draw and are ignored.
pub(super) fn remember(
    layers: &mut [Vec<HandLayer>; 2],
    hand: Hand,
    model: &str,
    texture: &str,
    color: Option<u32>,
    full_bright: bool,
) {
    let (left, part) = match model {
        "left_arm" => (true, HandLayerPart::Arm),
        "right_arm" => (false, HandLayerPart::Arm),
        "left_sleeve" => (true, HandLayerPart::Sleeve),
        "right_sleeve" => (false, HandLayerPart::Sleeve),
        _ => return,
    };
    if texture.is_empty() || texture.len() > __host::LAYER_NAME_MAX {
        return;
    }
    let layers = &mut layers[super::hand_index(hand)];
    if layers.len() >= HAND_LAYERS_PER_MOD {
        return;
    }
    layers.push(HandLayer {
        left,
        part,
        texture: texture.to_owned(),
        color,
        full_bright,
    });
}

/// Apply the first-person outputs that only change one mod's frame state.
/// The match in `sdk_mods` keeps outputs that need the game itself.
pub(super) fn apply(id: &str, out: &__host::Output) -> bool {
    match out {
        __host::Output::ItemVisible(hand, visible) => {
            with_mod(id, |m| m.item_visible[hand_index(*hand)] = *visible);
        }
        __host::Output::ArmVisible(hand, visible) => {
            with_mod(id, |m| m.arm_visible[hand_index(*hand)] = *visible);
        }
        __host::Output::HandLayer {
            hand,
            model,
            texture,
            color,
            full_bright,
        } => {
            with_mod(id, |m| {
                remember(
                    &mut m.hand_layers,
                    *hand,
                    model,
                    texture,
                    *color,
                    *full_bright,
                );
            });
        }
        __host::Output::ItemGlint(hand, glint) => {
            let i = hand_index(*hand);
            with_mod(id, |m| m.item_glint[i] = *glint);
        }
        __host::Output::ItemTint(hand, color) => {
            let i = hand_index(*hand);
            with_mod(id, |m| m.item_tint[i] = *color);
        }
        __host::Output::UseAnimation(hand, animation) => {
            let i = hand_index(*hand);
            with_mod(id, |m| {
                m.use_animation[i] = animation.map(engine_use_animation)
            });
        }
        __host::Output::HeldItemModel(hand, item) => {
            let i = hand_index(*hand);
            with_mod(id, |m| {
                m.held_item_model[i] = item.as_deref().map(Arc::from)
            });
        }
        __host::Output::HeldItemLayer {
            hand,
            item,
            color,
            full_bright,
        } => {
            with_mod(id, |m| {
                remember_item_layer(&mut m.item_layers, *hand, item, *color, *full_bright);
            });
        }
        __host::Output::SwingProgress(hand, progress) => {
            let i = hand_index(*hand);
            with_mod(id, |m| m.swing_progress[i] = *progress);
        }
        __host::Output::EquipProgress(hand, progress) => {
            let i = hand_index(*hand);
            with_mod(id, |m| m.equip_progress[i] = *progress);
        }
        _ => return false,
    }
    true
}

fn collect_item_layers(asks: impl IntoIterator<Item = (bool, Vec<ItemLayer>)>) -> Vec<ItemLayer> {
    let mut out = Vec::new();
    for (started, layers) in asks {
        if !started {
            continue;
        }
        for layer in layers {
            if out.len() >= HELD_ITEM_LAYERS_PER_FRAME {
                return out;
            }
            out.push(layer);
        }
    }
    out
}

fn with_layer_poses(
    layers: &[ItemLayer],
    poses: &std::collections::BTreeMap<u32, [f32; 7]>,
) -> Vec<ItemLayer> {
    layers
        .iter()
        .enumerate()
        .map(|(index, layer)| {
            let mut layer = layer.clone();
            layer.pose = poses.get(&(index as u32)).copied().unwrap_or(IDENTITY_POSE);
            layer
        })
        .collect()
}

impl Game<'_> {
    /// The extra held item models running mods asked for this frame, in mod
    /// order. The cap keeps a frame bounded when many mods add layers.
    pub(in crate::game) fn sdk_held_item_layers(
        &self,
        hand: horizon_client::first_person::Hand,
    ) -> Vec<ItemLayer> {
        if !self.native_window() {
            return Vec::new();
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        let asks = ids().into_iter().filter_map(|id| {
            with_mod(&id, |m| {
                let layers = with_layer_poses(&m.item_layers[i], &m.held_item_layer_poses[i]);
                (m.started == Some(true), layers)
            })
        });
        collect_item_layers(asks)
    }

    /// `render.item_tint`: the last running mod's render-only colour for one
    /// held item, or `None` when no mod asked this frame.
    pub(in crate::game) fn sdk_item_tint(
        &self,
        hand: horizon_client::first_person::Hand,
    ) -> Option<u32> {
        if !self.native_window() {
            return None;
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        last_running_mod(ids(), |id| {
            with_mod(id, |m| {
                if m.started == Some(true) {
                    m.item_tint[i]
                } else {
                    None
                }
            })
            .flatten()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_item_layers_keep_both_hands_and_stop_at_four_per_hand() {
        let mut layers: [Vec<ItemLayer>; 2] = [Vec::new(), Vec::new()];
        for i in 0..HAND_LAYERS_PER_MOD + 2 {
            remember_item_layer(
                &mut layers,
                Hand::Main,
                &format!("mymod:view_{i}"),
                Some(0x80FF_0080),
                true,
            );
        }
        assert_eq!(layers[0].len(), HAND_LAYERS_PER_MOD);
        assert_eq!(&*layers[0][0].item, "mymod:view_0");
        assert!(
            layers[0]
                .iter()
                .all(|layer| layer.color == Some(0x80FF_0080) && layer.full_bright)
        );
        assert!(layers[1].is_empty());

        remember_item_layer(&mut layers, Hand::Off, "mymod:cover", None, false);
        remember_item_layer(&mut layers, Hand::Off, "no_namespace", None, false);
        remember_item_layer(
            &mut layers,
            Hand::Off,
            &"x".repeat(__host::LAYER_NAME_MAX + 1),
            None,
            false,
        );
        assert_eq!(layers[0].len(), HAND_LAYERS_PER_MOD);
        assert_eq!(layers[1].len(), 1);
        assert_eq!(&*layers[1][0].item, "mymod:cover");
    }

    #[test]
    fn a_layer_keeps_its_part_and_stops_at_four_per_hand() {
        let mut layers: [Vec<HandLayer>; 2] = [Vec::new(), Vec::new()];
        for i in 0..HAND_LAYERS_PER_MOD + 2 {
            remember(
                &mut layers,
                Hand::Main,
                "left_arm",
                &format!("entity/cape/{i}"),
                Some(0x80FF_0080),
                true,
            );
        }
        assert_eq!(layers[0].len(), HAND_LAYERS_PER_MOD);
        assert!(layers[1].is_empty());
        assert!(
            layers[0]
                .iter()
                .all(|layer| layer.left && layer.part == HandLayerPart::Arm)
        );
        assert!(
            layers[0]
                .iter()
                .all(|layer| layer.color == Some(0x80FF_0080) && layer.full_bright)
        );

        let before = layers[0].len();
        remember(
            &mut layers,
            Hand::Off,
            "right_arm",
            "entity/cape/ok",
            None,
            false,
        );
        remember(
            &mut layers,
            Hand::Off,
            "left_sleeve",
            "entity/cape/sleeve",
            None,
            false,
        );
        remember(
            &mut layers,
            Hand::Off,
            "right_hat",
            "entity/cape/no",
            None,
            false,
        );
        remember(
            &mut layers,
            Hand::Off,
            "right_arm",
            &"x".repeat(__host::LAYER_NAME_MAX + 1),
            None,
            false,
        );
        assert_eq!(layers[0].len(), before);
        assert_eq!(layers[1].len(), 2);
        assert!(!layers[1][0].left);
        assert_eq!(layers[1][0].part, HandLayerPart::Arm);
        assert!(layers[1][1].left);
        assert_eq!(layers[1][1].part, HandLayerPart::Sleeve);
        assert_eq!(&*layers[1][1].texture, "entity/cape/sleeve");
    }

    #[test]
    fn a_frame_keeps_started_mods_layers_and_stops_at_sixty_four() {
        let asks = (0..20).map(|index| {
            let layers = (0..HAND_LAYERS_PER_MOD)
                .map(|layer| ItemLayer {
                    item: Arc::from(format!("mymod{index}:view_{layer}").as_str()),
                    color: None,
                    full_bright: false,
                    pose: IDENTITY_POSE,
                })
                .collect();
            (index != 7, layers)
        });
        let collected = collect_item_layers(asks);
        assert_eq!(collected.len(), HELD_ITEM_LAYERS_PER_FRAME);
        assert_eq!(&*collected[0].item, "mymod0:view_0");
        assert_eq!(&*collected[27].item, "mymod6:view_3");
        assert_eq!(&*collected[28].item, "mymod8:view_0");
        assert_eq!(&*collected[63].item, "mymod16:view_3");
        assert!(
            collected
                .iter()
                .all(|layer| !layer.item.contains("mymod7:"))
        );

        let one_mod = collect_item_layers([(
            false,
            vec![ItemLayer {
                item: Arc::from("mymod:hidden"),
                color: None,
                full_bright: false,
                pose: IDENTITY_POSE,
            }],
        )]);
        assert!(one_mod.is_empty());
    }

    #[test]
    fn layer_poses_bind_to_the_mods_own_layer_order() {
        let layers: Vec<ItemLayer> = (0..3)
            .map(|i| ItemLayer {
                item: Arc::from(format!("mymod:view_{i}").as_str()),
                color: None,
                full_bright: false,
                pose: IDENTITY_POSE,
            })
            .collect();
        let mut poses = std::collections::BTreeMap::new();
        poses.insert(1, [0.0, 2.0, 0.0, 0.0, 45.0, 0.0, 1.5]);
        poses.insert(9, [9.0; 7]);

        let bound = with_layer_poses(&layers, &poses);
        assert_eq!(bound.len(), 3);
        assert_eq!(bound[0].pose, IDENTITY_POSE);
        assert_eq!(bound[1].pose, [0.0, 2.0, 0.0, 0.0, 45.0, 0.0, 1.5]);
        assert_eq!(bound[2].pose, IDENTITY_POSE);
    }
}
