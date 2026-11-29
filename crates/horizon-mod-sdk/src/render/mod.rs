use std::sync::Arc;

/// The hand a first-person pose belongs to.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Main,
    Off,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum UseAnimation {
    None,
    Eat,
    Drink,
    Block,
    Bow,
    Trident,
    Crossbow,
    Spyglass,
    TootHorn,
    Brush,
    Bundle,
    Spear,
}

/// First-person pose values: x, y, z in blocks, pitch, yaw, roll in degrees, scale as a factor.
/// Values outside the game's bounds, or not finite, become the identity.
pub type Pose = [f32; 7];

#[path = "poses.rs"]
mod poses;
pub use poses::*;
#[path = "hand_layers.rs"]
mod hand_layers;
pub use hand_layers::hand_layer;
#[path = "item_layers.rs"]
mod item_layers;
pub use item_layers::held_item_layer;

pub fn set_post(wgsl: &str) {
    if wgsl.len() > crate::__host::POST_SOURCE {
        ::log::warn!(
            "post pass over {} KiB, ignored",
            crate::__host::POST_SOURCE >> 10
        );
        return;
    }
    crate::__host::with(|s| {
        if s.post_source
            .as_ref()
            .is_some_and(|(src, _)| **src == *wgsl)
        {
            return;
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        s.id.hash(&mut h);
        wgsl.hash(&mut h);
        s.post_source = Some((Arc::from(wgsl), h.finish()));
    });
}
pub fn set_params(params: &[f32]) {
    let mut p = [0.0; crate::__host::POST_PARAMS];
    for (to, from) in p.iter_mut().zip(params) {
        *to = if from.is_finite() { *from } else { 0.0 };
    }
    crate::__host::with(|s| s.post_params = Some(p));
}
pub fn clear_post() {
    crate::__host::with(|s| {
        s.post_source = None;
        s.post_params = None;
        s.post_data = None;
    });
}
pub fn set_data(words: &[u32]) {
    if words.len() > crate::__host::POST_DATA_WORDS {
        ::log::warn!(
            "post pass data over {} KiB, ignored",
            (crate::__host::POST_DATA_WORDS * 4) >> 10
        );
        return;
    }
    crate::__host::with(|s| {
        if s.post_data.as_ref().is_some_and(|(d, _)| **d == *words) {
            return;
        }
        let version = s.post_data.as_ref().map_or(1, |(_, v)| v + 1);
        s.post_data = Some((Arc::from(words), version));
    });
}
pub fn shake(strength: f32, seconds: f32) {
    if strength.is_finite() && seconds.is_finite() && strength > 0.0 && seconds > 0.0 {
        crate::__host::with(|s| {
            s.out.push(crate::__host::Output::Shake {
                strength: strength.min(1.0),
                seconds: seconds.min(60.0),
            })
        });
    }
}

/// A WGSL pass over the frame after the first-person hand and before entity outlines
/// and the HUD. Same source rules as [`set_post`].
pub fn set_hand_post(wgsl: &str) {
    if wgsl.len() > crate::__host::POST_SOURCE {
        ::log::warn!(
            "post pass over {} KiB, ignored",
            crate::__host::POST_SOURCE >> 10
        );
        return;
    }
    crate::__host::with(|s| {
        if s.hand_post_source
            .as_ref()
            .is_some_and(|(src, _)| **src == *wgsl)
        {
            return;
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        s.id.hash(&mut h);
        wgsl.hash(&mut h);
        s.hand_post_source = Some((Arc::from(wgsl), h.finish()));
    });
}

/// The 16 parameters of the pass after the hand.
pub fn set_hand_post_params(params: &[f32]) {
    let mut p = [0.0; crate::__host::POST_PARAMS];
    for (to, from) in p.iter_mut().zip(params) {
        *to = if from.is_finite() { *from } else { 0.0 };
    }
    crate::__host::with(|s| s.hand_post_params = Some(p));
}

/// Words the pass after the hand reads, versioned like [`set_data`].
pub fn set_hand_post_data(words: &[u32]) {
    if words.len() > crate::__host::POST_DATA_WORDS {
        ::log::warn!(
            "post pass data over {} KiB, ignored",
            (crate::__host::POST_DATA_WORDS * 4) >> 10
        );
        return;
    }
    crate::__host::with(|s| {
        if s.hand_post_data
            .as_ref()
            .is_some_and(|(d, _)| **d == *words)
        {
            return;
        }
        let version = s.hand_post_data.as_ref().map_or(1, |(_, v)| v + 1);
        s.hand_post_data = Some((Arc::from(words), version));
    });
}

/// Take the pass after the hand away.
pub fn clear_hand_post() {
    crate::__host::with(|s| {
        s.hand_post_source = None;
        s.hand_post_params = None;
        s.hand_post_data = None;
    });
}

#[path = "hud_passes.rs"]
mod hud_passes;
pub use hud_passes::{
    clear_hud_post, clear_hud_pre, clear_translucent, set_hud_post, set_hud_post_data,
    set_hud_post_params, set_hud_pre, set_hud_pre_data, set_hud_pre_params, set_translucent,
    set_translucent_data, set_translucent_params,
};

#[path = "world_pass.rs"]
mod world_pass;
pub use world_pass::{clear_world_pre, set_world_pre, set_world_pre_data, set_world_pre_params};

#[path = "world_primitives.rs"]
mod world_primitives;
pub use world_primitives::*;

#[path = "shader_pack_params.rs"]
mod shader_pack_params;
pub use shader_pack_params::shader_pack_params;

/// Draw a depth-tested outline around one block this frame, in its selection shape.
/// `width` is in pixels, kept between 0.5 and 4. Blocks far from the player are skipped.
pub fn block_highlight(pos: [i32; 3], argb: u32, width: f32) {
    let width = if width.is_finite() {
        width.clamp(0.5, 4.0)
    } else {
        1.0
    };
    crate::__host::with(|s| {
        s.out
            .push(crate::__host::Output::BlockHighlight { pos, argb, width })
    });
}

/// Draw a block light number, a sky light number, or both at one block this frame.
/// Values are clamped to 0..15; no marker is queued when neither is given.
pub fn light_marker(pos: [i32; 3], block: Option<u8>, sky: Option<u8>) {
    let block = block.map(|v| v.min(15));
    let sky = sky.map(|v| v.min(15));
    if block.is_none() && sky.is_none() {
        return;
    }
    crate::__host::with(|s| {
        s.out
            .push(crate::__host::Output::LightMarker { pos, block, sky })
    });
}

/// Override one entity's name tag this frame. `visible` shows or hides it,
/// `text` replaces its words. The mod's own text is cut to 256 characters.
/// A call with neither value does nothing.
pub fn name_tag(entity_id: u32, visible: Option<bool>, text: Option<String>) {
    let text = text.map(|t| {
        t.chars()
            .take(crate::__host::NAME_TAG_CHARS)
            .collect::<String>()
    });
    if visible.is_none() && text.is_none() {
        return;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::NameTag {
            entity_id,
            visible,
            text,
        })
    });
}

