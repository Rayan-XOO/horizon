use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) struct SdkLightMarker {
    pub(in crate::game) pos: [i32; 3],
    pub(in crate::game) block: Option<u8>,
    pub(in crate::game) sky: Option<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SdkNameTag {
    pub visible: Option<bool>,
    pub text: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SdkParticle {
    pub name: String,
    pub at: [f64; 3],
    pub velocity: [f64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SdkEntityLayer {
    pub entity_id: u32,
    pub model: String,
    pub texture: String,
    pub color: Option<u32>,
    pub full_bright: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct SdkEntityGlow {
    pub entity_id: u32,
    pub texture: String,
    pub color: Option<u32>,
}

/// Remember one unlit texture layer over an entity's own model, up to a
/// mod's per-frame cap.
pub(super) fn remember_glow(id: &str, out: host::Output) {
    let host::Output::EntityGlow {
        entity_id,
        texture,
        color,
    } = out
    else {
        return;
    };
    super::with_mod(id, |m| {
        remember_layer(
            &mut m.entity_glows,
            SdkEntityGlow {
                entity_id,
                texture,
                color,
            },
        )
    });
}

/// Remember one entity's name tag for this frame.
pub(super) fn remember_name_tag(id: &str, out: host::Output) {
    let host::Output::NameTag {
        entity_id,
        visible,
        text,
    } = out
    else {
        return;
    };
    with_mod(id, |m| {
        m.name_tags.insert(entity_id, SdkNameTag { visible, text });
    });
}

/// Remember one particle id a mod hid or showed this frame, up to its cap.
pub(super) fn remember_particle_visible(id: &str, name: String, visible: bool) {
    with_mod(id, |m| {
        if m.particle_visible.len() < PARTICLES_PER_MOD || m.particle_visible.contains_key(&name) {
            m.particle_visible.insert(name, visible);
        }
    });
}

/// Remember one entity's visibility for this frame. At the cap a new entity
/// cannot be added, but one already recorded can still be shown again.
pub(super) fn remember_visible(
    map: &mut std::collections::BTreeMap<u32, bool>,
    entity_id: u32,
    visible: bool,
) {
    if map.len() < ENTITY_VISIBLE_PER_MOD || map.contains_key(&entity_id) {
        map.insert(entity_id, visible);
    }
}

/// Remember one extra entity model layer, up to a mod's per-frame cap.
pub(super) fn remember_layer<T>(layers: &mut Vec<T>, layer: T) {
    if layers.len() < LAYERS_PER_MOD {
        layers.push(layer);
    }
}

/// A pose or an overlay is for one frame: a mod that stops asking gets vanilla's back.
pub(super) fn reset() {
    for id in ids() {
        horizon_client_render::sdk_particle_filter::clear(&id);
        with_mod(&id, |m| {
            m.hand_pose = [None, None];
            m.item_pose = [None, None];
            m.arm_pose = [None, None];
            m.hand_visible = [true, true];
            m.item_visible = [true, true];
            m.arm_visible = [true, true];
            m.hand_layers[0].clear();
            m.hand_layers[1].clear();
            m.shader_params = None;
            m.outlines.clear();
            m.highlights.clear();
            m.light_markers.clear();
            m.camera = camera::Overrides::default();
            m.overlays.clear();
            m.name_tags.clear();
            m.particle_visible.clear();
            m.particles.clear();
            m.render_scales.clear();
            m.entity_tints.clear();
            m.entity_visible.clear();
            m.hidden_layers.clear();
            m.entity_layers.clear();
            m.entity_glows.clear();
            m.arm_part_poses[0].clear();
            m.arm_part_poses[1].clear();
            m.item_part_poses[0].clear();
            m.item_part_poses[1].clear();
            m.item_glint = [None, None];
            m.item_tint = [None, None];
            m.use_animation = [None, None];
            m.held_item_model = [None, None];
            m.swing_progress = [None, None];
            m.equip_progress = [None, None];
            m.item_layers[0].clear();
            m.item_layers[1].clear();
            m.held_item_layer_poses[0].clear();
            m.held_item_layer_poses[1].clear();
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
                for (name, &visible) in &m.particle_visible {
                    horizon_client_render::sdk_particle_filter::set(&id, name, visible);
                }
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
                for glow in &m.entity_glows {
                    horizon_client::sdk_visuals::set_glow(
                        glow.entity_id,
                        &glow.texture,
                        glow.color,
                    );
                }
                for (&entity_id, parts) in &m.entity_part_poses {
                    for (part, &pose) in parts {
                        horizon_client::sdk_visuals::set_part_pose(entity_id, part, pose);
                    }
                }
                for (i, layers) in m.hand_layers.iter().enumerate() {
                    for layer in layers {
                        let publish = match layer.part {
                            horizon_client::sdk_visuals::HandLayerPart::Arm => {
                                horizon_client::sdk_visuals::set_hand_layer
                            }
                            horizon_client::sdk_visuals::HandLayerPart::Sleeve => {
                                horizon_client::sdk_visuals::set_hand_sleeve_layer
                            }
                        };
                        publish(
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
    use std::collections::BTreeMap;

    #[test]
    fn entity_visibility_caps_new_ids_but_lets_recorded_ids_change() {
        let mut visible = BTreeMap::new();
        for id in 0u32..256 {
            remember_visible(&mut visible, id, false);
        }
        assert_eq!(visible.len(), 256);

        remember_visible(&mut visible, 256, true);
        assert!(!visible.contains_key(&256));

        remember_visible(&mut visible, 7, true);
        assert_eq!(visible.len(), 256);
        assert!(visible[&7]);
        assert!(!visible[&8]);
    }

    #[test]
    fn entity_layers_stop_at_sixteen_per_mod() {
        let mut layers = Vec::new();
        for id in 0u32..16 {
            remember_layer(&mut layers, (id, "model"));
        }
        assert_eq!(layers.len(), 16);

        remember_layer(&mut layers, (16, "extra"));
        assert_eq!(layers.len(), 16);
        assert!(
            layers
                .iter()
                .all(|(id, model)| *id < 16 && *model == "model")
        );
    }

    #[test]
    fn entity_glows_stop_at_sixteen_per_mod() {
        let mut glows = Vec::new();
        for id in 0u32..16 {
            remember_layer(
                &mut glows,
                SdkEntityGlow {
                    entity_id: id,
                    texture: "entity/cape".into(),
                    color: None,
                },
            );
        }
        assert_eq!(glows.len(), 16);
        remember_layer(
            &mut glows,
            SdkEntityGlow {
                entity_id: 16,
                texture: "entity/cape".into(),
                color: None,
            },
        );
        assert_eq!(glows.len(), 16);
        assert!(glows.iter().all(|glow| glow.entity_id < 16));
    }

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
