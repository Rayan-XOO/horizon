//! Mods' post-processing passes (mod ABI 4, `render` in horizon-mod-sdk): each mod's WGSL fragment shader, after
//! the prelude (`sdk_post/prelude.wgsl`), drawn over the world once it is drawn, before the hand and the HUD, reading
//! a copy of the world's picture and its depth, the frame's camera, the mod's 16 parameters and its data words, and
//! optionally the block sprite arrays. A second pass per mod (`set_hand`) draws after the hand, before outlines and
//! post effects. A third pass per mod (`set_hud_pre`) draws after the screen effects, just before the HUD's own
//! backdrop is kept. A fourth pass per mod (`set_hud_post`) draws after the HUD and menus, on the layered HUD
//! target under HDR. A fifth pass per mod (`set_translucent`) draws over translucent terrain, particles and
//! weather, before the hand. A sixth pass per mod (`set_world_pre`) draws before the world, taking the clear
//! colour as its background and keeping the game's sky away while it is set. The order is fixed: sixth pass,
//! world, first pass, translucent layers, fifth pass, hand, second pass, outlines, post effects, screen effects,
//! third pass, HUD, fourth pass. Any mod ships its own
//! shaders this way; the game needs no change for a new one.
//!
//! Ported from Stink-O/orbital-laser v0.5.10 (MIT, Copyright (c) 2026 Stink-O): native/engine-shim/post_hooks.rs and
//! mod_post.rs (the Stink-O/horizon fork's gfx/mod_post.rs), made to hold a pass for each mod.

pub mod pass;

use pass::{FrameUniform, ModPost};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// What the game thread hands the renderer: the pass's source and its version, its parameters, its data and the
/// data's version, and the time of day (0 sunrise, 0.25 noon) at the last tick.
#[derive(Clone)]
pub struct Pass {
    pub source: Arc<str>,
    pub version: u64,
    pub params: [f32; 16],
    pub data: Option<(Arc<[u32]>, u64)>,
    pub day_time: u64,
}

/// What the pass reads of the frame being drawn, as the fork's `draw_frame` read it.
#[derive(Clone, Copy)]
struct Captured {
    yaw: f32,
    pitch: f32,
    fov_degrees: f32,
    bob: glam::Mat4,
    spin: glam::Mat4,
    depth_far: f32,
    distance: f32,
    sun_angle: f32,
    sky_color: [f32; 3],
    fog_color: [f32; 4],
    partial_tick: f32,
    title: bool,
}

/// Each mod's pass, by mod id: one over the world, one after the hand, one before the HUD, one after it.
static PASSES: Mutex<BTreeMap<String, Pass>> = Mutex::new(BTreeMap::new());
static HAND_PASSES: Mutex<BTreeMap<String, Pass>> = Mutex::new(BTreeMap::new());
static HUD_PASSES: Mutex<BTreeMap<String, Pass>> = Mutex::new(BTreeMap::new());
static HUD_POST_PASSES: Mutex<BTreeMap<String, Pass>> = Mutex::new(BTreeMap::new());
static TRANSLUCENT_PASSES: Mutex<BTreeMap<String, Pass>> = Mutex::new(BTreeMap::new());
static WORLD_PRE_PASSES: Mutex<BTreeMap<String, Pass>> = Mutex::new(BTreeMap::new());
static CAPTURED: Mutex<Option<Captured>> = Mutex::new(None);
/// Each mod's drawer, by mod id.
static DRAWERS: Mutex<BTreeMap<String, Drawer>> = Mutex::new(BTreeMap::new());

/// The renderer's side: the fork's `ModPost` for the target's format, and the copy of the world's picture it reads.
struct Drawer {
    format: wgpu::TextureFormat,
    post: ModPost,
    input: Option<(
        [u32; 2],
        wgpu::TextureFormat,
        wgpu::Texture,
        wgpu::TextureView,
    )>,
}

