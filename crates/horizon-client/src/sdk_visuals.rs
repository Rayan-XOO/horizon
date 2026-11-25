use std::cell::RefCell;
use std::collections::BTreeMap;

thread_local! {
    static SCALES: RefCell<BTreeMap<u32, f32>> = RefCell::new(BTreeMap::new());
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

/// Drop every scale at the start of a frame.
pub fn clear() {
    SCALES.with(|s| s.borrow_mut().clear());
}
