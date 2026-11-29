use std::collections::BTreeMap;

/// Add one mod's pose to what other mods already asked for, keeping the hand's bounds.
pub(super) fn add_pose(to: &mut [f32; 7], from: [f32; 7]) {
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
    let [x, y, z, pitch, yaw, roll, value_scale] = *to;
    *to = [
        add(x, from[0], -16.0, 16.0),
        add(y, from[1], -16.0, 16.0),
        add(z, from[2], -16.0, 16.0),
        add(pitch, from[3], -3600.0, 3600.0),
        add(yaw, from[4], -3600.0, 3600.0),
        add(roll, from[5], -3600.0, 3600.0),
        scale(value_scale, from[6]),
    ];
    *to = crate::game::native_hooks::clamp_pose(*to);
}

pub(super) fn add_part_pose(to: &mut [f32; 9], from: [f32; 9]) {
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

pub(super) fn remember_part_pose<K: Ord>(
    poses: &mut BTreeMap<K, [f32; 9]>,
    key: K,
    pose: [f32; 9],
    cap: usize,
) {
    if poses.len() < cap || poses.contains_key(&key) {
        poses.insert(key, pose);
    }
}

pub(super) fn remember_pose<K: Ord>(
    poses: &mut BTreeMap<K, [f32; 7]>,
    key: K,
    pose: [f32; 7],
    cap: usize,
) {
    if poses.len() < cap || poses.contains_key(&key) {
        poses.insert(key, pose);
    }
}