/// Spawn one of the mod's own particles in the client's loaded world, like
/// `assets/<namespace>/particles/<path>.json` in its `.hnmod`. `name` is
/// `namespace:path`; `at` and `velocity` must be finite. False when the
/// name is malformed or too long, or a number is not finite.
pub fn particle(name: &str, at: [f64; 3], velocity: [f64; 3]) -> bool {
    let mut parts = name.split(':');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(ns), Some(path), None) if !ns.is_empty() && !path.is_empty() => {}
        _ => return false,
    }
    if name.len() > crate::__host::PARTICLE_NAME_MAX
        || !at.into_iter().chain(velocity).all(f64::is_finite)
    {
        return false;
    }
    let name = name.to_owned();
    crate::__host::with(|s| {
        s.out
            .push(crate::__host::Output::Particle { name, at, velocity })
    });
    true
}

/// Hide or show one particle id from the next spawn on. `name` is `namespace:path` and at most
/// `PARTICLE_NAME_MAX` bytes. `false` stops that particle from spawning, including one this mod
/// spawns itself with [`particle`] in the same frame; a frame without a call shows it again.
/// Particles already in the air stay. False when the name is malformed or too long. Call it
/// every frame from `Mod::frame`.
pub fn particle_visible(name: &str, visible: bool) -> bool {
    let mut parts = name.split(':');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(ns), Some(path), None) if !ns.is_empty() && !path.is_empty() => {}
        _ => return false,
    }
    if name.len() > crate::__host::PARTICLE_NAME_MAX {
        return false;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ParticleVisible(
            name.to_owned(),
            visible,
        ))
    });
    true
}