/// The game thread: mod `id`'s pass to draw from the next frame on, or none.
pub fn set(id: &str, pass: Option<Pass>) {
    if let Ok(mut p) = PASSES.lock() {
        match pass {
            Some(pass) => {
                p.insert(id.to_owned(), pass);
            }
            None => {
                p.remove(id);
            }
        }
    }
}

/// The game thread: mod `id`'s pass over the frame after the hand, or none.
pub fn set_hand(id: &str, pass: Option<Pass>) {
    if let Ok(mut p) = HAND_PASSES.lock() {
        match pass {
            Some(pass) => {
                p.insert(id.to_owned(), pass);
            }
            None => {
                p.remove(id);
            }
        }
    }
}

/// The game thread: mod `id`'s pass over the frame just before the HUD, or none.
pub fn set_hud_pre(id: &str, pass: Option<Pass>) {
    if let Ok(mut p) = HUD_PASSES.lock() {
        match pass {
            Some(pass) => {
                p.insert(id.to_owned(), pass);
            }
            None => {
                p.remove(id);
            }
        }
    }
}

/// The game thread: mod `id`'s pass over the frame after the HUD, or none.
pub fn set_hud_post(id: &str, pass: Option<Pass>) {
    if let Ok(mut p) = HUD_POST_PASSES.lock() {
        match pass {
            Some(pass) => {
                p.insert(id.to_owned(), pass);
            }
            None => {
                p.remove(id);
            }
        }
    }
}

/// The game thread: mod `id`'s pass over the frame after translucent terrain, or none.
pub fn set_translucent(id: &str, pass: Option<Pass>) {
    if let Ok(mut p) = TRANSLUCENT_PASSES.lock() {
        match pass {
            Some(pass) => {
                p.insert(id.to_owned(), pass);
            }
            None => {
                p.remove(id);
            }
        }
    }
}

/// The game thread: mod `id`'s pass over the frame before the world, or none.
pub fn set_world_pre(id: &str, pass: Option<Pass>) {
    if let Ok(mut p) = WORLD_PRE_PASSES.lock() {
        match pass {
            Some(pass) => {
                p.insert(id.to_owned(), pass);
            }
            None => {
                p.remove(id);
            }
        }
    }
}

/// Whether any mod has a pass.
pub fn active() -> bool {
    PASSES.lock().is_ok_and(|p| !p.is_empty())
        || HAND_PASSES.lock().is_ok_and(|p| !p.is_empty())
        || HUD_PASSES.lock().is_ok_and(|p| !p.is_empty())
        || HUD_POST_PASSES.lock().is_ok_and(|p| !p.is_empty())
        || TRANSLUCENT_PASSES.lock().is_ok_and(|p| !p.is_empty())
        || WORLD_PRE_PASSES.lock().is_ok_and(|p| !p.is_empty())
}

/// At the start of `Renderer::render`: what the passes read of this frame.
pub fn capture(frame: &crate::gfx::Frame<'_>) {
    // the fog colour as `draw_frame` works it out for the world's globals
    let fog_color = if let Some(f) = &frame.fog {
        f.color
    } else if frame.underwater {
        [
            frame.water_fog[0],
            frame.water_fog[1],
            frame.water_fog[2],
            1.0,
        ]
    } else {
        [
            frame.sky.fog_color[0],
            frame.sky.fog_color[1],
            frame.sky.fog_color[2],
            1.0,
        ]
    };
    let captured = Captured {
        yaw: frame.yaw,
        pitch: frame.pitch,
        fov_degrees: frame.fov_degrees,
        bob: frame.bob,
        spin: frame.spin,
        depth_far: frame.depth_far,
        distance: frame.distance,
        sun_angle: frame.sky.sun_angle,
        sky_color: frame.sky.sky_color,
        fog_color,
        partial_tick: frame.weather_time.values[2],
        title: frame.title,
    };
    if let Ok(mut c) = CAPTURED.lock() {
        *c = Some(captured);
    }
}

