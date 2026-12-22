//! Draws what `create_kinetics::rules::gui_textures` lays out: Create's GUI sheets (`assets/create/textures/gui/*.png`, imported
//! from the player's own jar when the package is staged, never committed) as `Blit`s on a mod screen. A sheet that is not in the
//! package (a jar-less dev build) makes `blit` return false, and the screen draws its flat stand-in instead.

use create_kinetics::rules::gui_textures::Blit;
use crate::compat::{Hooks, Host, HudBatch};

struct Draw;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Draw)
}

impl Hooks for Draw {}

/// One blit; false when the sprite is not in the GUI atlas.
pub fn blit(host: &dyn Host, batch: &mut HudBatch, b: &Blit) -> bool {
    match b.tint() {
        Some(tint) => host.sprite_tinted(batch, &b.sprite, b.src, b.dst, tint),
        None => host.sprite(batch, &b.sprite, b.src, b.dst),
    }
}

/// Several blits in order; false when the first is missing (the others are then not tried: a sheet is all or nothing).
pub fn blit_all(host: &dyn Host, batch: &mut HudBatch, blits: &[Blit]) -> bool {
    let mut it = blits.iter();
    let Some(first) = it.next() else { return true };
    if !blit(host, batch, first) {
        return false;
    }
    for b in it {
        blit(host, batch, b);
    }
    true
}
