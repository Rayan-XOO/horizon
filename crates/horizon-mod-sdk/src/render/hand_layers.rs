use super::Hand;
use crate::__host;

/// Draw one model layer over a first-person hand for this frame, with the
/// hand's pose. `model` is `right_arm`, `left_arm`, `right_sleeve` or
/// `left_sleeve`; any other part is ignored.
/// `texture` names an atlas sprite. `color` is `0xAARRGGBB`, or `None` for the
/// sprite's own colour; `full_bright` leaves the layer unshaded. Call every
/// frame from `Mod::frame`. A frame without a call draws no layer, up to four
/// layers per hand and mod. Hidden vanilla hands keep these layers, so a mod
/// can replace them.
pub fn hand_layer(hand: Hand, model: &str, texture: &str, color: Option<u32>, full_bright: bool) {
    if !matches!(
        model,
        "right_arm" | "left_arm" | "right_sleeve" | "left_sleeve"
    ) {
        ::log::warn!("unknown hand layer part, ignored");
        return;
    }
    if texture.is_empty() || texture.len() > __host::LAYER_NAME_MAX {
        ::log::warn!(
            "hand layer texture over {} bytes, ignored",
            __host::LAYER_NAME_MAX
        );
        return;
    }
    __host::with(|s| {
        s.out.push(__host::Output::HandLayer {
            hand,
            model: model.to_owned(),
            texture: texture.to_owned(),
            color,
            full_bright,
        })
    });
}