/// `native_render_needs`: the world's depth, while a pass is set.
pub fn needs(needs: &mut crate::gfx::native_render::RenderNeeds) {
    if active() {
        needs.world_depth = true;
    }
}

/// The picture a pass draws over: the world's, or the frame after the hand.
struct Surface<'a> {
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    encoder: &'a mut wgpu::CommandEncoder,
    color: &'a wgpu::Texture,
    color_view: &'a wgpu::TextureView,
    color_format: wgpu::TextureFormat,
    size: [u32; 2],
    depth: &'a wgpu::TextureView,
    depth_size: [u32; 2],
    camera: glam::DVec3,
    /// Only the world pass has the block sprite arrays.
    sprites: Option<&'a crate::gfx::native_render::BlockSpriteArrays<'a>>,
}

fn passes(map: &Mutex<BTreeMap<String, Pass>>) -> Vec<(String, Pass)> {
    map.lock()
        .map(|p| p.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default()
}

/// `native_world_pre`: the pass over the frame before the world. Its picture becomes the
/// background the world draws over, so the game gives up its sky while it runs.
pub fn draw_world_pre(pre: &mut crate::gfx::native_render::WorldPreDrawn<'_>) {
    let passes = passes(&WORLD_PRE_PASSES);
    if passes.is_empty() {
        return;
    }
    let Some(frame) = CAPTURED.lock().ok().and_then(|c| *c) else {
        return;
    };
    if frame.title {
        return;
    }
    let Ok(mut drawers) = DRAWERS.lock() else {
        return;
    };
    let mut surface = Surface {
        device: pre.device,
        queue: pre.queue,
        encoder: &mut *pre.encoder,
        color: pre.color,
        color_view: pre.color_view,
        color_format: pre.color_format,
        size: pre.size,
        depth: pre.depth,
        depth_size: pre.size,
        camera: pre.camera,
        sprites: None,
    };
    run_passes(&mut surface, &mut drawers, &passes, &frame);
    pre.skip_sky = true;
}

/// `native_world_drawn`: the pass over the world.
pub fn draw(world: &mut crate::gfx::native_render::WorldDrawn<'_>) {
    let passes = passes(&PASSES);
    if passes.is_empty() {
        return;
    }
    let Some(frame) = CAPTURED.lock().ok().and_then(|c| *c) else {
        return;
    };
    if frame.title {
        return;
    }
    let Ok(mut drawers) = DRAWERS.lock() else {
        return;
    };
    let mut surface = Surface {
        device: world.device,
        queue: world.queue,
        encoder: &mut *world.encoder,
        color: world.color,
        color_view: world.color_view,
        color_format: world.color_format,
        size: world.size,
        depth: world.depth,
        depth_size: world.depth_size,
        camera: world.camera,
        sprites: Some(&world.block_sprites),
    };
    run_passes(&mut surface, &mut drawers, &passes, &frame);
}

/// `native_hand_drawn`: the pass over the frame with the first-person hand in it.
pub fn draw_hand(hand: &mut crate::gfx::native_render::HandDrawn<'_>) {
    let passes = passes(&HAND_PASSES);
    if passes.is_empty() {
        return;
    }
    let Some(frame) = CAPTURED.lock().ok().and_then(|c| *c) else {
        return;
    };
    if frame.title {
        return;
    }
    let Ok(mut drawers) = DRAWERS.lock() else {
        return;
    };
    let mut surface = Surface {
        device: hand.device,
        queue: hand.queue,
        encoder: &mut *hand.encoder,
        color: hand.color,
        color_view: hand.color_view,
        color_format: hand.color_format,
        size: hand.size,
        depth: hand.depth,
        depth_size: hand.size,
        camera: hand.camera,
        sprites: None,
    };
    run_passes(&mut surface, &mut drawers, &passes, &frame);
}

/// `native_hud_post`: the pass over the frame after the HUD and menus.
pub fn draw_hud_post(hud: &mut crate::gfx::native_render::HudPostDrawn<'_>) {
    let passes = passes(&HUD_POST_PASSES);
    if passes.is_empty() {
        return;
    }
    let Some(frame) = CAPTURED.lock().ok().and_then(|c| *c) else {
        return;
    };
    if frame.title {
        return;
    }
    let Ok(mut drawers) = DRAWERS.lock() else {
        return;
    };
    let mut surface = Surface {
        device: hud.device,
        queue: hud.queue,
        encoder: &mut *hud.encoder,
        color: hud.color,
        color_view: hud.color_view,
        color_format: hud.color_format,
        size: hud.size,
        depth: hud.depth,
        depth_size: hud.size,
        camera: hud.camera,
        sprites: None,
    };
    run_passes(&mut surface, &mut drawers, &passes, &frame);
}

/// `native_hud_pre`: the pass over the frame after the camera effects, before the HUD.
pub fn draw_hud_pre(hud: &mut crate::gfx::native_render::HudPreDrawn<'_>) {
    let passes = passes(&HUD_PASSES);
    if passes.is_empty() {
        return;
    }
    let Some(frame) = CAPTURED.lock().ok().and_then(|c| *c) else {
        return;
    };
    if frame.title {
        return;
    }
    let Ok(mut drawers) = DRAWERS.lock() else {
        return;
    };
    let mut surface = Surface {
        device: hud.device,
        queue: hud.queue,
        encoder: &mut *hud.encoder,
        color: hud.color,
        color_view: hud.color_view,
        color_format: hud.color_format,
        size: hud.size,
        depth: hud.depth,
        depth_size: hud.size,
        camera: hud.camera,
        sprites: None,
    };
    run_passes(&mut surface, &mut drawers, &passes, &frame);
}

/// `native_translucent_drawn`: the pass over the frame after translucent terrain.
pub fn draw_translucent(translucent: &mut crate::gfx::native_render::TranslucentDrawn<'_>) {
    let passes = passes(&TRANSLUCENT_PASSES);
    if passes.is_empty() {
        return;
    }
    let Some(frame) = CAPTURED.lock().ok().and_then(|c| *c) else {
        return;
    };
    if frame.title {
        return;
    }
    let Ok(mut drawers) = DRAWERS.lock() else {
        return;
    };
    let mut surface = Surface {
        device: translucent.device,
        queue: translucent.queue,
        encoder: &mut *translucent.encoder,
        color: translucent.color,
        color_view: translucent.color_view,
        color_format: translucent.color_format,
        size: translucent.size,
        depth: translucent.depth,
        depth_size: translucent.size,
        camera: translucent.camera,
        sprites: None,
    };
    run_passes(&mut surface, &mut drawers, &passes, &frame);
}

fn run_passes(
    surface: &mut Surface<'_>,
    drawers: &mut BTreeMap<String, Drawer>,
    passes: &[(String, Pass)],
    frame: &Captured,
) {
    // Each pass reads the frame through a copy of its target. A swapchain that does not offer COPY_SRC (many
    // Android phones) cannot be copied from, and wgpu treats the copy as a fatal validation error, so the passes
    // stay off there, as the game's own post effects do (`GameRenderer.applyPostEffects` in gfx.rs).
    if !surface.color.usage().contains(wgpu::TextureUsages::COPY_SRC) {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            log::warn!(
                "mod post passes are off: this device's frame cannot be copied (no COPY_SRC on {:?})",
                surface.color.usage()
            )
        });
        return;
    }
    drawers.retain(|id, _| passes.iter().any(|(p, _)| p == id));
    for (id, pass) in passes {
        let drawer = drawers.entry(id.clone()).or_insert_with(|| Drawer {
            format: surface.color_format,
            post: ModPost::new(surface.device, surface.color_format),
            input: None,
        });
        if drawer.format != surface.color_format {
            *drawer = Drawer {
                format: surface.color_format,
                post: ModPost::new(surface.device, surface.color_format),
                input: None,
            };
        }
        draw_one(surface, id, pass, frame, drawer);
    }
}

