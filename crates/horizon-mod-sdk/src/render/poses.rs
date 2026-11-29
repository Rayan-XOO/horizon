use super::{Hand, Pose, UseAnimation};
use crate::__host;

/// First-person pose values without finite components: turns keep zero and a
/// missing scale keeps one.
pub(super) fn sanitized(values: Pose) -> Pose {
    let mut pose = values;
    for value in &mut pose[..6] {
        if !value.is_finite() {
            *value = 0.0;
        }
    }
    if !pose[6].is_finite() || pose[6] <= 0.0 {
        pose[6] = 1.0;
    }
    pose
}

/// One nine-number part pose with non-finite turns dropped and sizes kept positive.
pub(super) fn sanitized_part(pose: [f32; 9]) -> [f32; 9] {
    let mut p = pose;
    for value in &mut p[..6] {
        if !value.is_finite() {
            *value = 0.0;
        }
    }
    for value in &mut p[6..9] {
        if !value.is_finite() || *value <= 0.0 {
            *value = 1.0;
        }
    }
    p
}

/// Move one first-person hand, its empty arm and the item it holds, for this frame.
/// Call every frame from `Mod::frame`; a frame without a call uses vanilla's pose.
pub fn hand_pose(hand: Hand, pose: Pose) {
    __host::with(|s| {
        s.out.push(__host::Output::HandPose {
            hand,
            pose: sanitized(pose),
        })
    });
}

/// Move the item in one hand on top of that hand's pose, for this frame.
/// Call every frame from `Mod::frame`; a frame without a call uses the hand's pose alone.
pub fn item_pose(hand: Hand, pose: Pose) {
    __host::with(|s| {
        s.out.push(__host::Output::ItemPose {
            hand,
            pose: sanitized(pose),
        })
    });
}

/// Replace one hand's swing progress for this frame, from 0 at rest to 1 at the end.
/// `None` restores vanilla's progress, and non-finite values are ignored. The
/// arm, the held item and its extra layers follow the chosen progress; the
/// player's swing timer and the server state do not change. The last mod that
/// chose a value wins; call every frame from `Mod::frame`.
pub fn swing_progress(hand: Hand, progress: Option<f32>) {
    let Some(progress) = progress else {
        __host::with(|s| s.out.push(__host::Output::SwingProgress(hand, None)));
        return;
    };
    if !progress.is_finite() {
        return;
    }
    __host::with(|s| {
        s.out.push(__host::Output::SwingProgress(
            hand,
            Some(progress.clamp(0.0, 1.0)),
        ))
    });
}

/// Replace one hand's equip height for this frame, from 0 (lowered) to 1 (raised).
/// `None` restores vanilla's height, and non-finite values are ignored. The
/// held item, its extra layers and the arm's swap displacement follow the
/// chosen height; the inventory and the server state do not change. The last
/// mod that chose a value wins; call every frame from `Mod::frame`.
pub fn equip_progress(hand: Hand, progress: Option<f32>) {
    let Some(progress) = progress else {
        __host::with(|s| s.out.push(__host::Output::EquipProgress(hand, None)));
        return;
    };
    if !progress.is_finite() {
        return;
    }
    __host::with(|s| {
        s.out.push(__host::Output::EquipProgress(
            hand,
            Some(progress.clamp(0.0, 1.0)),
        ))
    });
}

/// Move the empty arm or the arms under a held map on top of that hand's pose, for this frame.
/// The held item keeps the hand's pose; call every frame from `Mod::frame`.
pub fn arm_pose(hand: Hand, pose: Pose) {
    __host::with(|s| {
        s.out.push(__host::Output::ArmPose {
            hand,
            pose: sanitized(pose),
        })
    });
}

/// Pose one named part of the first-person arm model for this frame. The name
/// is a part from the player arm model, such as `right_arm`, `left_arm`,
/// `right_sleeve` or `left_sleeve`. `pose` is `[x, y, z, pitch, yaw, roll, sx, sy, sz]`:
/// translation in model units, rotation in degrees, scale factors. Values outside
/// the game's bounds, or not finite, become identity for that component. Call every
/// frame from `Mod::frame`; a frame without a call uses the model's pose.
pub fn arm_part_pose(hand: Hand, part: &str, pose: [f32; 9]) {
    if part.is_empty() || part.len() > __host::LAYER_NAME_MAX {
        return;
    }
    __host::with(|s| {
        s.out.push(__host::Output::ArmPartPose {
            hand,
            part: part.to_owned(),
            pose: sanitized_part(pose),
        });
    });
}

/// Pose one layer of the item in a first-person hand for this frame. The layer
/// is the zero-based index in the order the game draws the item's model layers:
/// the root model first, then its composite children and overlays. `pose` is
/// `[x, y, z, pitch, yaw, roll, sx, sy, sz]`: translation in model units,
/// rotation in degrees, scale factors. It is composed inside that layer's own
/// display transform, so a mod can move one part of a held item while the rest
/// stays put. Values outside the game's bounds, or not finite, become identity
/// for that component. Layers past 31 are ignored.
pub fn item_part_pose(hand: Hand, layer: u32, pose: [f32; 9]) {
    if layer >= 32 {
        return;
    }
    __host::with(|s| {
        s.out.push(__host::Output::ItemPartPose(
            hand,
            layer,
            sanitized_part(pose),
        ))
    });
}

