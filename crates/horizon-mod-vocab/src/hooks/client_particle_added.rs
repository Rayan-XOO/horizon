//! The `client_particle_added` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A particle is about to be created on this client, where vanilla's
    /// `ParticleEngine.createParticle` runs: `options` is the particle and its
    /// parameters, `position` where it starts and `velocity` its starting
    /// velocity in blocks a tick (or the provider's own input, as
    /// `add_particle`'s). Set `cancelled` to keep the particle from being
    /// created, as a particle limiter or a "no explosion particles" mod does.
    /// It is asked for every particle the game creates, after the distance
    /// and Particles-setting thinning, so answer fast; a mod's own
    /// `add_particle` is asked too, so spawning from inside the hook asks
    /// again. Particles a mod pushes directly (its controlled particles) and
    /// the vibration signal do not pass through it. `context` is the client's
    /// `LoopContext`: no game is at hand inside the particle engine.
    /// Client-side only.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "cancel",
        context = "loop",
        neoforge = "none (NeoForge has no createParticle event; mods mixin into ParticleEngine.createParticle)",
        cancellable = true,
        target = "horizon_client_render::particles::hooks::native_client_particle_added"
    )]
    fn client_particle_added();
}
