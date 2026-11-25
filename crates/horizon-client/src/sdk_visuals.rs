use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    static SCALES: RefCell<BTreeMap<u32, f32>> = RefCell::new(BTreeMap::new());
    static TINTS: RefCell<BTreeMap<u32, u32>> = RefCell::new(BTreeMap::new());
}

/// One frame's render-only scale for an entity, over the entity's own model scale.
pub fn set(entity_id: u32, scale: f32) {
    SCALES.with(|s| {
        s.borrow_mut().insert(entity_id, scale);
    });
}

/// The scale asked for `entity_id`, or 1 when no mod asked.
pub fn scale(entity_id: u32) -> f32 {
    SCALES.with(|s| s.borrow().get(&entity_id).copied().unwrap_or(1.0))
}

/// One frame's render-only model colour for an entity, as `0xAARRGGBB`.
pub fn set_tint(entity_id: u32, argb: u32) {
    TINTS.with(|t| {
        t.borrow_mut().insert(entity_id, argb);
    });
}

/// The model colour asked for `entity_id`, or `None` for vanilla colours.
pub fn tint(entity_id: u32) -> Option<u32> {
    TINTS.with(|t| t.borrow().get(&entity_id).copied())
}

/// Turn the SDK's `0xAARRGGBB` into the ABGR word the model renderer stores.
pub fn tint_color(argb: u32) -> u32 {
    let (a, r, g, b) = ((argb >> 24) & 255, (argb >> 16) & 255, (argb >> 8) & 255, argb & 255);
    a << 24 | b << 16 | g << 8 | r
}

/// Drop every scale and colour at the start of a frame.
pub fn clear() {
    SCALES.with(|s| s.borrow_mut().clear());
    TINTS.with(|t| t.borrow_mut().clear());
}
