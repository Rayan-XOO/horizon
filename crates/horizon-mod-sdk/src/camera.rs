//! Local view and camera controls. Angles are in Minecraft degrees.
use crate::{__host, wire};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Perspective {
    FirstPerson,
    ThirdPersonBack,
    ThirdPersonFront,
}

/// The most recently rendered world camera, before view bob and hurt tilt.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub position: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    pub perspective: Perspective,
    /// Distance to the camera anchor in third person, after collision clipping.
    pub third_person_distance: Option<f32>,
    /// Local player's remaining hurt animation, in ticks.
    pub hurt_ticks: u32,
    /// Direction of the hurt animation, in degrees.
    pub hurt_yaw: f32,
}

#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Change {
    Angles { yaw: f32, pitch: f32 },
    Look { yaw: f32, pitch: f32 },
    Fov(f32),
    Distance(f32),
    Perspective(Perspective),
    HurtScale(f32),
}

impl Change {
    #[doc(hidden)]
    pub fn valid(self) -> bool {
        match self {
            Self::Angles { yaw, pitch } | Self::Look { yaw, pitch } => {
                yaw.is_finite() && (-90.0..=90.0).contains(&pitch)
            }
            Self::Fov(fov) => (1.0..=179.0).contains(&fov),
            Self::Distance(distance) => (0.0..=1024.0).contains(&distance),
            Self::HurtScale(scale) => (0.0..=4.0).contains(&scale),
            Self::Perspective(_) => true,
        }
    }
}

fn ask(change: Change) -> bool {
    if !change.valid() {
        return false;
    }
    __host::with(|s| s.out.push(__host::Output::Camera(change)));
    true
}

/// The previous world frame, or None before a world frame is available.
pub fn get() -> Option<State> {
    wire::lookup(wire::CAMERA_READ, &()).flatten()
}

/// Sets absolute world camera angles for this frame. Call from `Mod::frame`.
/// Player aim and the first-person hand follow the player.
pub fn set_angles(yaw: f32, pitch: f32) -> bool {
    ask(Change::Angles { yaw, pitch })
}

/// Turns the local player to absolute angles in play. Vehicle turn limits apply.
pub fn look(yaw: f32, pitch: f32) -> bool {
    ask(Change::Look { yaw, pitch })
}

/// Sets the world field of view this frame, 1..=179 degrees.
pub fn set_fov(degrees: f32) -> bool {
    ask(Change::Fov(degrees))
}

/// Sets maximum third-person distance this frame, 0..=1024 blocks.
/// The camera still clips against the world.
pub fn set_third_person_distance(blocks: f32) -> bool {
    ask(Change::Distance(blocks))
}

/// Switches the player's perspective, like F5. Persists until changed again.
pub fn set_perspective(perspective: Perspective) {
    ask(Change::Perspective(perspective));
}

/// Multiplies the damage tilt setting by 0..=4 this frame. Zero disables
/// damage tilt. The separate death roll uses its usual animation.
pub fn set_hurt_scale(scale: f32) -> bool {
    ask(Change::HurtScale(scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_overrides_accept_supported_values_and_reject_invalid_angles_and_fov() {
        assert!(set_angles(-120.0, 30.0));
        assert!(set_fov(45.0));
        assert!(set_hurt_scale(0.0));
        assert!(!look(10.0, 91.0));
        assert!(!set_fov(f32::NAN));
        assert_eq!(
            __host::with(|s| std::mem::take(&mut s.out)),
            [
                __host::Output::Camera(Change::Angles {
                    yaw: -120.0,
                    pitch: 30.0,
                }),
                __host::Output::Camera(Change::Fov(45.0)),
                __host::Output::Camera(Change::HurtScale(0.0)),
            ]
        );
    }
}
