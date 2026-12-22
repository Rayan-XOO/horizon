//! The `camera_detached` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The value of `Camera.isDetached` for the camera this frame. Return `Some(true)` to have
    /// first-person body mods draw the player's model; `None` leaves the camera type's answer and
    /// asks the next mod. This does not change the camera's position or perspective.
    #[hook(side = "client", contract = "replace", out = "detached")]
    fn camera_detached();
}
