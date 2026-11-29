use serde::{Deserialize, Serialize};

/// A shape a mod draws in the world. Coordinates are in blocks, colours are
/// ARGB (`0xAARRGGBB`), and an alpha below 255 blends over the world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum WorldShape {
    /// A line `width` pixels wide.
    Line {
        from: [f64; 3],
        to: [f64; 3],
        color: u32,
        width: f32,
    },
    /// The twelve edges of a box, `width` pixels wide.
    BoxOutline {
        min: [f64; 3],
        max: [f64; 3],
        color: u32,
        width: f32,
    },
    /// The six faces of a box, seen from inside too.
    FilledBox {
        min: [f64; 3],
        max: [f64; 3],
        color: u32,
    },
    /// A beacon's beam `height` blocks up from `base`.
    Beam {
        base: [f64; 3],
        height: u32,
        color: u32,
    },
    /// Text facing the camera, centred on `at`. `scale` 1 is a name tag's size;
    /// with `scale_with_distance` it keeps its size on screen. `background`
    /// adds a name tag's translucent black.
    Text {
        at: [f64; 3],
        text: String,
        color: u32,
        scale: f32,
        scale_with_distance: bool,
        background: bool,
    },
}

/// Longest text a mod may put in the world.
pub const WORLD_TEXT_CHARS: usize = 128;
/// Tallest beam a mod may draw.
pub const WORLD_BEAM_HEIGHT: u32 = 2048;
/// Bounds of a line's width in pixels.
pub const WORLD_WIDTH: std::ops::RangeInclusive<f32> = 0.5..=4.0;
/// Bounds of world text's scale.
pub const WORLD_TEXT_SCALE: std::ops::RangeInclusive<f32> = 0.1..=8.0;

fn finite(points: &[[f64; 3]]) -> bool {
    points.iter().all(|p| p.iter().all(|v| v.is_finite()))
}

/// Draw one shape in the world this frame, like a native mod's
/// `native_world_primitives`. `through_walls` skips the depth test. Call it
/// every frame from `Mod::frame`; each mod is capped at 64 shapes a frame.
/// Non-finite coordinates are refused; widths, scales and lengths are clamped.
/// False when the shape has no finite coordinates.
pub fn world_primitive(shape: WorldShape, through_walls: bool) -> bool {
    let shape = match shape {
        WorldShape::Line {
            from,
            to,
            color,
            width,
        } => {
            if !finite(&[from, to]) {
                return false;
            }
            WorldShape::Line {
                from,
                to,
                color,
                width: if width.is_finite() {
                    width.clamp(*WORLD_WIDTH.start(), *WORLD_WIDTH.end())
                } else {
                    1.0
                },
            }
        }
        WorldShape::BoxOutline {
            min,
            max,
            color,
            width,
        } => {
            if !finite(&[min, max]) {
                return false;
            }
            WorldShape::BoxOutline {
                min,
                max,
                color,
                width: if width.is_finite() {
                    width.clamp(*WORLD_WIDTH.start(), *WORLD_WIDTH.end())
                } else {
                    1.0
                },
            }
        }
        WorldShape::FilledBox { min, max, color } => {
            if !finite(&[min, max]) {
                return false;
            }
            WorldShape::FilledBox { min, max, color }
        }
        WorldShape::Beam {
            base,
            height,
            color,
        } => {
            if !finite(&[base]) {
                return false;
            }
            WorldShape::Beam {
                base,
                height: height.min(WORLD_BEAM_HEIGHT),
                color,
            }
        }
        WorldShape::Text {
            at,
            text,
            color,
            scale,
            scale_with_distance,
            background,
        } => {
            if !finite(&[at]) {
                return false;
            }
            WorldShape::Text {
                at,
                text: text.chars().take(WORLD_TEXT_CHARS).collect(),
                color,
                scale: if scale.is_finite() {
                    scale.clamp(*WORLD_TEXT_SCALE.start(), *WORLD_TEXT_SCALE.end())
                } else {
                    1.0
                },
                scale_with_distance,
                background,
            }
        }
    };
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::WorldPrimitive {
            shape,
            through_walls,
        })
    });
    true
}