fn draw_one(
    surface: &mut Surface<'_>,
    id: &str,
    pass: &Pass,
    frame: &Captured,
    drawer: &mut Drawer,
) {
    // The block sprite arrays (the fork's capability `atlas`), bindings 8 to 16, sampled sharp as the fork's terrain
    // sampler did: upstream's `WorldDrawn::block_sprites`. The pass after the hand has no terrain to read.
    if let Some(sprites) = surface.sprites {
        drawer.post.set_atlas(sprites.views, sprites.nearest);
    }
    // (a strike's frame waits for its pass; the frame that builds it ahead, its parameters all nothing, doesn't)
    let strike = pass.params.iter().any(|&p| p != 0.0);
    if !drawer
        .post
        .prepare(surface.device, pass.version, &pass.source, true, strike)
    {
        return;
    }
    let size = surface.size;
    if surface.depth_size != size {
        // (a world drawn at a lower render scale: the prelude samples depth by uv, so the pass still lines up; a pass
        // reading depth texel by texel at the picture's size reads it a little off)
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            log::info!(
                "[mod {id}] the frame draws at {:?} under a {:?} picture",
                surface.depth_size,
                size
            )
        });
    }
    if drawer
        .input
        .as_ref()
        .is_none_or(|(s, f, _, _)| *s != size || *f != surface.color_format)
    {
        let texture = surface.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("mod post pass input"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: surface.color.format(),
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[surface.color_format],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(surface.color_format),
            ..Default::default()
        });
        drawer.input = Some((size, surface.color_format, texture, view));
    }
    let (_, _, input, input_view) = drawer.input.as_ref().expect("made above");
    surface.encoder.copy_texture_to_texture(
        surface.color.as_image_copy(),
        input.as_image_copy(),
        wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
    );
    // The fork's uniform (gfx.rs, the mod pass): the bob's turn in `view`, its shift in `camera_position`, the
    // portal and Nausea skew in the projection.
    let aspect = size[0] as f32 / size[1].max(1) as f32;
    let turn = glam::Mat4::from_mat3(glam::Mat3::from_mat4(frame.bob));
    let view = turn * crate::camera::view_matrix(frame.yaw, frame.pitch);
    let projection = glam::Mat4::perspective_rh(
        frame.fov_degrees.to_radians(),
        aspect,
        frame.depth_far,
        0.05,
    ) * frame.spin;
    let eye = view
        .inverse()
        .transform_point3(-frame.bob.w_axis.truncate());
    let sun_angle = frame.sun_angle.to_radians();
    let sun = glam::Vec3::new(0.0, sun_angle.cos(), -sun_angle.sin());
    let sky = frame.sky_color;
    let day_fraction = ((pass.day_time % 24_000) as f32 + frame.partial_tick) / 24_000.0;
    let mut uniform = FrameUniform {
        view: view.to_cols_array_2d(),
        projection: projection.to_cols_array_2d(),
        inverse_view: view.inverse().to_cols_array_2d(),
        inverse_projection: projection.inverse().to_cols_array_2d(),
        camera_position: [
            (surface.camera.x + f64::from(eye.x)) as f32,
            (surface.camera.y + f64::from(eye.y)) as f32,
            (surface.camera.z + f64::from(eye.z)) as f32,
            0.0,
        ],
        // (what the f32 camera position leaves out: its rounding, far from the world's origin)
        camera_rest: {
            let at = [
                surface.camera.x + f64::from(eye.x),
                surface.camera.y + f64::from(eye.y),
                surface.camera.z + f64::from(eye.z),
            ];
            let rest = |v: f64| (v - f64::from(v as f32)) as f32;
            [rest(at[0]), rest(at[1]), rest(at[2]), 0.0]
        },
        time: [0.0, 0.0, day_fraction, frame.partial_tick],
        sun: [sun.x, sun.y, sun.z, sun_angle],
        sky_color: [sky[0], sky[1], sky[2], 1.0],
        fog_color: frame.fog_color,
        view_params: [
            0.05,
            frame.depth_far,
            frame.distance,
            frame.fov_degrees.to_radians(),
        ],
        ..Default::default()
    };
    for (to, from) in uniform.mod_params.iter_mut().zip(pass.params.chunks(4)) {
        to.copy_from_slice(from);
    }
    let data = pass.data.as_ref().map(|(d, v)| (&d[..], *v));
    drawer.post.set_data(surface.device, surface.queue, data);
    drawer.post.run(
        surface.device,
        surface.queue,
        &mut *surface.encoder,
        input_view,
        surface.depth,
        size,
        uniform,
        surface.color_view,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(map: &Mutex<BTreeMap<String, Pass>>, id: &str) -> bool {
        passes(map).iter().any(|(name, _)| name == id)
    }

    #[test]
    fn the_hud_pass_has_its_own_slot() {
        let pass = Pass {
            source: "fn tint() {}".into(),
            version: 1,
            params: [0.0; 16],
            data: None,
            day_time: 0,
        };
        set_hud_pre("test-hud-pass", Some(pass));
        assert!(active());
        assert!(has(&HUD_PASSES, "test-hud-pass"));
        assert!(!has(&HAND_PASSES, "test-hud-pass"));
        set_hud_pre("test-hud-pass", None);
        assert!(!has(&HUD_PASSES, "test-hud-pass"));
    }

    #[test]
    fn the_translucent_pass_has_its_own_slot() {
        let pass = Pass {
            source: "fn tint() {}".into(),
            version: 1,
            params: [0.0; 16],
            data: None,
            day_time: 0,
        };
        set_hud_pre("test-other-pass", Some(pass.clone()));
        set_translucent("test-translucent-pass", Some(pass));
        assert!(active());
        assert!(has(&TRANSLUCENT_PASSES, "test-translucent-pass"));
        assert!(has(&HUD_PASSES, "test-other-pass"));
        set_translucent("test-translucent-pass", None);
        assert!(!has(&TRANSLUCENT_PASSES, "test-translucent-pass"));
        assert!(has(&HUD_PASSES, "test-other-pass"));
        set_hud_pre("test-other-pass", None);
    }

    #[test]
    fn the_world_pre_pass_has_its_own_slot() {
        let pass = Pass {
            source: "fn tint() {}".into(),
            version: 1,
            params: [0.0; 16],
            data: None,
            day_time: 0,
        };
        set_world_pre("test-world-pre-pass", Some(pass));
        assert!(active());
        assert!(has(&WORLD_PRE_PASSES, "test-world-pre-pass"));
        assert!(!has(&PASSES, "test-world-pre-pass"));
        set_world_pre("test-world-pre-pass", None);
        assert!(!has(&WORLD_PRE_PASSES, "test-world-pre-pass"));
    }

    #[test]
    fn the_hud_post_pass_has_its_own_slot() {
        let pass = Pass {
            source: "fn tint() {}".into(),
            version: 1,
            params: [0.0; 16],
            data: None,
            day_time: 0,
        };
        set_hud_post("test-hud-post-pass", Some(pass));
        assert!(active());
        assert!(has(&HUD_POST_PASSES, "test-hud-post-pass"));
        assert!(!has(&HUD_PASSES, "test-hud-post-pass"));
        set_hud_post("test-hud-post-pass", None);
        assert!(!has(&HUD_POST_PASSES, "test-hud-post-pass"));
    }
}
