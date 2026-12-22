//! The `block_animate_tick` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The client picked the block `state` at `pos` for a random display
    /// tick (vanilla's `Block.animateTick`, from `ClientLevel.animateTick`):
    /// 667 picks within 16 blocks and 667 within 32 blocks of the player
    /// each client tick (picks in unloaded chunks are skipped, as vanilla
    /// skips them), the same selection vanilla's own block and fluid
    /// animate ticks get, air and stone included. Ambient particles and
    /// sounds on blocks near the player go here, as the mods that mixin
    /// into `Block.animateTick` do: check `state` first and answer fast, it
    /// is asked up to 1,334 times a tick. `random` is a copy of the
    /// client's animate random as that pick found it; drawing from it does
    /// not move vanilla's stream, so listening changes no vanilla particle
    /// or selection. The picks are told after the tick's vanilla animate
    /// ticks, in pick order, with the state each pick found; add particles
    /// with `add_particle` and play sounds through the `ClientHost`.
    /// A screen scene's picks are not told. Client-side only.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla Block.animateTick; NeoForge adds no event, mods mixin into Block.animateTick)"
    )]
    fn block_animate_tick();
}