/// Pose one named part of an entity's drawn model for this frame. The name
/// is a part of that entity's model, such as `head`, `right_arm` or
/// `left_leg`. `pose` is `[x, y, z, pitch, yaw, roll, sx, sy, sz]`:
/// translation in model units, rotation in degrees, scale factors. It is
/// composed on top of the entity's own animation. Values outside the
/// game's bounds, or not finite, become identity for that component. Call
/// every frame from `Mod::frame`; a frame without a call uses the entity's
/// model pose. Hitboxes and server state do not change.
pub fn entity_part_pose(entity_id: u32, part: &str, pose: [f32; 9]) {
    if part.is_empty() || part.len() > __host::LAYER_NAME_MAX {
        return;
    }
    __host::with(|s| {
        s.out.push(__host::Output::EntityPartPose {
            entity_id,
            part: part.to_owned(),
            pose: sanitized_part(pose),
        });
    });
}

/// Move one extra held-item model added with `held_item_layer`, for this frame.
/// `layer` is the zero-based index of that mod's `held_item_layer` calls, in
/// order. The pose uses the same units as `item_pose`: x, y, z in blocks,
/// pitch, yaw, roll in degrees and scale as a factor. It is composed on top of
/// that layer's own pose, so the other layers keep their pose. Values outside
/// the game's bounds, or not finite, become the identity. Layers past 31 are
/// ignored. Call it every frame from `Mod::frame`; a frame without a call uses
/// the layer's own pose. Older ABI 4 / wire v1 mods keep working.
pub fn held_item_layer_pose(hand: Hand, layer: u32, pose: Pose) {
    if layer >= 32 {
        return;
    }
    __host::with(|s| {
        s.out.push(__host::Output::HeldItemLayerPose(
            hand,
            layer,
            sanitized(pose),
        ))
    });
}

/// Show or hide one first-person hand for this frame. Hiding skips its arm,
/// empty hand, held item and map geometry, so a mod can draw its own instead.
/// Call every frame from `Mod::frame`; a frame without a call shows it again.
pub fn hand_visible(hand: Hand, visible: bool) {
    __host::with(|s| s.out.push(__host::Output::HandVisible { hand, visible }));
}

/// Set or take away the glowing outline of one entity for this frame. The game gives the
/// entity its own colour first; `None` here takes that outline away.
pub fn entity_outline(entity_id: u32, color: Option<u32>) {
    __host::with(|s| {
        s.out
            .push(__host::Output::EntityOutline { entity_id, color })
    });
}

/// Show or hide the enchantment glint on the item in one first-person hand for
/// this frame. `None` keeps the item's own glint, `Some(true)` adds it where
/// there is none and `Some(false)` takes it away. Call every frame from
/// `Mod::frame`; a frame without a call uses the item's own glint. Only the held
/// item changes: inventory, dropped and worn items keep theirs.
pub fn item_glint(hand: Hand, glint: Option<bool>) {
    __host::with(|s| s.out.push(__host::Output::ItemGlint(hand, glint)));
}

/// Show or hide only the item in one first-person hand for this frame. The
/// other part of the hand keeps its vanilla draw: an empty arm or the arms
/// under a held map stay visible, and a hidden map keeps those arms. Call every
/// frame from `Mod::frame`; a frame without a call shows the item again.
pub fn item_visible(hand: Hand, visible: bool) {
    __host::with(|s| s.out.push(__host::Output::ItemVisible(hand, visible)));
}

/// Tint the item in one first-person hand for this frame without changing its
/// model, glint or state. `color` is `0xAARRGGBB` and multiplies the item's own
/// colours, so white keeps them and a transparent colour hides them. `None` restores vanilla
/// colours. Call every frame from `Mod::frame`; inventory, dropped and worn
/// items keep their own colours.
pub fn item_tint(hand: Hand, color: Option<u32>) {
    __host::with(|s| s.out.push(__host::Output::ItemTint(hand, color)));
}

pub fn use_animation(hand: Hand, animation: Option<UseAnimation>) {
    __host::with(|s| s.out.push(__host::Output::UseAnimation(hand, animation)));
}

/// Draw another item's first-person model in one hand for this frame. `item` is a full
/// item id such as `mymod:view_model`; `None` draws the held item's own model. The
/// held stack, its use animation, the inventory and the server state do not change.
/// Call it every frame from `Mod::frame`; a frame without a call uses the held item.
/// The last mod that chose a model wins. Ids longer than 128 bytes or without a
/// namespace are ignored.
pub fn held_item_model(hand: Hand, item: Option<&str>) {
    if let Some(id) = item {
        let valid = id.len() <= __host::LAYER_NAME_MAX
            && id.split_once(':').is_some_and(|(ns, path)| {
                !ns.is_empty()
                    && !path.is_empty()
                    && id.bytes().all(|b| {
                        b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'/' | b':')
                    })
            });
        if !valid {
            ::log::warn!("held item model id, ignored");
            return;
        }
    }
    __host::with(|s| {
        s.out
            .push(__host::Output::HeldItemModel(hand, item.map(str::to_owned)))
    });
}

/// Show or hide only the first-person arm for this frame. The held item and
/// map keep their vanilla draw; with no item this hides the empty arm, and
/// with a held map it hides the arms under it. Call every frame from
/// `Mod::frame`; a frame without a call shows the arm again.
pub fn arm_visible(hand: Hand, visible: bool) {
    __host::with(|s| s.out.push(__host::Output::ArmVisible(hand, visible)));
}

/// Show or hide one entity's drawn model for this frame. Other mods can hide
/// the same entity; a hide wins until the next frame, so a `true` from another
/// mod does not undo it. Call every frame from `Mod::frame`; a frame without a
/// call shows the entity again. Hitboxes, name tags, ticking and server state
/// do not change.
pub fn entity_visible(entity_id: u32, visible: bool) {
    __host::with(|s| {
        s.out
            .push(__host::Output::EntityVisible { entity_id, visible })
    });
}
