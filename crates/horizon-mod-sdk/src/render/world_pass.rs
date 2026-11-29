use std::sync::Arc;

/// A WGSL pass over the frame before the world is drawn. It takes the clear colour
/// instead of the world's picture, and the game keeps it as the background: the sky,
/// celestial bodies, stars and translucent layers give way while the pass is set.
/// Same source rules as [`super::set_post`]. The game publishes it on each `Mod::frame`.
pub fn set_world_pre(wgsl: &str) {
    if wgsl.len() > crate::__host::POST_SOURCE {
        ::log::warn!(
            "world pass over {} KiB, ignored",
            crate::__host::POST_SOURCE >> 10
        );
        return;
    }
    crate::__host::with(|s| {
        if s.world_pre_source
            .as_ref()
            .is_some_and(|(src, _)| **src == *wgsl)
        {
            return;
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        s.id.hash(&mut h);
        wgsl.hash(&mut h);
        s.world_pre_source = Some((Arc::from(wgsl), h.finish()));
    });
}

/// The 16 parameters of the pass before the world.
pub fn set_world_pre_params(params: &[f32]) {
    let mut p = [0.0; crate::__host::POST_PARAMS];
    for (to, from) in p.iter_mut().zip(params) {
        *to = if from.is_finite() { *from } else { 0.0 };
    }
    crate::__host::with(|s| s.world_pre_params = Some(p));
}

/// Words the pass before the world reads, versioned like [`super::set_data`].
pub fn set_world_pre_data(words: &[u32]) {
    if words.len() > crate::__host::POST_DATA_WORDS {
        ::log::warn!(
            "world pass data over {} KiB, ignored",
            (crate::__host::POST_DATA_WORDS * 4) >> 10
        );
        return;
    }
    crate::__host::with(|s| {
        if s.world_pre_data
            .as_ref()
            .is_some_and(|(d, _)| **d == *words)
        {
            return;
        }
        let version = s.world_pre_data.as_ref().map_or(1, |(_, v)| v + 1);
        s.world_pre_data = Some((Arc::from(words), version));
    });
}

/// Take the pass before the world away and give the sky back.
pub fn clear_world_pre() {
    crate::__host::with(|s| {
        s.world_pre_source = None;
        s.world_pre_params = None;
        s.world_pre_data = None;
    });
}