/// Draw one entity's model bigger or smaller this frame, without changing
/// its size in the world. `scale` is a positive factor clamped to 0.01..100;
/// a non-finite number is ignored, `None` goes back to vanilla's scale.
pub fn entity_scale(entity_id: u32, scale: Option<f32>) {
    let Some(scale) = scale else {
        crate::__host::with(|s| {
            s.out.push(crate::__host::Output::RenderScale {
                entity_id,
                scale: None,
            })
        });
        return;
    };
    if !scale.is_finite() {
        return;
    }
    let scale = scale.clamp(0.01, 100.0);
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::RenderScale {
            entity_id,
            scale: Some(scale),
        })
    });
}

/// Replace one entity's model colour this frame without changing its size,
/// hitbox or state. `color` is `0xAARRGGBB`; the alpha is the model's alpha.
/// Call this every frame from `Mod::frame`; `None` restores vanilla colours.
pub fn entity_tint(entity_id: u32, color: Option<u32>) {
    crate::__host::with(|s| {
        s.out
            .push(crate::__host::Output::EntityTint { entity_id, color })
    });
}

/// Draw one more model layer over an entity this frame, with the entity's pose.
/// `model` is a model name from the active packs, `texture` an overlay texture path.
/// `color` is `0xAARRGGBB`, or `None` for white. Call this every frame from
/// `Mod::frame`; layers stop when the mod stops asking. Up to 16 per mod and frame.
pub fn entity_layer(
    entity_id: u32,
    model: &str,
    texture: &str,
    color: Option<u32>,
    full_bright: bool,
) {
    if model.is_empty()
        || texture.is_empty()
        || model.len() > crate::__host::LAYER_NAME_MAX
        || texture.len() > crate::__host::LAYER_NAME_MAX
    {
        ::log::warn!(
            "entity layer names over {} bytes, ignored",
            crate::__host::LAYER_NAME_MAX
        );
        return;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::EntityLayer {
            entity_id,
            model: model.to_owned(),
            texture: texture.to_owned(),
            color,
            full_bright,
        });
    });
}

/// Draw a glowing layer over one entity's own model this frame. `texture` is
/// an atlas sprite path: its transparent pixels keep the model's own colours.
/// `color` is `0xAARRGGBB`, or `None` for white. The layer is unlit, without
/// changing the world's light. Call this every frame from `Mod::frame`; up to
/// 16 layers per mod and frame, and 64 per entity, are drawn.
pub fn entity_glow(entity_id: u32, texture: &str, color: Option<u32>) {
    if texture.is_empty() || texture.len() > crate::__host::LAYER_NAME_MAX {
        ::log::warn!(
            "entity glow texture name over {} bytes, ignored",
            crate::__host::LAYER_NAME_MAX
        );
        return;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::EntityGlow {
            entity_id,
            texture: texture.to_owned(),
            color,
        });
    });
}
