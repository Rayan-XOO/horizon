//! Frame-local world shapes asked for by SDK mods. They go through the same
//! engine path as `native_world_primitives`, without a new wgpu pass.

use super::Game;
use crate::world_primitives::{
    PrimitiveShape, WorldPrimitive as NativeWorldPrimitive, WorldPrimitives,
};
use horizon_mod_sdk::render;
use std::{cell::RefCell, collections::HashMap};

const WORLD_PRIMITIVES_PER_MOD: usize = 64;

thread_local! {
    static SHAPES: RefCell<HashMap<String, Vec<NativeWorldPrimitive>>> = RefCell::new(HashMap::new());
}

/// Keep one shape from a running mod in this window. Refuse non-finite
/// coordinates and clamp the rest, including the budget for that mod.
pub(super) fn queue(game: &Game<'_>, id: &str, shape: render::WorldShape, through_walls: bool) {
    if !game.native_window() || !super::with_mod(id, |m| m.started == Some(true)).unwrap_or(false) {
        return;
    }
    let Some(shape) = sdk_world_shape(shape) else {
        return;
    };
    SHAPES.with(|s| {
        let mut shapes = s.borrow_mut();
        let list = shapes.entry(id.to_owned()).or_default();
        if list.len() < WORLD_PRIMITIVES_PER_MOD {
            list.push(NativeWorldPrimitive {
                shape,
                through_walls,
            });
        }
    });
}

/// Shapes last one frame only.
pub(super) fn clear() {
    SHAPES.with(|s| s.borrow_mut().clear());
}

/// Hand this frame's shapes to the renderer, taking them out of the queue.
pub(in crate::game) fn draw(out: &mut WorldPrimitives) {
    SHAPES.with(|s| {
        for list in s.borrow_mut().values_mut() {
            for primitive in list.drain(..) {
                out.push(primitive.shape).through_walls = primitive.through_walls;
            }
        }
    });
}

/// An SDK shape becomes the same world geometry the native hook draws. Bounds
/// are checked again here: a mod may be old, or a bundle may change the answer.
fn sdk_world_shape(shape: render::WorldShape) -> Option<PrimitiveShape> {
    let finite = |at: [f64; 3]| at.iter().all(|v| v.is_finite());
    let width = |width: f32| {
        if width.is_finite() {
            width.clamp(*render::WORLD_WIDTH.start(), *render::WORLD_WIDTH.end())
        } else {
            1.0
        }
    };
    Some(match shape {
        render::WorldShape::Line {
            from,
            to,
            color,
            width: w,
        } => {
            if !finite(from) || !finite(to) {
                return None;
            }
            PrimitiveShape::Line {
                from,
                to,
                color,
                width: width(w),
            }
        }
        render::WorldShape::BoxOutline {
            min,
            max,
            color,
            width: w,
        } => {
            if !finite(min) || !finite(max) {
                return None;
            }
            PrimitiveShape::BoxOutline {
                min,
                max,
                color,
                width: width(w),
            }
        }
        render::WorldShape::FilledBox { min, max, color } => {
            if !finite(min) || !finite(max) {
                return None;
            }
            PrimitiveShape::FilledBox { min, max, color }
        }
        render::WorldShape::Beam {
            base,
            height,
            color,
        } => {
            if !finite(base) {
                return None;
            }
            PrimitiveShape::Beam {
                base,
                height: height.min(render::WORLD_BEAM_HEIGHT),
                color,
            }
        }
        render::WorldShape::Text {
            at,
            text,
            color,
            scale,
            scale_with_distance,
            background,
        } => {
            if !finite(at) {
                return None;
            }
            PrimitiveShape::Text {
                at,
                text: text.chars().take(render::WORLD_TEXT_CHARS).collect(),
                color,
                scale: if scale.is_finite() {
                    scale.clamp(
                        *render::WORLD_TEXT_SCALE.start(),
                        *render::WORLD_TEXT_SCALE.end(),
                    )
                } else {
                    1.0
                },
                scale_with_distance,
                background,
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::sdk_world_shape;
    use horizon_mod_sdk::render::WorldShape;

    #[test]
    fn sdk_world_shapes_are_converted_and_bounded() {
        assert_eq!(
            sdk_world_shape(WorldShape::Line {
                from: [1.0, 2.0, 3.0],
                to: [4.0, 5.0, 6.0],
                color: 0xffff_0000,
                width: 99.0,
            }),
            Some(super::PrimitiveShape::Line {
                from: [1.0, 2.0, 3.0],
                to: [4.0, 5.0, 6.0],
                color: 0xffff_0000,
                width: 4.0,
            })
        );
        assert!(
            sdk_world_shape(WorldShape::FilledBox {
                min: [f64::NAN; 3],
                max: [1.0; 3],
                color: 0xffff_ffff,
            })
            .is_none()
        );
        assert_eq!(
            sdk_world_shape(WorldShape::Text {
                at: [0.0; 3],
                text: "x".repeat(200),
                color: 0xffffffff,
                scale: f32::INFINITY,
                scale_with_distance: true,
                background: true,
            }),
            Some(super::PrimitiveShape::Text {
                at: [0.0; 3],
                text: "x".repeat(horizon_mod_sdk::render::WORLD_TEXT_CHARS),
                color: 0xffffffff,
                scale: 1.0,
                scale_with_distance: true,
                background: true,
            })
        );
    }

    #[test]
    fn queued_shapes_are_drawn_once_and_capped_per_mod() {
        use crate::world_primitives::WorldPrimitives;

        super::clear();
        let line = WorldShape::Line {
            from: [0.0; 3],
            to: [1.0; 3],
            color: 0xffff_ffff,
            width: 1.0,
        };
        super::SHAPES.with(|s| {
            let mut shapes = s.borrow_mut();
            let list = shapes.entry("mymod".to_owned()).or_default();
            for _ in 0..70 {
                if list.len() < super::WORLD_PRIMITIVES_PER_MOD {
                    list.push(super::NativeWorldPrimitive {
                        shape: super::sdk_world_shape(line.clone()).unwrap(),
                        through_walls: true,
                    });
                }
            }
        });
        let mut out = WorldPrimitives::default();
        super::draw(&mut out);
        assert_eq!(out.len(), super::WORLD_PRIMITIVES_PER_MOD);
        assert!(out.iter().all(|p| p.through_walls));
        super::draw(&mut out);
        assert_eq!(out.len(), super::WORLD_PRIMITIVES_PER_MOD);
    }
}
