use std::sync::Arc;

/// A WGSL pass over the frame after the camera effects and just before the HUD.
/// Same source rules as [`super::set_post`]. The game publishes it on each `Mod::frame`.
pub fn set_hud_pre(wgsl: &str) {
    if wgsl.len() > crate::__host::POST_SOURCE {
        ::log::warn!(
            "hud pass over {} KiB, ignored",
            crate::__host::POST_SOURCE >> 10
        );
        return;
    }
    crate::__host::with(|s| {
        if s.hud_pre_source
            .as_ref()
            .is_some_and(|(src, _)| **src == *wgsl)
        {
            return;
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        s.id.hash(&mut h);
        wgsl.hash(&mut h);
        s.hud_pre_source = Some((Arc::from(wgsl), h.finish()));
    });
}

/// The 16 parameters of the pass before the HUD.
pub fn set_hud_pre_params(params: &[f32]) {
    let mut p = [0.0; crate::__host::POST_PARAMS];
    for (to, from) in p.iter_mut().zip(params) {
        *to = if from.is_finite() { *from } else { 0.0 };
    }
    crate::__host::with(|s| s.hud_pre_params = Some(p));
}

/// Words the pass before the HUD reads, versioned like [`super::set_data`].
pub fn set_hud_pre_data(words: &[u32]) {
    if words.len() > crate::__host::POST_DATA_WORDS {
        ::log::warn!(
            "hud pass data over {} KiB, ignored",
            (crate::__host::POST_DATA_WORDS * 4) >> 10
        );
        return;
    }
    crate::__host::with(|s| {
        if s.hud_pre_data.as_ref().is_some_and(|(d, _)| **d == *words) {
            return;
        }
        let version = s.hud_pre_data.as_ref().map_or(1, |(_, v)| v + 1);
        s.hud_pre_data = Some((Arc::from(words), version));
    });
}

/// Take the pass before the HUD away.
pub fn clear_hud_pre() {
    crate::__host::with(|s| {
        s.hud_pre_source = None;
        s.hud_pre_params = None;
        s.hud_pre_data = None;
    });
}

/// A WGSL pass over the frame after the HUD and menus have drawn. Same source rules
/// as [`super::set_post`]. Under HDR it draws on the layered HUD target, before presentation,
/// so it keeps the frame's light. The game publishes it on each `Mod::frame`.
pub fn set_hud_post(wgsl: &str) {
    if wgsl.len() > crate::__host::POST_SOURCE {
        ::log::warn!(
            "hud pass over {} KiB, ignored",
            crate::__host::POST_SOURCE >> 10
        );
        return;
    }
    crate::__host::with(|s| {
        if s.hud_post_source
            .as_ref()
            .is_some_and(|(src, _)| **src == *wgsl)
        {
            return;
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        s.id.hash(&mut h);
        wgsl.hash(&mut h);
        s.hud_post_source = Some((Arc::from(wgsl), h.finish()));
    });
}

/// The 16 parameters of the pass after the HUD.
pub fn set_hud_post_params(params: &[f32]) {
    let mut p = [0.0; crate::__host::POST_PARAMS];
    for (to, from) in p.iter_mut().zip(params) {
        *to = if from.is_finite() { *from } else { 0.0 };
    }
    crate::__host::with(|s| s.hud_post_params = Some(p));
}

/// Words the pass after the HUD reads, versioned like [`super::set_data`].
pub fn set_hud_post_data(words: &[u32]) {
    if words.len() > crate::__host::POST_DATA_WORDS {
        ::log::warn!(
            "hud pass data over {} KiB, ignored",
            (crate::__host::POST_DATA_WORDS * 4) >> 10
        );
        return;
    }
    crate::__host::with(|s| {
        if s.hud_post_data.as_ref().is_some_and(|(d, _)| **d == *words) {
            return;
        }
        let version = s.hud_post_data.as_ref().map_or(1, |(_, v)| v + 1);
        s.hud_post_data = Some((Arc::from(words), version));
    });
}

/// Take the pass after the HUD away.
pub fn clear_hud_post() {
    crate::__host::with(|s| {
        s.hud_post_source = None;
        s.hud_post_params = None;
        s.hud_post_data = None;
    });
}

/// A WGSL pass over the frame after translucent terrain, particles and weather have drawn,
/// before the hand. Same source rules as [`super::set_post`].
pub fn set_translucent(wgsl: &str) {
    if wgsl.len() > crate::__host::POST_SOURCE {
        ::log::warn!(
            "translucent pass over {} KiB, ignored",
            crate::__host::POST_SOURCE >> 10
        );
        return;
    }
    crate::__host::with(|s| {
        if s.translucent_source
            .as_ref()
            .is_some_and(|(src, _)| **src == *wgsl)
        {
            return;
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        s.id.hash(&mut h);
        wgsl.hash(&mut h);
        s.translucent_source = Some((Arc::from(wgsl), h.finish()));
    });
}

/// The 16 parameters of the pass after translucent terrain.
pub fn set_translucent_params(params: &[f32]) {
    let mut p = [0.0; crate::__host::POST_PARAMS];
    for (to, from) in p.iter_mut().zip(params) {
        *to = if from.is_finite() { *from } else { 0.0 };
    }
    crate::__host::with(|s| s.translucent_params = Some(p));
}

/// Words the pass after translucent terrain reads, versioned like [`super::set_data`].
pub fn set_translucent_data(words: &[u32]) {
    if words.len() > crate::__host::POST_DATA_WORDS {
        ::log::warn!(
            "translucent pass data over {} KiB, ignored",
            (crate::__host::POST_DATA_WORDS * 4) >> 10
        );
        return;
    }
    crate::__host::with(|s| {
        if s.translucent_data
            .as_ref()
            .is_some_and(|(d, _)| **d == *words)
        {
            return;
        }
        let version = s.translucent_data.as_ref().map_or(1, |(_, v)| v + 1);
        s.translucent_data = Some((Arc::from(words), version));
    });
}

/// Take the pass after translucent terrain away.
pub fn clear_translucent() {
    crate::__host::with(|s| {
        s.translucent_source = None;
        s.translucent_params = None;
        s.translucent_data = None;
    });
}
