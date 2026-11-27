use super::*;

/// A pose or an overlay is for one frame: a mod that stops asking gets vanilla's back.
pub(super) fn reset() {
    for id in ids() {
        with_mod(&id, |m| {
            m.hand_pose = [None, None];
            m.item_pose = [None, None];
            m.arm_pose = [None, None];
            m.hand_visible = [true, true];
            m.item_visible = [true, true];
            m.arm_visible = [true, true];
            m.hand_layers[0].clear();
            m.hand_layers[1].clear();
            m.outlines.clear();
            m.highlights.clear();
            m.light_markers.clear();
            m.camera = camera::Overrides::default();
            m.overlays.clear();
            m.name_tags.clear();
            m.particles.clear();
            m.render_scales.clear();
            m.entity_tints.clear();
            m.entity_visible.clear();
            m.hidden_layers.clear();
            m.entity_layers.clear();
            m.arm_part_poses[0].clear();
            m.arm_part_poses[1].clear();
            m.item_part_poses[0].clear();
            m.item_part_poses[1].clear();
            m.item_glint = [None, None];
            m.item_tint = [None, None];
            m.entity_part_poses.clear();
        });
    }
}

/// Publish what the started mods asked for this frame to the renderer's
/// one-frame visual state. A mod that is not running has no say.
pub(super) fn publish() {
    horizon_client::sdk_visuals::clear();
    for id in ids() {
        with_mod(&id, |m| {
            if m.started == Some(true) {
                horizon_client::sdk_visuals::set_hands(m.item_visible, m.arm_visible);
                for (&entity_id, &scale) in &m.render_scales {
                    horizon_client::sdk_visuals::set(entity_id, scale);
                }
                for (&entity_id, &argb) in &m.entity_tints {
                    horizon_client::sdk_visuals::set_tint(entity_id, argb);
                }
                for (&entity_id, &visible) in &m.entity_visible {
                    horizon_client::sdk_visuals::set_entity_visible(entity_id, visible);
                }
                for layer in &m.entity_layers {
                    horizon_client::sdk_visuals::set_layer(
                        layer.entity_id,
                        &layer.model,
                        &layer.texture,
                        layer.color,
                        layer.full_bright,
                    );
                }
                for (&entity_id, parts) in &m.entity_part_poses {
                    for (part, &pose) in parts {
                        horizon_client::sdk_visuals::set_part_pose(entity_id, part, pose);
                    }
                }
                for (i, layers) in m.hand_layers.iter().enumerate() {
                    for layer in layers {
                        horizon_client::sdk_visuals::set_hand_layer(
                            i,
                            layer.left,
                            &layer.texture,
                            layer.color,
                            layer.full_bright,
                        );
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hide_from_one_mod_is_not_undone_by_another_mods_show() {
        horizon_client::sdk_visuals::clear();
        horizon_client::sdk_visuals::set_entity_visible(71, false);
        horizon_client::sdk_visuals::set_entity_visible(71, true);
        horizon_client::sdk_visuals::set_entity_visible(72, true);
        assert!(!horizon_client::sdk_visuals::entity_visible(71));
        assert!(horizon_client::sdk_visuals::entity_visible(72));
        assert!(horizon_client::sdk_visuals::entity_visible(73));
        horizon_client::sdk_visuals::clear();
        assert!(horizon_client::sdk_visuals::entity_visible(71));
    }
}
