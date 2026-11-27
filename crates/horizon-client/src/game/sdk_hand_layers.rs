use super::{ids, with_mod};
use crate::game::Game;
use horizon_client::sdk_visuals::last_tint;
use horizon_mod_sdk::__host;
use horizon_mod_sdk::render::Hand;

pub(super) const HAND_LAYERS_PER_MOD: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HandLayer {
    pub left: bool,
    pub texture: String,
    pub color: Option<u32>,
    pub full_bright: bool,
}

/// Keep one mod's first-person arm layer. Only the two arm parts exist in the
/// first-person renderer; other model names cannot draw and are ignored.
pub(super) fn remember(
    layers: &mut [Vec<HandLayer>; 2],
    hand: Hand,
    model: &str,
    texture: &str,
    color: Option<u32>,
    full_bright: bool,
) {
    let left = match model {
        "left_arm" => true,
        "right_arm" => false,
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
        texture: texture.to_owned(),
        color,
        full_bright,
    });
}

impl Game<'_> {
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
        last_tint(ids().into_iter().rev().map(|id| {
            with_mod(&id, |m| (m.started == Some(true)).then_some(m.item_tint[i]))
                .flatten()
                .flatten()
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_keeps_its_arm_and_stops_at_four_per_hand() {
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
        assert!(layers[0].iter().all(|layer| layer.left));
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
        assert_eq!(layers[1].len(), 1);
        assert!(!layers[1][0].left);
    }
}
