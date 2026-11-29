//! Prebuilt SDK mods (`docs/android-mods.md`): `.hnmod` libraries written against `horizon-mod-sdk`, opened where
//! the game can't build from source (Android). Each call gets a snapshot and input; the game applies its post passes,
//! hand and item poses, sounds, screens, HUD, camera shake, keys, claims, movement and world work. Nothing is mod-specific.
//! Ported from Stink-O/orbital-laser v0.5.10 (MIT, Copyright (c) 2026 Stink-O) and the Stink-O/horizon fork's `game/mods.rs` host.
#[path = "sdk_camera.rs"]
mod camera;
#[path = "sdk_channel_helpers.rs"]
mod channel_helpers;
#[path = "sdk_chat.rs"]
mod chat;
#[path = "sdk_frame_visuals.rs"]
mod frame_visuals;
#[path = "sdk_hand_layers.rs"]
mod hand_layers;
#[path = "sdk_hand_visual.rs"]
pub(super) mod hand_visual;
#[path = "sdk_inventory.rs"]
mod inventory;
#[path = "sdk_hud.rs"]
mod overlays;
#[path = "sdk_pose_math.rs"]
mod pose_math;
#[path = "sdk_resources.rs"]
mod resources;
#[path = "sdk_shader_params.rs"]
mod shader_params;
#[path = "sdk_snapshot.rs"]
mod snapshot;
#[path = "sdk_world_primitives.rs"]
pub(super) mod world_primitives_hook;

use super::Game;
use super::native_claimed_items::{NativeHeldItem, NativeHit, NativeModEvent};
use super::native_hooks::NativeShake;
use super::native_world_columns::NativeColumnBlocks;
use super::native_world_edit::{NativeBlockEdit, NativeBlockRun, NativeHeightmap};
use crate::mod_api::{NativeBlockRim, NativeScreenView};
use horizon_client::block_sprites::{BlockSprites, FaceSprite, Lookup, SpriteRef};
use horizon_client::mesher::TintSource;
use horizon_client::particles::ParticleOptions;
use horizon_client::sdk_visuals::{hand_shown, layer_hidden};
use horizon_client::text::{self, Text};
use horizon_mod_sdk::host::SdkLib;
use horizon_mod_sdk::wire::{self, Call, Input, Reply, Request};
use horizon_mod_sdk::{__host as host, Registration, atlas, game as g, hud, input, net, ui, world};
use horizon_world::consumable::UseAnimation as EngineUseAnimation;
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use channel_helpers::{sdk_mod_on_path, server_plugin_recipient};
use chat::clipboard_text;
use hand_visual::hand_index;
use pose_math::{add_part_pose, add_pose, remember_part_pose, remember_pose};

/// The operator level of the console, which the server half runs a client's world work at.
const CONSOLE_LEVEL: u8 = 4;
pub(super) const WORK: &str = "sdk_work";
const ANSWER: &str = "sdk_answer";

/// A message's bytes at most (the channel's 30 000, less room for its header).
const MESSAGE: usize = 28_000;
/// Columns a read or a height query asks in one message (8 bytes each).
const READ_COLUMNS: usize = 3000;
const HIGHLIGHTS_PER_MOD: usize = 64;
const LIGHT_MARKERS_PER_MOD: usize = 64;
const PARTICLES_PER_MOD: usize = 32;
const SERVER_CHAT_LINES: usize = 64;
const LAYERS_PER_MOD: usize = 16;
const ENTITY_VISIBLE_PER_MOD: usize = 256;
const PART_POSES_PER_MOD: usize = 64;
const PART_POSES_PER_ENTITY: usize = 32;

/// The SDK mods' commands (`Registration::commands`), by mod: for the server's command tree.
static COMMANDS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

thread_local! {
    static MODS: RefCell<Vec<SdkMod>> = const { RefCell::new(Vec::new()) };
    static SERVER: RefCell<Server> = RefCell::new(Server::default());
    static SERVER_CHAT: RefCell<VecDeque<net::ServerChatLine>> = const { RefCell::new(VecDeque::new()) };
    static SHAKE: RefCell<Shake> = RefCell::new(Shake::default());
}

/// One SDK mod on the window.
pub(super) struct SdkMod {
    id: String,
    name: String,
    title: String,
    lib: Rc<SdkLib>,
    started: Option<bool>,
    ticks: u64,
    registration: Registration,
    client: Client,
    // what the mod keeps, as its last answer gave it
    panel: Option<(hud::Corner, Vec<hud::Line>)>,
    screen: Option<Vec<ui::Draw>>,
    claims: Vec<String>,
    keys: Vec<host::ModKey>,
    flying_speed: Option<f32>,
    post: Option<(Arc<str>, u64)>,
    params: Option<[f32; host::POST_PARAMS]>,
    data: Option<(Arc<[u32]>, u64)>,
    /// Shader pack values asked for this frame, if any.
    shader_params: Option<[[f32; 4]; 8]>,
    hand_post: Option<(Arc<str>, u64)>,
    hand_post_params: Option<[f32; host::POST_PARAMS]>,
    hand_post_data: Option<(Arc<[u32]>, u64)>,
    // first-person poses asked for this frame, main hand then off hand
    hand_pose: [Option<[f32; 7]>; 2],
    item_pose: [Option<[f32; 7]>; 2],
    arm_pose: [Option<[f32; 7]>; 2],
    hand_visible: [bool; 2],
    item_visible: [bool; 2],
    arm_visible: [bool; 2],
    /// First-person arm layers asked for this frame, [main, off].
    hand_layers: [Vec<hand_layers::HandLayer>; 2],
    hud_pre: Option<(Arc<str>, u64)>,
    hud_pre_params: Option<[f32; host::POST_PARAMS]>,
    hud_pre_data: Option<(Arc<[u32]>, u64)>,
    hud_post: Option<(Arc<str>, u64)>,
    hud_post_params: Option<[f32; host::POST_PARAMS]>,
    hud_post_data: Option<(Arc<[u32]>, u64)>,
    translucent: Option<(Arc<str>, u64)>,
    translucent_params: Option<[f32; host::POST_PARAMS]>,
    translucent_data: Option<(Arc<[u32]>, u64)>,
    world_pre: Option<(Arc<str>, u64)>,
    world_pre_params: Option<[f32; host::POST_PARAMS]>,
    world_pre_data: Option<(Arc<[u32]>, u64)>,
    /// Glow overrides asked for this frame, by entity id.
    outlines: BTreeMap<u32, Option<u32>>,
    /// Block outlines and light numbers asked for this frame.
    highlights: Vec<NativeBlockRim>,
    light_markers: Vec<SdkLightMarker>,
    /// Name tags, particles and render changes asked for this frame.
    name_tags: BTreeMap<u32, SdkNameTag>,
    /// Particle ids hidden or shown by this mod for this frame.
    particle_visible: BTreeMap<String, bool>,
    particles: Vec<SdkParticle>,
    render_scales: BTreeMap<u32, f32>,
    entity_tints: BTreeMap<u32, u32>,
    /// Entities hidden or shown by this mod for this frame, by entity id.
    entity_visible: BTreeMap<u32, bool>,
    /// Vanilla HUD layers hidden or shown this frame, by `gui_layer` id.
    hidden_layers: BTreeMap<String, bool>,
    entity_layers: Vec<SdkEntityLayer>,
    entity_glows: Vec<SdkEntityGlow>,
    /// First-person arm part poses asked for this frame, [main, off].
    arm_part_poses: [BTreeMap<String, [f32; 9]>; 2],
    /// Held item layer poses asked for this frame, [main, off].
    item_part_poses: [BTreeMap<u32, [f32; 9]>; 2],
    /// Held item glint choices asked for this frame, [main, off].
    item_glint: [Option<bool>; 2],
    /// Held item tint choices asked for this frame, [main, off].
    item_tint: [Option<u32>; 2],
    use_animation: [Option<EngineUseAnimation>; 2],
    /// Held item model ids asked for this frame, [main, off].
    held_item_model: [Option<Arc<str>>; 2],
    /// Swing progress overrides asked for this frame, [main, off].
    swing_progress: [Option<f32>; 2],
    /// Equip height overrides asked for this frame, [main, off].
    equip_progress: [Option<f32>; 2],
    /// Extra held item model layers asked for this frame, [main, off].
    item_layers: [Vec<hand_layers::ItemLayer>; 2],
    /// Poses for those extra layers, indexed by the mod's own layer order.
    held_item_layer_poses: [BTreeMap<u32, [f32; 7]>; 2],
    /// Entity model part poses asked for this frame, by entity id and part name.
    entity_part_poses: BTreeMap<u32, BTreeMap<String, [f32; 9]>>,
    // input waiting for its next call
    pending: Input,
    camera: camera::Overrides,
    overlays: overlays::Overlays,
}

use frame_visuals::{SdkEntityGlow, SdkEntityLayer, SdkLightMarker, SdkNameTag, SdkParticle};

#[derive(Default)]
struct Client {
    out: VecDeque<Vec<u8>>,
    screen_open: bool,
    surface: BTreeMap<u32, (Vec<Option<i32>>, Vec<bool>)>,
    columns: BTreeMap<u32, Columns>,
    fly_sent: Option<(Option<f32>, u64)>,
    level: Option<String>,
    leaving: bool,
}

#[derive(Default)]
struct Columns {
    total: usize,
    got: usize,
    span: usize,
    palette: Vec<String>,
    index: BTreeMap<String, u16>,
    bases: Vec<Option<i32>>,
    blocks: Vec<u16>,
    tints: Vec<u32>,
}

/// Opens `lib` as an SDK mod: `Ok(false)` when it isn't one (a plain ABI mod).
pub(super) fn open(
    id: &str,
    name: &str,
    title: &str,
    lib: &std::path::Path,
) -> Result<bool, String> {
    if MODS.with(|m| m.borrow().iter().any(|m| m.id == id)) {
        return Ok(true);
    }
    let Some(sdk) = SdkLib::open(lib)? else {
        return Ok(false);
    };
    MODS.with(|m| {
        m.borrow_mut().push(SdkMod {
            id: id.to_owned(),
            name: name.to_owned(),
            title: title.to_owned(),
            lib: Rc::new(sdk),
            started: None,
            ticks: 0,
            registration: Registration::default(),
            client: Client::default(),
            panel: None,
            screen: None,
            claims: Vec::new(),
            keys: Vec::new(),
            flying_speed: None,
            post: None,
            params: None,
            data: None,
            shader_params: None,
            hand_post: None,
            hand_post_params: None,
            hand_post_data: None,
            hand_pose: [None, None],
            item_pose: [None, None],
            arm_pose: [None, None],
            hand_visible: [true, true],
            item_visible: [true, true],
            arm_visible: [true, true],
            hand_layers: [Vec::new(), Vec::new()],
            hud_pre: None,
            hud_pre_params: None,
            hud_pre_data: None,
            hud_post: None,
            hud_post_params: None,
            hud_post_data: None,
            translucent: None,
            translucent_params: None,
            translucent_data: None,
            world_pre: None,
            world_pre_params: None,
            world_pre_data: None,
            outlines: BTreeMap::new(),
            highlights: Vec::new(),
            light_markers: Vec::new(),
            name_tags: BTreeMap::new(),
            particle_visible: BTreeMap::new(),
            particles: Vec::new(),
            render_scales: BTreeMap::new(),
            entity_tints: BTreeMap::new(),
            entity_visible: BTreeMap::new(),
            hidden_layers: BTreeMap::new(),
            entity_layers: Vec::new(),
            entity_glows: Vec::new(),
            arm_part_poses: [BTreeMap::new(), BTreeMap::new()],
            item_part_poses: [BTreeMap::new(), BTreeMap::new()],
            item_glint: [None, None],
            item_tint: [None, None],
            use_animation: [None, None],
            held_item_model: [None, None],
            swing_progress: [None, None],
            equip_progress: [None, None],
            item_layers: [Vec::new(), Vec::new()],
            held_item_layer_poses: [BTreeMap::new(), BTreeMap::new()],
            entity_part_poses: BTreeMap::new(),
            pending: Input::default(),
            camera: camera::Overrides::default(),
            overlays: overlays::Overlays::default(),
        })
    });
    Ok(true)
}

fn ids() -> Vec<String> {
    MODS.with(|m| m.borrow().iter().map(|m| m.id.clone()).collect())
}

pub(super) fn with_mod<T>(id: &str, f: impl FnOnce(&mut SdkMod) -> T) -> Option<T> {
    MODS.with(|m| m.borrow_mut().iter_mut().find(|m| m.id == id).map(f))
}

// ---- block textures (`atlas`) -----------------------------------------------------------------------------------

fn sprite(s: SpriteRef) -> atlas::Sprite {
    atlas::Sprite {
        array: s.array,
        layer: s.layer,
        animated: s.animated,
        cutout: s.cutout,
    }
}
fn face(f: &FaceSprite) -> atlas::Face {
    let [a0, b0, a1, b1] = f.rect;
    let [u0, v0, du_u, du_v, dv_u, dv_v] = f.uv;
    atlas::Face {
        sprite: sprite(f.sprite),
        rect: (a0, b0, a1, b1),
        inset: f.inset,
        uv: (u0, v0, du_u, du_v, dv_u, dv_v),
        tint: match f.tint {
            None => atlas::Tint::None,
            Some(TintSource::Grass) => atlas::Tint::Grass,
            Some(TintSource::Foliage) => atlas::Tint::Foliage,
            Some(TintSource::DryFoliage) => atlas::Tint::DryFoliage,
            Some(TintSource::Water) => atlas::Tint::Water,
            Some(TintSource::Fixed(c)) => atlas::Tint::Fixed(c),
        },
        translucent: f.translucent,
    }
}
fn block_faces(b: BlockSprites) -> atlas::BlockFaces {
    atlas::BlockFaces {
        sides: b
            .sides
            .iter()
            .map(|side| side.iter().map(face).collect())
            .collect(),
        particle: b.particle.map(sprite),
        cube: b.cube,
    }
}

// ---- calling a mod ----------------------------------------------------------------------------------------------

fn held(h: NativeHeldItem) -> input::HeldItem {
    input::HeldItem {
        id: h.id,
        count: h.count,
        slot: h.slot,
        custom_name: h.custom_name,
        custom_data: h.custom_data,
    }
}
fn hit(h: NativeHit) -> world::Hit {
    world::Hit {
        block_x: h.block_x,
        block_y: h.block_y,
        block_z: h.block_z,
        x: h.x,
        y: h.y,
        z: h.z,
        block: h.block,
    }
}

/// The middle of the GUI, in GUI pixels: the origin of `ui.show` and `ui.cursor`.
fn gui_centre(game: &Game<'_>) -> [f32; 2] {
    let size = game
        .renderer
        .as_ref()
        .map_or([1, 1], |r| [r.config.width, r.config.height]);
    let b = horizon_client::hud::HudBatch::new(size);
    [b.width / 2.0, b.height / 2.0]
}

fn snapshot(game: &mut Game<'_>) -> host::Snapshot {
    let send = game.sdk_send_state();
    host::Snapshot {
        player: game.native_player().map(|p| g::Player {
            x: p.x,
            y: p.y,
            z: p.z,
            yaw: p.yaw,
            pitch: p.pitch,
            health: game.player.as_ref().map_or(0.0, |p| p.health.health()),
            food: game
                .player
                .as_ref()
                .map_or(0, |p| p.health.food.food.max(0) as u32),
            dimension: p.dimension.to_owned(),
        }),
        clock: game.native_clock().map(|c| g::Clock {
            game_time: c.game_time.max(0) as u64,
            day_time: c.day_time.max(0) as u64,
        }),
        held: game.mod_held(game.selected).map(held),
        view_hit: game.native_view_hit().map(|(d, h)| (d, hit(h))),
        carried: horizon_client::sdk_carry::carried(),
        flying: game
            .player
            .as_ref()
            .is_some_and(|p| p.flying || p.spectator),
        server: send.server,
        latency: game.own_latency().and_then(|ms| u32::try_from(ms).ok()),
        mod_net: send.mod_net,
        clipboard: clipboard_text(&mut game.clipboard),
        tab_header: game
            .tab_list
            .header
            .as_ref()
            .map(Text::plain)
            .unwrap_or_default(),
        tab_footer: game
            .tab_list
            .footer
            .as_ref()
            .map(Text::plain)
            .unwrap_or_default(),
        server_brand: game
            .remote
            .as_ref()
            .map(|r| r.brand.clone())
            .unwrap_or_default(),
        hud_visible: !game.ui.hide_gui,
        debug_screen: game.debug,
        tab_list_visible: game.tab_list.is_visible(),
    }
}

fn server_player_answer(game: &Game<'_>, kind: u32, query: &[u8]) -> Option<Vec<u8>> {
    if kind == net::SERVER_LIST_LATENCY_READ {
        let player: u128 = postcard::from_bytes(query).unwrap_or_default();
        return Some(
            postcard::to_allocvec(&game.sdk_server_list_latency(player)).unwrap_or_default(),
        );
    }
    if kind == net::SERVER_LIST_ORDER_READ {
        let player: u128 = postcard::from_bytes(query).unwrap_or_default();
        return Some(
            postcard::to_allocvec(&game.sdk_server_list_order(player)).unwrap_or_default(),
        );
    }
    if !Game::is_server_name_read(kind) {
        return None;
    }
    let player: u128 = postcard::from_bytes(query).unwrap_or_default();
    Some(postcard::to_allocvec(&game.sdk_server_name(kind, player)).unwrap_or_default())
}

/// Calls mod `id` with `call`, then does what it asked. None when it isn't running.
fn call(game: &mut Game<'_>, id: &str, call: Call) -> Option<Reply> {
    // (a frame reads the tick's snapshot and input: the view's raycast and the item events stay the tick's)
    let frame = matches!(call, Call::Frame(_));
    let snap = (!frame).then(|| snapshot(game));
    let events: Vec<input::Event> = if frame {
        Vec::new()
    } else {
        game.native_poll(id)
            .into_iter()
            .map(|e| match e {
                NativeModEvent::UseStart(item, ticks) => input::Event::UseStart(input::ItemUse {
                    item: held(item),
                    ticks,
                }),
                NativeModEvent::UseStop(item, ticks) => input::Event::UseStop(input::ItemUse {
                    item: held(item),
                    ticks,
                }),
            })
            .collect()
    };
    let shown = game.native_mod_screen() == Some(id);
    let cursor = shown.then(|| {
        let [cx, cy] = gui_centre(game);
        let [x, y] = game.native_cursor();
        ui::Point {
            x: x - cx,
            y: y - cy,
        }
    });
    let (lib, req) = with_mod(id, |m| {
        let mut input = if frame {
            Input::default()
        } else {
            std::mem::take(&mut m.pending)
        };
        // the mod's screen closed by the game (Escape, another screen)
        if m.client.screen_open && !shown {
            m.client.screen_open = false;
            input.events.push(input::Event::ScreenClosed);
            input.screen_closed = true;
        }
        let mut all = events;
        all.append(&mut input.events);
        input.events = all;
        if !frame && m.lib.version() >= 2 {
            input.player_state = game.sdk_player_state();
            input.held_keys = game.sdk_held_keys();
        }
        input.snapshot = snap;
        input.cursor = Some(cursor);
        input.post_have = (
            m.post.as_ref().map_or(0, |(_, h)| *h),
            m.data.as_ref().map_or(0, |(_, v)| *v),
        );
        input.hand_post_have = (
            m.hand_post.as_ref().map_or(0, |(_, h)| *h),
            m.hand_post_data.as_ref().map_or(0, |(_, v)| *v),
        );
        (m.lib.clone(), Request { call, input })
    })?;
    // the game's resources, for the mod's atlas lookups in this call
    let split = game
        .renderer
        .as_ref()
        .map_or(u32::MAX, |r| r.sprite_split());
    let version = game.native_block_sprites_version();
    let context = game.pack.context.clone();
    let live = RefCell::new(&mut *game);
    let lookup = |kind: u32, query: &[u8]| -> Vec<u8> {
        if let Some(answer) = server_player_answer(&*live.borrow(), kind, query) {
            return answer;
        }
        match kind {
            wire::CAMERA_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_camera_state())
                    .unwrap_or_default();
            }
            wire::RESOURCE_READ | wire::RESOURCE_LIST => {
                return resources::lookup(&live.borrow().options.resources, kind, query);
            }
            wire::INVENTORY_READ => return live.borrow_mut().sdk_inventory(query),
            wire::HAND_STATE_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_hand_state()).unwrap_or_default();
            }
            wire::HAND_FRAME_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_hand_frame()).unwrap_or_default();
            }
            wire::MOTION_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_motion()).unwrap_or_default();
            }
            wire::BOAT_ROWING_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_boat_rowing()).unwrap_or_default();
            }
            wire::SLEEP_STATE_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_sleep_state()).unwrap_or_default();
            }
            wire::ACTION_HELD_READ => {
                let held = postcard::from_bytes::<&str>(query)
                    .is_ok_and(|action| live.borrow().sdk_action_held(action));
                return postcard::to_allocvec(&held).unwrap_or_default();
            }
            wire::EFFECTS_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_status_effects())
                    .unwrap_or_default();
            }
            wire::PLAYERS_READ => return wire::encode_players_v1(live.borrow().sdk_players()),
            wire::PLAYERS_WITH_DISPLAY_NAMES_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_players()).unwrap_or_default();
            }
            wire::SCOREBOARD_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_scoreboard()).unwrap_or_default();
            }
            wire::TEAMS_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_teams()).unwrap_or_default();
            }
            wire::OBJECTIVES_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_objectives()).unwrap_or_default();
            }
            wire::OBJECTIVE_SCORES_READ => {
                let name: String = match postcard::from_bytes(query) {
                    Ok(name) => name,
                    Err(_) => return Vec::new(),
                };
                return postcard::to_allocvec(&live.borrow().sdk_objective_scores(&name))
                    .unwrap_or_default();
            }
            wire::SERVER_ADDRESS_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_server_address())
                    .unwrap_or_default();
            }
            wire::BOSS_BARS_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_boss_bars()).unwrap_or_default();
            }
            wire::TITLES_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_titles()).unwrap_or_default();
            }
            wire::SERVER_INFO_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_server_info()).unwrap_or_default();
            }
            wire::CONNECTION_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_connection()).unwrap_or_default();
            }
            wire::HUD_LAYERS_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_hud_layers()).unwrap_or_default();
            }
            wire::TAB_PLAYERS_READ => {
                return wire::encode_tab_players_v1(live.borrow().sdk_tab_players());
            }
            wire::TAB_PLAYERS_WITH_ORDER_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_tab_players()).unwrap_or_default();
            }
            wire::TAB_ROWS_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_tab_rows()).unwrap_or_default();
            }
            wire::CLIPBOARD_READ => {
                let text = chat::clipboard_text(&mut live.borrow_mut().clipboard);
                return postcard::to_allocvec(&text).unwrap_or_default();
            }
            wire::STAT_READ => {
                let (kind, key): (String, String) = match postcard::from_bytes(query) {
                    Ok(pair) => pair,
                    Err(_) => return Vec::new(),
                };
                return postcard::to_allocvec(&live.borrow().sdk_stat(&kind, &key))
                    .unwrap_or_default();
            }
            wire::BLOCK_READ => {
                let pos: (i32, i32, i32) = match postcard::from_bytes(query) {
                    Ok(pos) => pos,
                    Err(_) => return Vec::new(),
                };
                return postcard::to_allocvec(&live.borrow().sdk_block(pos.0, pos.1, pos.2))
                    .unwrap_or_default();
            }
            wire::BIOME_READ => {
                let pos: (i32, i32, i32) = match postcard::from_bytes(query) {
                    Ok(pos) => pos,
                    Err(_) => return Vec::new(),
                };
                return postcard::to_allocvec(&live.borrow().sdk_biome(pos.0, pos.1, pos.2))
                    .unwrap_or_default();
            }
            wire::WEATHER_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_weather()).unwrap_or_default();
            }
            wire::TIME_SINCE_REST_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_time_since_rest())
                    .unwrap_or_default();
            }
            wire::CHANNELS_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_channels()).unwrap_or_default();
            }
            wire::ENTITIES_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_entities_v1()).unwrap_or_default();
            }
            net::ENTITIES_WITH_NAME_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_entities()).unwrap_or_default();
            }
            net::SERVER_LINKS_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_server_links())
                    .unwrap_or_default();
            }
            net::CHAT_ROWS_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_chat_rows()).unwrap_or_default();
            }
            net::SERVER_PLAYERS_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_server_players())
                    .unwrap_or_default();
            }
            net::PLAYER_CHANNELS_READ => {
                let player: u128 = postcard::from_bytes(query).unwrap_or_default();
                return postcard::to_allocvec(&live.borrow().native_player_channels(player))
                    .unwrap_or_default();
            }
            net::PLAYER_CLIENT_READ => {
                let player: u128 = postcard::from_bytes(query).unwrap_or_default();
                return postcard::to_allocvec(&live.borrow().sdk_player_client(player))
                    .unwrap_or_default();
            }
            net::SERVER_PLAYER_STATE_READ => {
                let player: u128 = postcard::from_bytes(query).unwrap_or_default();
                return postcard::to_allocvec(&live.borrow().sdk_server_player_state(player))
                    .unwrap_or_default();
            }
            net::LATENCY_HISTORY_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_latency_history())
                    .unwrap_or_default();
            }
            net::SERVER_CHAT_READ => {
                return postcard::to_allocvec(&server_chat_rows()).unwrap_or_default();
            }
            net::SERVER_MODE_READ => {
                return postcard::to_allocvec(&!live.borrow().native_window()).unwrap_or_default();
            }
            net::SERVERBOUND_READY_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_serverbound_ready())
                    .unwrap_or_default();
            }
            net::SEND_STATE_READ => {
                return postcard::to_allocvec(&live.borrow().sdk_send_state()).unwrap_or_default();
            }
            net::PLAYER_SKIN_READ => {
                let player: u128 = postcard::from_bytes(query).unwrap_or_default();
                return postcard::to_allocvec(&live.borrow().sdk_player_skin(player))
                    .unwrap_or_default();
            }
            _ => {}
        }
        let names: Vec<String> = postcard::from_bytes(query).unwrap_or_default();
        let names = &names[..names.len().min(4096)];
        let l = Lookup::new(&context, split);
        if kind == 0 {
            let out: Vec<Option<atlas::BlockFaces>> =
                names.iter().map(|n| l.block(n).map(block_faces)).collect();
            postcard::to_allocvec(&out).unwrap_or_default()
        } else if kind == 1 {
            let out: Vec<Option<atlas::Sprite>> =
                names.iter().map(|n| l.texture(n).map(sprite)).collect();
            postcard::to_allocvec(&out).unwrap_or_default()
        } else {
            Vec::new()
        }
    };
    let Some(reply) = lib.call(&req, version, &lookup) else {
        log::warn!("[mod {id}] its answer can't be read");
        return None;
    };
    for (level, line) in &reply.logs {
        match level {
            1 => log::error!("[mod {id}] {line}"),
            2 => log::warn!("[mod {id}] {line}"),
            _ => log::info!("[mod {id}] {line}"),
        }
    }
    if reply.panicked {
        log::warn!("[mod {id}] panicked: stopped");
        with_mod(id, |m| m.started = Some(false));
        horizon_client_render::sdk_post::set(id, None);
        horizon_client_render::sdk_post::set_hand(id, None);
        return None;
    }
    with_mod(id, |m| {
        m.panel = reply.panel.clone();
        m.screen = reply.screen.clone();
        m.claims = reply.claims.clone();
        m.keys = reply.keys.clone();
        m.flying_speed = reply.flying_speed;
        match &reply.post {
            None => {
                m.post = None;
                m.params = None;
                m.data = None;
            }
            Some(p) => {
                if let Some(src) = &p.source {
                    m.post = Some((Arc::from(src.as_str()), p.hash));
                }
                m.params = p.params;
                if let Some(d) = &p.data {
                    m.data = Some((Arc::from(&d[..]), p.data_version));
                } else if p.no_data {
                    m.data = None;
                }
            }
        }
    });
    show_output(game, id, &reply);
    Some(reply)
}

/// Starts mod `id` once: whether it runs.
fn running(game: &mut Game<'_>, id: &str) -> bool {
    if !game.native_window() || !game.native_on(id) {
        return false;
    }
    let Some((started, name)) = with_mod(id, |m| (m.started, m.name.clone())) else {
        return false;
    };
    if let Some(on) = started {
        return on;
    }
    with_mod(id, |m| m.started = Some(false));
    let data_dir = game.native_data_dir(id).to_string_lossy().into_owned();
    let reply = call(
        game,
        id,
        Call::Init {
            id: id.to_owned(),
            name,
            data_dir,
        },
    );
    let on = match reply.and_then(|r| r.init) {
        Some(Ok(registration)) => {
            if let Ok(mut c) = COMMANDS.lock() {
                c.retain(|(m, _)| m != id);
                c.extend(
                    registration
                        .commands
                        .iter()
                        .map(|n| (id.to_owned(), n.clone())),
                );
            }
            with_mod(id, |m| m.registration = registration);
            true
        }
        Some(Err(e)) => {
            log::warn!("mod {id} did not start: {e}");
            false
        }
        None => false,
    };
    with_mod(id, |m| m.started = Some(on));
    on
}

/// What a call asked for.
fn show_output(game: &mut Game<'_>, id: &str, reply: &Reply) {
    let out_opened = reply
        .out
        .iter()
        .any(|o| *o == host::Output::Screen { open: true });
    let leaving = with_mod(id, |m| m.client.leaving).unwrap_or(false);
    for output in reply.out.iter().cloned() {
        if hand_layers::apply(id, &output) || shader_params::apply(id, &output) {
            continue;
        }
        match output {
            host::Output::Sound {
                event,
                at,
                volume,
                pitch,
            } => {
                if game.native_window() {
                    game.audio.play(&event, at, volume, pitch);
                }
            }
            host::Output::Commands { commands } if leaving => {
                for event in commands
                    .iter()
                    .filter_map(|c| c.strip_prefix("stopsound @s * "))
                {
                    game.audio.stop_sounds(Some(event.trim()), None);
                }
            }
            host::Output::Edit { .. }
            | host::Output::Surface { .. }
            | host::Output::Columns { .. }
                if leaving => {}
            host::Output::Commands { commands } => send_commands(id, &commands),
            host::Output::Chat { name, text: t } => {
                let mut line = Text::literal(format!("[{name}] ")).with_color(text::GRAY);
                line.push(Text::literal(t));
                chat(game, line);
            }
            host::Output::Tell { target, text: t } => {
                if game.native_window() {
                    game.sdk_tell(id, target.as_deref(), &t);
                } else {
                    game.sdk_server_tell(id, target.as_deref(), &t);
                }
            }
            host::Output::ModNet { channel, data } => {
                if let Err(e) = game.native_net_send_to_server(&channel, &data) {
                    log::debug!("[mod {id}] mod net: {e}");
                }
            }
            host::Output::RawNet { channel, data } => game.sdk_send_raw(&channel, &data),
            host::Output::ServerPlugin {
                player,
                channel,
                data,
            } => {
                if !game.native_window() && net::valid_plugin_payload(&channel, &data) {
                    if let Err(e) =
                        game.native_send_custom_payload_to_player(player, &channel, &data)
                    {
                        log::debug!("[mod {id}] plugin message to player: {e}");
                    }
                }
            }
            host::Output::ServerListName { player, name } => {
                game.sdk_set_list_name(id, player, name.map(Text::literal));
            }
            other @ host::Output::ServerListHeaderFooter { .. } => {
                game.sdk_set_list_header_footer(id, other);
            }
            other @ host::Output::ServerListOrder(..) => game.sdk_set_list_order(id, other),
            other @ host::Output::ServerListLatency(..) => game.sdk_set_list_latency(id, other),
            other @ host::Output::ServerTabPlayerVisible(..) => {
                game.sdk_set_tab_player_visible(id, other)
            }
            other @ host::Output::ServerBossBar(..) => game.sdk_set_boss_bar(id, other),
            other @ (host::Output::ServerHideEntity(..)
            | host::Output::ServerBlockChange(..)
            | host::Output::ServerBlockState(..)) => game.sdk_viewer_output(id, other),
            other @ host::Output::ServerNickname(..) => game.sdk_set_nickname(id, other),
            other @ host::Output::ServerDisplayName(..) => game.sdk_set_display_name(id, other),
            other @ host::Output::ServerAction(..) => game.sdk_server_action(id, other),
            other @ host::Output::ServerTitle { .. } => game.sdk_send_title(id, other),
            other @ host::Output::ServerBroadcast(..) => game.sdk_broadcast(other),
            other @ host::Output::ServerChatAs(..) => game.sdk_chat_as(id, other),
            host::Output::Clipboard { text } => chat::clipboard_set(&mut game.clipboard, &text),
            host::Output::OpenChat { text } => game.sdk_open_chat(&text),
            host::Output::Camera(change) => game.sdk_camera_change(id, change),
            host::Output::Click { attack } => game.sdk_click(attack),
            host::Output::HudOverlay { layer, draws } => {
                with_mod(id, |m| m.overlays.set(layer, draws));
            }
            host::Output::Tooltip { item_id, lines } => {
                with_mod(id, |m| m.overlays.tooltip(item_id, lines));
            }
            host::Output::Keys => {}
            host::Output::Edit { edit } => send_edit(id, &edit),
            host::Output::Surface {
                tag,
                columns,
                heightmap: h,
            } => send_surface(id, tag, &columns, heightmap(h)),
            host::Output::Columns {
                tag,
                columns,
                heightmap: h,
                below,
                above,
            } => send_columns(id, tag, &columns, heightmap(h), below, above),
            host::Output::Shake { strength, seconds } => {
                let now = (game.ticks as f64) / 20.0;
                SHAKE.with(|s| s.borrow_mut().add(now, strength, seconds));
            }
            host::Output::Push { velocity } => {
                if !horizon_client::sdk_carry::push(velocity) {
                    game.native_push_player(velocity);
                }
            }
            host::Output::Carry { delta, turn } => horizon_client::sdk_carry::ask(delta, turn),
            host::Output::HandPose { hand, pose } => {
                let i = hand_index(hand);
                with_mod(id, |m| m.hand_pose[i] = Some(pose));
            }
            host::Output::ItemPose { hand, pose } => {
                let i = hand_index(hand);
                with_mod(id, |m| m.item_pose[i] = Some(pose));
            }
            host::Output::ArmPose { hand, pose } => {
                let i = hand_index(hand);
                with_mod(id, |m| m.arm_pose[i] = Some(pose));
            }
            host::Output::HandVisible { hand, visible } => {
                let i = hand_index(hand);
                with_mod(id, |m| m.hand_visible[i] = visible);
            }
            host::Output::HudLayerVisible { layer, visible } => {
                with_mod(id, |m| {
                    if m.hidden_layers.len() < 32 || m.hidden_layers.contains_key(&layer) {
                        m.hidden_layers.insert(layer, visible);
                    }
                });
            }
            host::Output::EntityOutline { entity_id, color } => {
                with_mod(id, |m| {
                    m.outlines.insert(entity_id, color);
                });
            }
            host::Output::BlockHighlight { pos, argb, width } => {
                with_mod(id, |m| {
                    m.highlights.push(NativeBlockRim { pos, argb, width });
                });
            }
            host::Output::LightMarker { pos, block, sky } => {
                with_mod(id, |m| {
                    m.light_markers.push(SdkLightMarker { pos, block, sky });
                });
            }
            host::Output::WorldPrimitive {
                shape,
                through_walls,
            } => world_primitives_hook::queue(game, id, shape, through_walls),
            other @ host::Output::NameTag { .. } => frame_visuals::remember_name_tag(id, other),
            host::Output::ParticleVisible(name, visible) => {
                frame_visuals::remember_particle_visible(id, name, visible);
            }
            host::Output::Particle { name, at, velocity } => {
                with_mod(id, |m| {
                    if m.particles.len() < PARTICLES_PER_MOD {
                        m.particles.push(SdkParticle { name, at, velocity });
                    }
                });
            }
            host::Output::RenderScale { entity_id, scale } => {
                with_mod(id, |m| match scale {
                    Some(value) => {
                        m.render_scales.insert(entity_id, value);
                    }
                    None => {
                        m.render_scales.remove(&entity_id);
                    }
                });
            }
            host::Output::EntityTint { entity_id, color } => {
                with_mod(id, |m| match color {
                    Some(argb) => {
                        m.entity_tints.insert(entity_id, argb);
                    }
                    None => {
                        m.entity_tints.remove(&entity_id);
                    }
                });
            }
            host::Output::EntityVisible { entity_id, visible } => {
                with_mod(id, |m| {
                    frame_visuals::remember_visible(&mut m.entity_visible, entity_id, visible)
                });
            }
            host::Output::EntityLayer {
                entity_id,
                model,
                texture,
                color,
                full_bright,
            } => {
                with_mod(id, |m| {
                    frame_visuals::remember_layer(
                        &mut m.entity_layers,
                        SdkEntityLayer {
                            entity_id,
                            model,
                            texture,
                            color,
                            full_bright,
                        },
                    )
                });
            }
            other @ host::Output::EntityGlow { .. } => frame_visuals::remember_glow(id, other),
            host::Output::ArmPartPose { hand, part, pose } => {
                let i = hand_index(hand);
                with_mod(id, |m| {
                    remember_part_pose(&mut m.arm_part_poses[i], part, pose, 32);
                });
            }
            host::Output::ItemPartPose(hand, layer, pose) => {
                let i = hand_index(hand);
                with_mod(id, |m| {
                    remember_part_pose(&mut m.item_part_poses[i], layer, pose, 32);
                });
            }
            host::Output::HeldItemLayerPose(hand, layer, pose) => {
                let i = hand_index(hand);
                with_mod(id, |m| {
                    remember_pose(&mut m.held_item_layer_poses[i], layer, pose, 32);
                });
            }
            host::Output::EntityPartPose {
                entity_id,
                part,
                pose,
            } => {
                with_mod(id, |m| {
                    if m.entity_part_poses.len() < PART_POSES_PER_MOD
                        || m.entity_part_poses.contains_key(&entity_id)
                    {
                        let parts = m.entity_part_poses.entry(entity_id).or_default();
                        remember_part_pose(parts, part, pose, PART_POSES_PER_ENTITY);
                    }
                });
            }
            host::Output::HandPost {
                hash,
                source,
                params,
                data_version,
                data,
                no_data,
                clear,
            } => {
                with_mod(id, |m| {
                    if clear {
                        m.hand_post = None;
                        m.hand_post_params = None;
                        m.hand_post_data = None;
                    } else {
                        if let Some(src) = source {
                            m.hand_post = Some((Arc::from(src.as_str()), hash));
                        }
                        if let Some(p) = params {
                            m.hand_post_params = Some(p);
                        }
                        if let Some(d) = data {
                            m.hand_post_data = Some((Arc::from(&d[..]), data_version));
                        } else if no_data {
                            m.hand_post_data = None;
                        }
                    }
                });
            }
            host::Output::HudPre {
                hash,
                source,
                params,
                data_version,
                data,
                no_data,
                clear,
            } => {
                with_mod(id, |m| {
                    if clear {
                        m.hud_pre = None;
                        m.hud_pre_params = None;
                        m.hud_pre_data = None;
                    } else {
                        if let Some(src) = source {
                            m.hud_pre = Some((Arc::from(src.as_str()), hash));
                        }
                        if let Some(p) = params {
                            m.hud_pre_params = Some(p);
                        }
                        if let Some(d) = data {
                            m.hud_pre_data = Some((Arc::from(&d[..]), data_version));
                        } else if no_data {
                            m.hud_pre_data = None;
                        }
                    }
                });
            }
            host::Output::HudPost {
                hash,
                source,
                params,
                data_version,
                data,
                no_data,
                clear,
            } => {
                with_mod(id, |m| {
                    if clear {
                        m.hud_post = None;
                        m.hud_post_params = None;
                        m.hud_post_data = None;
                    } else {
                        if let Some(src) = source {
                            m.hud_post = Some((Arc::from(src.as_str()), hash));
                        }
                        if let Some(p) = params {
                            m.hud_post_params = Some(p);
                        }
                        if let Some(d) = data {
                            m.hud_post_data = Some((Arc::from(&d[..]), data_version));
                        } else if no_data {
                            m.hud_post_data = None;
                        }
                    }
                });
            }
            host::Output::Translucent {
                hash,
                source,
                params,
                data_version,
                data,
                no_data,
                clear,
            } => {
                with_mod(id, |m| {
                    if clear {
                        m.translucent = None;
                        m.translucent_params = None;
                        m.translucent_data = None;
                    } else {
                        if let Some(src) = source {
                            m.translucent = Some((Arc::from(src.as_str()), hash));
                        }
                        if let Some(p) = params {
                            m.translucent_params = Some(p);
                        }
                        if let Some(d) = data {
                            m.translucent_data = Some((Arc::from(&d[..]), data_version));
                        } else if no_data {
                            m.translucent_data = None;
                        }
                    }
                });
            }
            host::Output::WorldPre {
                hash,
                source,
                params,
                data_version,
                data,
                no_data,
                clear,
            } => {
                with_mod(id, |m| {
                    if clear {
                        m.world_pre = None;
                        m.world_pre_params = None;
                        m.world_pre_data = None;
                    } else {
                        if let Some(src) = source {
                            m.world_pre = Some((Arc::from(src.as_str()), hash));
                        }
                        if let Some(p) = params {
                            m.world_pre_params = Some(p);
                        }
                        if let Some(d) = data {
                            m.world_pre_data = Some((Arc::from(&d[..]), data_version));
                        } else if no_data {
                            m.world_pre_data = None;
                        }
                    }
                });
            }
            host::Output::Screen { open: false } => {
                game.native_mod_screen_close(id);
                with_mod(id, |m| m.client.screen_open = false);
            }
            host::Output::Screen { open: true } => {}
            // read by `sdk_player_chat` from the call's own reply
            host::Output::ChatAct { .. } => {}
            host::Output::ItemVisible(..)
            | host::Output::ArmVisible(..)
            | host::Output::HandLayer { .. }
            | host::Output::ItemGlint(..)
            | host::Output::ItemTint(..)
            | host::Output::UseAnimation(..)
            | host::Output::HeldItemModel(..)
            | host::Output::HeldItemLayer { .. }
            | host::Output::SwingProgress(..)
            | host::Output::EquipProgress(..)
            | host::Output::ShaderPackParams(..) => {
                unreachable!("a first-person output reached the game's match")
            }
        }
    }
    if reply.screen.is_some() {
        let open = if out_opened {
            game.native_mod_screen_open(id)
        } else {
            game.native_mod_screen() == Some(id)
        };
        if open {
            with_mod(id, |m| m.client.screen_open = true);
        } else {
            // another screen is up, or the game closed it: the mod hears it closed on its next call
            with_mod(id, |m| {
                if out_opened {
                    m.pending.events.push(input::Event::ScreenClosed);
                }
                m.pending.screen_closed = true;
                m.screen = None;
            });
        }
    }
    let (fly, claims) = with_mod(id, |m| (m.flying_speed, m.claims.clone())).unwrap_or_default();
    sync_flying_speed(game, id, fly);
    game.native_claim_items(id, &claims);
    let day_time = game.native_clock().map_or(0, |c| c.day_time.max(0) as u64);
    let pass = with_mod(id, |m| match (&m.post, m.params) {
        (Some((source, version)), Some(params)) => Some(horizon_client_render::sdk_post::Pass {
            source: source.clone(),
            version: *version,
            params,
            data: m.data.clone(),
            day_time,
        }),
        _ => None,
    })
    .flatten();
    horizon_client_render::sdk_post::set(id, pass);
    let hand_pass = with_mod(id, |m| match (&m.hand_post, m.hand_post_params) {
        (Some((source, version)), Some(params)) => Some(horizon_client_render::sdk_post::Pass {
            source: source.clone(),
            version: *version,
            params,
            data: m.hand_post_data.clone(),
            day_time,
        }),
        _ => None,
    })
    .flatten();
    horizon_client_render::sdk_post::set_hand(id, hand_pass);
    let hud_pass = with_mod(id, |m| match (&m.hud_pre, m.hud_pre_params) {
        (Some((source, version)), Some(params)) => Some(horizon_client_render::sdk_post::Pass {
            source: source.clone(),
            version: *version,
            params,
            data: m.hud_pre_data.clone(),
            day_time,
        }),
        _ => None,
    })
    .flatten();
    horizon_client_render::sdk_post::set_hud_pre(id, hud_pass);
    let hud_post_pass = with_mod(id, |m| match (&m.hud_post, m.hud_post_params) {
        (Some((source, version)), Some(params)) => Some(horizon_client_render::sdk_post::Pass {
            source: source.clone(),
            version: *version,
            params,
            data: m.hud_post_data.clone(),
            day_time,
        }),
        _ => None,
    })
    .flatten();
    horizon_client_render::sdk_post::set_hud_post(id, hud_post_pass);
    let translucent_pass = with_mod(id, |m| match (&m.translucent, m.translucent_params) {
        (Some((source, version)), Some(params)) => Some(horizon_client_render::sdk_post::Pass {
            source: source.clone(),
            version: *version,
            params,
            data: m.translucent_data.clone(),
            day_time,
        }),
        _ => None,
    })
    .flatten();
    horizon_client_render::sdk_post::set_translucent(id, translucent_pass);
    let world_pre_pass = with_mod(id, |m| match (&m.world_pre, m.world_pre_params) {
        (Some((source, version)), Some(params)) => Some(horizon_client_render::sdk_post::Pass {
            source: source.clone(),
            version: *version,
            params,
            data: m.world_pre_data.clone(),
            day_time,
        }),
        _ => None,
    })
    .flatten();
    horizon_client_render::sdk_post::set_world_pre(id, world_pre_pass);
}

fn sync_flying_speed(game: &mut Game<'_>, id: &str, want: Option<f32>) {
    let ticks = u64::from(game.ticks);
    let have = game.player.as_ref().map(|p| p.flying_speed);
    let spectator = game.player.as_ref().is_some_and(|p| p.spectator);
    with_mod(id, |m| {
        let c = &mut m.client;
        let differs = match want {
            Some(s) => !spectator && have.is_some_and(|h| h != s),
            None => c.fly_sent.is_some_and(|(w, _)| w.is_some()) && have.is_some_and(|h| h != 0.05),
        };
        let changed = c.fly_sent.is_none_or(|(w, _)| w != want);
        let waiting = c.fly_sent.is_some_and(|(_, t)| ticks < t + 20);
        if (changed && (want.is_some() || c.fly_sent.is_some())) || (differs && !waiting) {
            let mut w = Writer::new(4);
            w.f32(want.unwrap_or(f32::NAN));
            c.out.push_back(w.0);
            c.fly_sent = Some((want, ticks));
        }
    });
}

fn chat(game: &mut Game<'_>, line: Text) {
    let focused = game.screen == super::Screen::Chat;
    game.ui.chat.add(
        &game.gui.atlas,
        line,
        None,
        horizon_client::chat::ChatSource::Client,
        game.ticks,
        focused,
    );
}

fn heightmap(h: world::Heightmap) -> u8 {
    match h {
        world::Heightmap::WorldSurface => 1,
        world::Heightmap::MotionBlocking => 2,
        world::Heightmap::MotionBlockingNoLeaves => 3,
        world::Heightmap::OceanFloor => 4,
    }
}
fn heightmap_of(h: u8) -> Option<NativeHeightmap> {
    Some(match h {
        1 => NativeHeightmap::WorldSurface,
        2 => NativeHeightmap::MotionBlocking,
        3 => NativeHeightmap::MotionBlockingNoLeaves,
        4 => NativeHeightmap::OceanFloor,
        _ => return None,
    })
}

// ---- the wire between the halves ----------------------------------------------------------------------------------

#[path = "sdk_mods_wire.rs"]
mod sdk_mods_wire;
use sdk_mods_wire::{Reader, Writer};

fn send(id: &str, message: Vec<u8>) {
    with_mod(id, |m| m.client.out.push_back(message));
}
fn send_commands(id: &str, commands: &[String]) {
    let mut lines: Vec<&String> = Vec::new();
    let flush = |lines: &mut Vec<&String>| {
        let mut w = Writer::new(0);
        w.u32(lines.len() as u32);
        for l in lines.drain(..) {
            w.str(l);
        }
        send(id, w.0);
    };
    let mut size = 0;
    for line in commands {
        if !lines.is_empty() && size + line.len() + 4 > MESSAGE {
            flush(&mut lines);
            size = 0;
        }
        size += line.len() + 4;
        lines.push(line);
    }
    if !lines.is_empty() {
        flush(&mut lines);
    }
}
fn send_edit(id: &str, edit: &world::BlockEdit) {
    let head = 9 + edit
        .palette
        .iter()
        .chain(&edit.filters)
        .map(|s| s.len() + 4)
        .sum::<usize>();
    let per = ((MESSAGE.saturating_sub(head)) / 25).max(1);
    for runs in edit.runs.chunks(per) {
        let mut w = Writer::new(1);
        w.strs(&edit.palette);
        w.strs(&edit.filters);
        w.u32(runs.len() as u32);
        for r in runs {
            w.i32(r.x);
            w.i32(r.z);
            w.i32(r.y);
            w.u32(r.height);
            w.0.push(r.surface.map_or(0, heightmap));
            w.u32(r.block);
            w.i32(r.only.map_or(-1, |o| o as i32));
        }
        send(id, w.0);
    }
}
fn send_surface(id: &str, tag: u32, columns: &[(i32, i32)], h: u8) {
    let parts: Vec<&[(i32, i32)]> = if columns.is_empty() {
        vec![&[]]
    } else {
        columns.chunks(READ_COLUMNS).collect()
    };
    for (i, part) in parts.into_iter().enumerate() {
        let mut w = Writer::new(2);
        w.u32(tag);
        w.0.push(h);
        w.u32((i * READ_COLUMNS) as u32);
        w.u32(columns.len() as u32);
        w.u32(part.len() as u32);
        for &(x, z) in part {
            w.i32(x);
            w.i32(z);
        }
        send(id, w.0);
    }
}
fn send_columns(id: &str, tag: u32, columns: &[(i32, i32)], h: u8, below: u32, above: u32) {
    let parts: Vec<&[(i32, i32)]> = if columns.is_empty() {
        vec![&[]]
    } else {
        columns.chunks(READ_COLUMNS).collect()
    };
    for (i, part) in parts.into_iter().enumerate() {
        let mut w = Writer::new(3);
        w.u32(tag);
        w.0.push(h);
        w.u32(below);
        w.u32(above);
        w.u32((i * READ_COLUMNS) as u32);
        w.u32(columns.len() as u32);
        w.u32(part.len() as u32);
        for &(x, z) in part {
            w.i32(x);
            w.i32(z);
        }
        send(id, w.0);
    }
}

fn flush_work(game: &mut Game<'_>, id: &str) {
    let channel = format!("{id}:{WORK}");
    loop {
        let Some(batch) = with_mod(id, |m| {
            let c = &m.client;
            if c.out.is_empty() {
                return None;
            }
            let mut batch = vec![9u8];
            let mut taken = 0;
            for msg in c.out.iter() {
                if taken > 0 && batch.len() + 4 + msg.len() > MESSAGE {
                    break;
                }
                batch.extend_from_slice(&(msg.len() as u32).to_le_bytes());
                batch.extend_from_slice(msg);
                taken += 1;
            }
            Some((batch, taken, c.out.len()))
        })
        .flatten() else {
            return;
        };
        let (bytes, taken, waiting) = batch;
        if let Err(e) = game.native_net_send_to_server(&channel, &bytes) {
            if waiting > 512 {
                log::debug!("[mod {id}] world work waiting: {e}");
            }
            return;
        }
        with_mod(id, |m| {
            m.client.out.drain(..taken);
        });
    }
}

/// A server plugin channel message: every running SDK mod that opted in
/// through `wants_plugin_messages` gets it as `plugin_message`, on any server
/// (a vanilla one's `minecraft:brand` and the like reach it too). Horizon's
/// own channels never come here; `handle_packet` routes those first.
pub(super) fn plugin_message(game: &mut Game<'_>, channel: &str, data: &[u8]) {
    if !game.native_window() {
        return;
    }
    let channel = channel.to_owned();
    let data = data.to_vec();
    for id in ids() {
        let wants = with_mod(&id, |m| {
            m.started == Some(true) && m.lib.wants_plugin_messages()
        })
        .unwrap_or(false);
        if !wants {
            continue;
        }
        let _ = call(
            game,
            &id,
            Call::PluginMessage {
                channel: channel.clone(),
                data: data.clone(),
            },
        );
    }
}

/// The `net_from_server` hook: answers from the server half.
pub(super) fn from_server(game: &mut Game<'_>, channel: &str, data: &[u8]) {
    if !game.native_window() {
        return;
    }
    // A mod's own `mod_id:name` reply from a server half (native
    // `native_net_send_to_player`) is the same `horizon:mod_net` carrier as
    // the SDK's world-work answers. Only `mod_id:sdk_answer` is the SDK's
    // internal protocol; any other path is the mod's bytes and reaches the
    // clients that opted into `Mod::plugin_message`, as a plain payload would.
    let Some(id) = sdk_mod_on_path(channel, ANSWER) else {
        plugin_message(game, channel, data);
        return;
    };
    let id = id.to_owned();
    let mut r = Reader(data);
    let Some(kind) = r.u8() else { return };
    let done = with_mod(&id, |m| -> Option<()> {
        match kind {
            10 => {
                let (tag, offset, total) = (r.u32()?, r.u32()? as usize, r.u32()? as usize);
                let n = r.u32()? as usize;
                let entry = m
                    .client
                    .surface
                    .entry(tag)
                    .or_insert_with(|| (vec![None; total], vec![false; total]));
                for i in 0..n {
                    let has = r.u8()?;
                    let h = r.i32()?;
                    if let Some(slot) = entry.0.get_mut(offset + i) {
                        *slot = (has == 1).then_some(h);
                        entry.1[offset + i] = true;
                    }
                }
                if entry.1.iter().all(|&b| b) {
                    let (heights, _) = m.client.surface.remove(&tag)?;
                    m.pending
                        .surface
                        .push(world::SurfaceHeights { tag, heights });
                }
            }
            11 => {
                let (tag, offset, total, span) = (
                    r.u32()?,
                    r.u32()? as usize,
                    r.u32()? as usize,
                    r.u32()? as usize,
                );
                let palette = r.strs()?;
                let n = r.u32()? as usize;
                let entry = m.client.columns.entry(tag).or_insert_with(|| Columns {
                    total,
                    span,
                    bases: vec![None; total],
                    blocks: vec![0; total * span],
                    tints: vec![0; total * 3],
                    ..Columns::default()
                });
                let map: Vec<u16> = palette
                    .into_iter()
                    .map(|name| {
                        if let Some(&i) = entry.index.get(&name) {
                            return i;
                        }
                        let i = entry.palette.len() as u16;
                        entry.palette.push(name.clone());
                        entry.index.insert(name, i);
                        i
                    })
                    .collect();
                for i in 0..n {
                    let k = offset + i;
                    let has = r.u8()?;
                    let base = r.i32()?;
                    if k < entry.total {
                        entry.bases[k] = (has == 1).then_some(base);
                    }
                    for j in 0..entry.span {
                        let b = r.u16()? as usize;
                        if k < entry.total {
                            entry.blocks[k * entry.span + j] = map.get(b).copied().unwrap_or(0);
                        }
                    }
                    for t in 0..3 {
                        let v = r.u32()?;
                        if k < entry.total {
                            entry.tints[k * 3 + t] = v;
                        }
                    }
                }
                entry.got += n;
                if entry.got >= entry.total {
                    let e = m.client.columns.remove(&tag)?;
                    m.pending.columns.push(world::ColumnBlocks {
                        tag,
                        palette: e.palette,
                        bases: e.bases,
                        blocks: e.blocks,
                        tints: e.tints,
                    });
                }
            }
            _ => {}
        }
        Some(())
    });
    if done == Some(None) {
        log::warn!("[mod {id}] a bad answer from the server half");
    }
}

// ---- the server half ----------------------------------------------------------------------------------------------

#[derive(Default)]
struct Server {
    /// Each (mod, player)'s requests, in order.
    work: BTreeMap<(String, u128), VecDeque<Vec<u8>>>,
    /// Answers waiting for the channel.
    answers: BTreeMap<(String, u128), VecDeque<Vec<u8>>>,
}

/// The `net_from_client` hook: a player's request for an SDK mod, kept for the tick of their level.
pub(super) fn from_client(game: &mut Game<'_>, player: u128, channel: &str, data: &[u8]) {
    // Only `mod_id:sdk_work` is the SDK's world-work request. A mod's own
    // `mod_id:name` bytes from the client are for a native server half
    // (`dispatch_net_from_client`, called beside this) and must not be fed
    // to the work parser, which would read their first byte as a request kind.
    let Some(id) = sdk_mod_on_path(channel, WORK) else {
        if game.native_window() {
            return;
        }
        let Some(id) = server_plugin_recipient(channel) else {
            return;
        };
        let wants = with_mod(id, |m| {
            m.started == Some(true) && m.lib.wants_server_plugin_messages()
        })
        .unwrap_or(false);
        if wants {
            let _ = call(
                game,
                id,
                Call::ServerPluginMessage {
                    player,
                    channel: channel.to_owned(),
                    data: data.to_vec(),
                },
            );
        }
        return;
    };
    if game.native_window() || !game.native_on(id) {
        return;
    }
    SERVER.with(|s| {
        s.borrow_mut()
            .work
            .entry((id.to_owned(), player))
            .or_default()
            .push_back(data.to_vec())
    });
}

/// A plugin channel message from one player's client, for the server halves
/// that opted into `wants_server_plugin_messages`. Horizon's own channels are
/// routed before this hook, and the SDK's `sdk_work` path never reaches here, so the mod sees only a plain plugin channel packet.
pub(super) fn client_payload(game: &mut Game<'_>, player: u128, channel: &str, data: &[u8]) {
    if game.native_window() || !net::valid_serverbound_payload(channel, data) {
        return;
    }
    let wants: Vec<String> = ids()
        .into_iter()
        .filter(|id| {
            with_mod(id, |m| {
                m.started == Some(true) && m.lib.wants_server_plugin_messages()
            })
            .unwrap_or(false)
        })
        .collect();
    let message = Call::ServerPluginMessage {
        player,
        channel: channel.to_owned(),
        data: data.to_vec(),
    };
    for id in wants {
        let _ = call(game, &id, message.clone());
    }
}

/// A player joined a hosted server, for the server halves that opted into
/// `horizon_sdk_wants_server_player_events`. Read only: the SDK may read the
/// server through its own lookups and write back with `net::send_to_player`.
pub(super) fn server_player_joined(game: &mut Game<'_>, player: u128, name: &str) {
    server_player_event(
        game,
        Call::ServerPlayerJoined {
            player,
            name: name.to_owned(),
        },
    );
}

/// A player left a hosted server, for the server halves that opted into
/// `horizon_sdk_wants_server_player_events`. Read only.
pub(super) fn server_player_left(game: &mut Game<'_>, player: u128, name: &str) {
    server_player_event(
        game,
        Call::ServerPlayerLeft {
            player,
            name: name.to_owned(),
        },
    );
}

fn server_player_event(game: &mut Game<'_>, event: Call) {
    if game.native_window() {
        return;
    }
    for id in ids() {
        let wants = with_mod(&id, |m| {
            m.started == Some(true) && m.lib.wants_server_player_events()
        })
        .unwrap_or(false);
        if wants {
            let _ = call(game, &id, event.clone());
        }
    }
}

/// Keeps a chat message the server just broadcast for the SDK's
/// `net::server_chat()` lookup. Only messages that reached the players are
/// kept; the oldest line falls out once the journal is full.
pub(super) fn server_chat_received(player: u128, name: &str, permission: u8, text: &str) {
    SERVER_CHAT.with(|lines| {
        let mut lines = lines.borrow_mut();
        if lines.len() == SERVER_CHAT_LINES {
            lines.pop_front();
        }
        lines.push_back(net::ServerChatLine {
            uuid: player,
            name: name.to_owned(),
            permission,
            text: text.to_owned(),
        });
    });
}

/// A new world starts a new journal: chat from the last one is not a server half's to read.
pub(super) fn server_chat_clear() {
    SERVER_CHAT.with(|lines| lines.borrow_mut().clear());
}

/// The host's answer to `net::server_chat()`, oldest line first.
fn server_chat_rows() -> Vec<net::ServerChatLine> {
    SERVER_CHAT.with(|lines| lines.borrow().iter().cloned().collect())
}

/// The `level_tick_post` hook: the requests of the players in this level, and the answers that fit.
pub(super) fn level_tick(game: &mut Game<'_>, dimension: &str) {
    if game.native_window() {
        return;
    }
    let has_work = SERVER.with(|s| {
        let s = s.borrow();
        !s.work.is_empty() || !s.answers.is_empty()
    });
    if !has_work {
        return;
    }
    let players = game.native_server_players();
    let mine: Vec<(u128, u8)> = players
        .iter()
        .filter(|p| p.dimension == dimension)
        .map(|p| (p.uuid, p.permission))
        .collect();
    let keys: Vec<(String, u128)> = SERVER.with(|s| s.borrow().work.keys().cloned().collect());
    for (id, player) in keys {
        let Some(&(_, permission)) = mine.iter().find(|(p, _)| *p == player) else {
            continue;
        };
        let work = SERVER
            .with(|s| s.borrow_mut().work.remove(&(id.clone(), player)))
            .unwrap_or_default();
        if !game.native_on(&id) {
            continue;
        }
        // (what a client sends is its own input, run as the console: only for a player at the console's level)
        if permission < CONSOLE_LEVEL {
            static SAID: std::sync::Once = std::sync::Once::new();
            SAID.call_once(|| {
                log::warn!("[mod {id}] world work from {} left out: not a level {CONSOLE_LEVEL} operator (turn cheats on)", chat::uuid(player))
            });
            continue;
        }
        for batch in work {
            let mut r = Reader(&batch);
            if r.u8() != Some(9) {
                continue;
            }
            while let Some(n) = r.u32() {
                let Some(request) = r.take(n as usize) else {
                    break;
                };
                if serve(game, &id, player, dimension, request).is_none() {
                    log::warn!("[mod {id}] a bad request from {}", chat::uuid(player));
                }
            }
        }
    }
    let keys: Vec<(String, u128)> = SERVER.with(|s| s.borrow().answers.keys().cloned().collect());
    for key in keys {
        let channel = format!("{}:{ANSWER}", key.0);
        loop {
            let Some(m) = SERVER.with(|s| {
                s.borrow_mut()
                    .answers
                    .get_mut(&key)
                    .and_then(|q| q.pop_front())
            }) else {
                break;
            };
            if m.len() > 30_000 {
                continue;
            }
            if game.native_net_send_to_player(key.1, &channel, &m).is_err() {
                SERVER.with(|s| {
                    s.borrow_mut()
                        .answers
                        .entry(key.clone())
                        .or_default()
                        .push_front(m)
                });
                break;
            }
        }
    }
    SERVER.with(|s| s.borrow_mut().answers.retain(|_, q| !q.is_empty()));
}

fn answer(id: &str, player: u128, message: Vec<u8>) {
    SERVER.with(|s| {
        s.borrow_mut()
            .answers
            .entry((id.to_owned(), player))
            .or_default()
            .push_back(message)
    });
}

fn serve(
    game: &mut Game<'_>,
    id: &str,
    player: u128,
    dimension: &str,
    request: &[u8],
) -> Option<()> {
    let mut r = Reader(request);
    match r.u8()? {
        0 => {
            let who = chat::uuid(player);
            for line in r.strs()? {
                let line = format!(
                    "execute as {who} at @s run {}",
                    line.trim_start_matches('/')
                );
                if !game.sdk_run_command(&line) {
                    log::warn!("Horizon: mod {id}: command failed: {line}");
                }
            }
        }
        1 => {
            let palette = r.strs()?;
            let filters = r.strs()?;
            let n = r.u32()? as usize;
            let mut runs = Vec::with_capacity(n.min(1 << 16));
            for _ in 0..n {
                let (x, z, y, height) = (r.i32()?, r.i32()?, r.i32()?, r.u32()?);
                let surface = heightmap_of(r.u8()?);
                let block = r.u32()?;
                let only = r.i32()?;
                runs.push(NativeBlockRun {
                    x,
                    z,
                    y,
                    height,
                    surface,
                    block,
                    only: u32::try_from(only).ok(),
                });
            }
            if let Err(e) = game.native_edit_blocks(
                dimension,
                &NativeBlockEdit {
                    palette,
                    filters,
                    runs,
                    neighbour_updates: false,
                    block_entities: Vec::new(),
                },
            ) {
                log::warn!("[mod {id}] edit-blocks left out: {e}");
            }
        }
        2 => {
            let (tag, h, offset, total) = (r.u32()?, r.u8()?, r.u32()?, r.u32()?);
            let columns = r.columns()?;
            let heights = game
                .native_surface_heights(dimension, &columns, heightmap_of(h)?)
                .unwrap_or_else(|_| vec![None; columns.len()]);
            if heights.is_empty() {
                let mut w = Writer::new(10);
                w.u32(tag);
                w.u32(offset);
                w.u32(total);
                w.u32(0);
                answer(id, player, w.0);
            }
            for (k, part) in heights.chunks(MESSAGE / 5).enumerate() {
                let mut w = Writer::new(10);
                w.u32(tag);
                w.u32(offset + (k * (MESSAGE / 5)) as u32);
                w.u32(total);
                w.u32(part.len() as u32);
                for h in part {
                    w.0.push(u8::from(h.is_some()));
                    w.i32(h.unwrap_or(0));
                }
                answer(id, player, w.0);
            }
        }
        3 => {
            let (tag, h, below, above, offset, total) =
                (r.u32()?, r.u8()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?);
            let columns = r.columns()?;
            let span = (below + above) as usize;
            let read = game
                .native_read_columns(dimension, &columns, heightmap_of(h)?, (below, above))
                .unwrap_or_else(|_| NativeColumnBlocks {
                    bases: vec![None; columns.len()],
                    blocks: vec![0; columns.len() * span],
                    tints: vec![0; columns.len() * 3],
                    ..NativeColumnBlocks::default()
                });
            let palette_bytes: usize = read.palette.iter().map(|p| p.len() + 4).sum();
            let per = ((MESSAGE.saturating_sub(palette_bytes + 32)) / (5 + 2 * span + 12)).max(1);
            let starts: Vec<usize> = if columns.is_empty() {
                vec![0]
            } else {
                (0..columns.len()).step_by(per).collect()
            };
            for start in starts {
                let end = (start + per).min(columns.len());
                let mut w = Writer::new(11);
                w.u32(tag);
                w.u32(offset + start as u32);
                w.u32(total);
                w.u32(span as u32);
                w.strs(&read.palette);
                w.u32((end - start) as u32);
                for i in start..end {
                    let base = read.bases.get(i).copied().flatten();
                    w.0.push(u8::from(base.is_some()));
                    w.i32(base.unwrap_or(0));
                    for j in 0..span {
                        w.0.extend_from_slice(
                            &read
                                .blocks
                                .get(i * span + j)
                                .copied()
                                .unwrap_or(0)
                                .to_le_bytes(),
                        );
                    }
                    for t in 0..3 {
                        w.u32(read.tints.get(i * 3 + t).copied().unwrap_or(0));
                    }
                }
                answer(id, player, w.0);
            }
        }
        4 => {
            let speed = r.f32()?;
            game.native_set_flying_speed(player, speed.is_finite().then_some(speed));
        }
        _ => return None,
    }
    Some(())
}

// ---- the camera shake (`render.shake`) ---------------------------------------------------------------------------

#[derive(Default)]
struct Shake {
    jolts: Vec<(f64, f32, f32)>,
}
const SHAKE_DEGREES: [f32; 3] = [3.2, 3.6, 2.4];
impl Shake {
    fn add(&mut self, now: f64, strength: f32, seconds: f32) {
        self.jolts
            .retain(|&(start, secs, _)| now - start < f64::from(secs));
        if self.jolts.len() < 64 {
            self.jolts.push((now, seconds, strength.clamp(0.0, 1.0)));
        }
    }
    fn trauma(&self, now: f64) -> f32 {
        let sum: f32 = self
            .jolts
            .iter()
            .map(|&(start, secs, strength)| {
                let u = ((now - start) as f32 / secs).clamp(0.0, 1.0);
                let left = strength * (1.0 - u) * (1.0 - u);
                if now >= start { left * left } else { 0.0 }
            })
            .sum();
        sum.sqrt().min(1.0)
    }
    fn turn(&self, now: f64) -> Option<[f32; 3]> {
        let amount = self.trauma(now).powi(2);
        if amount <= 0.0 {
            return None;
        }
        let t = now as f32;
        let slow = 1.0 - 0.35 * amount;
        let axis = |k: f32| {
            (shake_noise(t * 2.1 * slow + k * 17.3) * 0.55
                + shake_noise(t * 6.3 * slow + k * 31.7) * 0.35
                + shake_noise(t * 13.0 + k * 53.1) * 0.1)
                * 1.6
        };
        let [p, y, r] = SHAKE_DEGREES;
        Some([
            axis(0.0) * p * amount,
            axis(1.0) * y * amount,
            axis(2.0) * r * amount,
        ])
    }
}
fn shake_noise(x: f32) -> f32 {
    let grad = |i: f32| {
        let h = (i * 127.1).sin() * 43_758.547;
        (h - h.floor()) * 2.0 - 1.0
    };
    let i = x.floor();
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    let a = grad(i) * f;
    let b = grad(i + 1.0) * (f - 1.0);
    a + (b - a) * u
}

// ---- the hooks ----------------------------------------------------------------------------------------------------

impl Game<'_> {
    /// `native_camera_shake`: the SDK mods' shake.
    pub(super) fn sdk_camera_shake(&self, partial: f32, shake: &mut NativeShake) {
        if !self.native_window() {
            return;
        }
        let now = (self.ticks as f64 + f64::from(partial)) / 20.0;
        if let Some([p, y, r]) = SHAKE.with(|s| s.borrow().turn(now)) {
            shake.pitch += p;
            shake.yaw += y;
            shake.roll += r;
        }
    }

    /// `native_render_hand_pose`: SDK mods' added pose for one first-person hand.
    pub(super) fn sdk_render_hand_pose(
        &self,
        hand: horizon_client::first_person::Hand,
        values: (
            &mut f32,
            &mut f32,
            &mut f32,
            &mut f32,
            &mut f32,
            &mut f32,
            &mut f32,
        ),
    ) {
        if !self.native_window() {
            return;
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        let mut pose_values = [
            *values.0, *values.1, *values.2, *values.3, *values.4, *values.5, *values.6,
        ];
        for id in ids() {
            let Some(pose) = with_mod(&id, |m| {
                (m.started == Some(true))
                    .then_some(m.hand_pose[i])
                    .flatten()
            })
            .flatten() else {
                continue;
            };
            add_pose(&mut pose_values, pose);
        }
        *values.0 = pose_values[0];
        *values.1 = pose_values[1];
        *values.2 = pose_values[2];
        *values.3 = pose_values[3];
        *values.4 = pose_values[4];
        *values.5 = pose_values[5];
        *values.6 = pose_values[6];
    }

    /// SDK mods' added pose for the item in one hand, on top of the hand's pose.
    pub(super) fn sdk_render_item_pose(
        &self,
        hand: horizon_client::first_person::Hand,
        values: &mut [f32; 7],
    ) {
        if !self.native_window() {
            return;
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        for id in ids() {
            let Some(pose) = with_mod(&id, |m| {
                (m.started == Some(true))
                    .then_some(m.item_pose[i])
                    .flatten()
            })
            .flatten() else {
                continue;
            };
            add_pose(values, pose);
        }
    }

    /// SDK mods' added pose for the empty arm or the arms under a held map.
    pub(super) fn sdk_render_arm_pose(
        &self,
        hand: horizon_client::first_person::Hand,
        values: &mut [f32; 7],
    ) {
        if !self.native_window() {
            return;
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        for id in ids() {
            let Some(pose) = with_mod(&id, |m| {
                (m.started == Some(true)).then_some(m.arm_pose[i]).flatten()
            })
            .flatten() else {
                continue;
            };
            add_pose(values, pose);
        }
    }

    /// SDK mods' added pose for named parts of the first-person arm model.
    pub(super) fn sdk_arm_part_pose(
        &self,
        hand: horizon_client::first_person::Hand,
        part: &str,
    ) -> [f32; 9] {
        if !self.native_window() {
            return [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        let mut pose = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        for id in ids() {
            let Some(asked) = with_mod(&id, |m| {
                (m.started == Some(true))
                    .then(|| m.arm_part_poses[i].get(part).copied())
                    .flatten()
            })
            .flatten() else {
                continue;
            };
            add_part_pose(&mut pose, asked);
        }
        pose
    }

    /// SDK mods' added pose for one layer of the held item in a first-person hand.
    pub(super) fn sdk_item_part_pose(
        &self,
        hand: horizon_client::first_person::Hand,
        layer: u32,
    ) -> [f32; 9] {
        if !self.native_window() {
            return [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        let mut pose = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        for id in ids() {
            let Some(asked) = with_mod(&id, |m| {
                (m.started == Some(true))
                    .then(|| m.item_part_poses[i].get(&layer).copied())
                    .flatten()
            })
            .flatten() else {
                continue;
            };
            add_part_pose(&mut pose, asked);
        }
        pose
    }

    /// `render.hand_visible`: whether SDK mods let one first-person hand and its item be drawn.
    pub(super) fn sdk_hand_visible(&self, hand: horizon_client::first_person::Hand) -> bool {
        if !self.native_window() {
            return true;
        }
        let i = match hand {
            horizon_client::first_person::Hand::Main => 0,
            horizon_client::first_person::Hand::Off => 1,
        };
        hand_shown(ids().into_iter().map(|id| {
            with_mod(&id, |m| {
                (m.started == Some(true)).then_some(m.hand_visible[i])
            })
            .flatten()
        }))
    }

    /// `hud.hide_layer`: whether SDK mods hide one vanilla HUD layer this frame.
    /// A running mod that hides it wins; mods that are not running have no say.
    pub(super) fn sdk_layer_hidden(&self, layer: &str) -> bool {
        if !self.native_window() {
            return false;
        }
        layer_hidden(ids().into_iter().map(|id| {
            with_mod(&id, |m| {
                (m.started == Some(true))
                    .then(|| m.hidden_layers.get(layer).copied())
                    .flatten()
            })
            .flatten()
        }))
    }

    /// `native_entity_outline`: SDK mods' glow override for one entity.
    pub(super) fn sdk_entity_outline(&self, entity_id: u32, outline: &mut Option<u32>) {
        if !self.native_window() {
            return;
        }
        for id in ids() {
            let asked = with_mod(&id, |m| {
                (m.started == Some(true))
                    .then(|| m.outlines.get(&entity_id).copied())
                    .flatten()
            })
            .flatten();
            if let Some(color) = asked {
                *outline = color;
            }
        }
    }

    /// This frame's block outlines from SDK mods, within their own budget.
    pub(super) fn sdk_world_visuals(&self, rims: &mut Vec<NativeBlockRim>) {
        if !self.native_window() {
            return;
        }
        for id in ids() {
            with_mod(&id, |m| {
                if m.started == Some(true) {
                    rims.extend(m.highlights.drain(..).take(HIGHLIGHTS_PER_MOD));
                }
            });
        }
    }

    /// This frame's light numbers from SDK mods, within their own budget.
    pub(super) fn sdk_light_markers(&self) -> Vec<SdkLightMarker> {
        if !self.native_window() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for id in ids() {
            with_mod(&id, |m| {
                if m.started == Some(true) {
                    out.extend(m.light_markers.drain(..).take(LIGHT_MARKERS_PER_MOD));
                }
            });
        }
        out
    }

    /// `native_render_name_tag`: SDK mods' visibility or words for one entity.
    pub(super) fn sdk_render_name_tag(
        &self,
        entity_id: u32,
        visible: &mut bool,
        text: &mut Option<String>,
    ) {
        if !self.native_window() {
            return;
        }
        for id in ids() {
            with_mod(&id, |m| {
                if m.started != Some(true) {
                    return;
                }
                let Some(tag) = m.name_tags.get(&entity_id) else {
                    return;
                };
                if let Some(value) = tag.visible {
                    *visible = value;
                }
                if let Some(words) = &tag.text {
                    *text = Some(words.clone());
                }
            });
        }
    }

    /// Spawn this frame's particles through the client's own particle limits.
    pub(super) fn sdk_particles(&mut self) {
        if !self.native_window() {
            return;
        }
        let mut wanted = Vec::new();
        for id in ids() {
            with_mod(&id, |m| {
                if m.started == Some(true) {
                    wanted.extend(m.particles.drain(..).take(PARTICLES_PER_MOD));
                }
            });
        }
        for p in wanted {
            let options = ParticleOptions::named(p.name);
            self.native_add_particle(&options, p.at, p.velocity);
        }
    }

    /// `native_mods`: each SDK mod's row on Options > Mods, with its keys.
    pub(super) fn sdk_mods(&mut self, mods: &mut Vec<crate::mod_api::NativeMod>) {
        for id in ids() {
            self.sdk_running(&id);
            let Some((title, keys)) = with_mod(&id, |m| {
                (
                    m.title.clone(),
                    m.keys
                        .iter()
                        .map(|k| [k.name.clone(), k.label.clone(), k.key.clone()])
                        .collect(),
                )
            }) else {
                continue;
            };
            mods.retain(|m| m.id != id);
            mods.push(crate::mod_api::NativeMod {
                id,
                title,
                description: String::new(),
                keys,
            });
        }
    }

    fn sdk_running(&mut self, id: &str) -> bool {
        running(self, id)
    }

    /// Report real wheel movement to the next tick callback without consuming it.
    pub(super) fn sdk_scroll(&self, [horizontal, vertical]: [f64; 2]) {
        if self.pad_synthetic_input()
            || (horizontal == 0.0 && vertical == 0.0)
            || !horizontal.is_finite()
            || !vertical.is_finite()
        {
            return;
        }
        MODS.with_borrow_mut(|mods| {
            for m in mods.iter_mut().filter(|m| {
                m.started == Some(true)
                    && m.lib.version() >= 2
                    && self.native_on(&m.id)
                    && m.pending.events.len() < 256
            }) {
                m.pending.events.push(input::Event::Scroll {
                    horizontal,
                    vertical,
                });
            }
        });
    }

    fn sdk_click(&mut self, attack: bool) {
        if self.player.is_none()
            || self.sleeping.is_some()
            || !self.native_playing()
            || self.screen_over_playing()
            || self.studio.flying()
            || self.replay.playing()
        {
            return;
        }
        if let Some(remote) = self.remote.as_mut() {
            use horizon_client::interaction_input::Button;
            remote
                .input
                .press(if attack { Button::Attack } else { Button::Use });
        } else if attack {
            self.attack_clicks = self.attack_clicks.saturating_add(1);
        } else {
            self.use_clicks = self.use_clicks.saturating_add(1);
        }
    }

    /// `native_key`: a key for the SDK mods' keys bound to it, while playing.
    pub(super) fn sdk_key(&mut self, key: &str, pressed: bool) {
        if self.screen != super::Screen::Playing || self.title.is_some() {
            return;
        }
        for id in ids() {
            if !running(self, &id) {
                continue;
            }
            let keys = with_mod(&id, |m| m.keys.clone()).unwrap_or_default();
            for k in keys {
                if self.native_mod_key(&id, &k.name, &k.key) == key {
                    let event = if pressed {
                        input::Event::KeyDown(k.name)
                    } else {
                        input::Event::KeyUp(k.name)
                    };
                    with_mod(&id, |m| m.pending.events.push(event));
                }
            }
        }
    }

    /// The client half's `chat.tell`: whatever the player themselves could send, as their own
    /// typed line: a `/` command runs, any other goes to the server as chat (its mods, filter and
    /// signature apply), and a private line is `/tell <target> <text>`.
    fn sdk_tell(&mut self, id: &str, target: Option<&str>, text: &str) {
        let line = match target {
            None => text.to_owned(),
            Some(to) => format!("/tell {to} {text}"),
        };
        if let Err(e) = self.native_send_chat(&line) {
            log::debug!("[mod {id}] tell: {e}");
        }
    }

    /// Lets the SDK mods see the player's outgoing line before it is sent (SDK 0.4, the opt-in
    /// `horizon_sdk_wants_player_chat` export). Runs in order; a mod may cancel the line or send
    /// words in its place, and the last mod that answers decides. None when a mod cancelled or
    /// the line became empty; otherwise the text to send (changed or not).
    pub(super) fn sdk_player_chat(&mut self, message: &str) -> Option<String> {
        if !self.native_window() {
            return Some(message.to_owned());
        }
        let mut current = message.to_owned();
        for id in ids() {
            let wants = with_mod(&id, |m| {
                m.started == Some(true) && m.lib.wants_player_chat()
            })
            .unwrap_or(false);
            if !wants {
                continue;
            }
            let Some(reply) = call(self, &id, Call::PlayerChat(current.clone())) else {
                continue;
            };
            for out in &reply.out {
                if let host::Output::ChatAct { action } = out {
                    match action {
                        horizon_mod_sdk::chat::Action::Send => {}
                        horizon_mod_sdk::chat::Action::Cancel => return None,
                        horizon_mod_sdk::chat::Action::Replace(text) => {
                            let text = text.trim().to_owned();
                            if text.is_empty() {
                                return None;
                            }
                            current = text;
                        }
                    }
                }
            }
        }
        Some(current)
    }

    /// Incoming chat for the SDK mods (SDK 0.3 `Mod::chat` and 0.4 `Mod::chat_info` /
    /// `Mod::incoming_chat`): the line the player is about to see, after the native hook settled
    /// it. Each started mod that registered `on_chat` gets the shown line's plain text through
    /// `Mod::chat`; a mod that exported the chat-info opt-in also gets `Mod::chat_info` with the
    /// system/overlay/sender/chat-type fields. Then a mod that exported the incoming-chat opt-in
    /// gets `Mod::incoming_chat` and may cancel the line or show plain text instead, the last one
    /// that answers deciding. The read-only callbacks see the line as the native hook left it,
    /// before any rewrite. False when a mod cancelled the line; otherwise true, with `line` set to
    /// what shows (changed or not).
    pub(super) fn sdk_chat_received(
        &mut self,
        system: bool,
        overlay: bool,
        sender: u128,
        chat_type: Option<i32>,
        line: &mut Text,
    ) -> bool {
        if !self.native_window() {
            return true;
        }
        let text = line.plain();
        self.sdk_chat_line(&text);
        let chat_type_name = chat_type
            .zip(self.remote.as_ref().map(|r| r.registries.as_ref()))
            .and_then(|(id, registries)| registries.name("minecraft:chat_type", id))
            .unwrap_or("")
            .to_owned();
        let chat_line = horizon_mod_sdk::chat::ChatLine {
            text,
            system,
            overlay,
            sender: if sender == 0 {
                String::new()
            } else {
                chat::uuid(sender)
            },
            chat_type: chat_type_name,
        };
        for id in ids() {
            let wants = with_mod(&id, |m| m.started == Some(true) && m.lib.wants_chat_info())
                .unwrap_or(false);
            if wants {
                call(self, &id, Call::ChatInfo(chat_line.clone()));
            }
        }
        self.sdk_incoming_chat(line)
    }

    /// Lets the SDK mods change or cancel the incoming line (SDK 0.4, the opt-in
    /// `horizon_sdk_wants_incoming_chat` export). Runs in order over the shown plain text; a mod
    /// may cancel the line or show plain text in its place, and the last mod that answers decides
    /// (a rewrite drops the line's colours, the rewritten line is plain). False when a mod
    /// cancelled; otherwise true, with `line` set to what shows.
    fn sdk_incoming_chat(&mut self, line: &mut Text) -> bool {
        let mut current = line.plain();
        let mut changed = false;
        for id in ids() {
            let wants = with_mod(&id, |m| {
                m.started == Some(true) && m.lib.wants_incoming_chat()
            })
            .unwrap_or(false);
            if !wants {
                continue;
            }
            let Some(reply) = call(self, &id, Call::IncomingChat(current.clone())) else {
                continue;
            };
            for out in &reply.out {
                if let host::Output::ChatAct { action } = out
                    && !chat::apply_chat_answer(&mut current, &mut changed, action)
                {
                    return false;
                }
            }
        }
        if changed {
            *line = Text::literal(&current);
        }
        true
    }

    /// `Mod::disconnect` for each started mod that opted in, when the player is
    /// dropped from a server: `reason` the server's message as plain text,
    /// empty when it gave none. Not called for an intentional leave or the
    /// single-player world closing.
    pub(super) fn sdk_disconnect(&mut self, reason: &str) {
        if !self.native_window() {
            return;
        }
        let reason = reason.to_owned();
        for id in ids() {
            let wants = with_mod(&id, |m| m.started == Some(true) && m.lib.wants_disconnect())
                .unwrap_or(false);
            if wants {
                call(self, &id, Call::Disconnect(reason.clone()));
            }
        }
    }

    /// `Mod::chat` for each started mod that registered `on_chat`.
    fn sdk_chat_line(&mut self, text: &str) {
        let text = text.to_owned();
        for id in ids() {
            let on =
                with_mod(&id, |m| m.started == Some(true) && m.registration.chat).unwrap_or(false);
            if !on {
                continue;
            }
            call(self, &id, Call::Chat(text.clone()));
        }
    }

    /// A server mod's `chat.tell`, in the level being ticked with the acting player swapped in:
    /// a `/` command runs as that player (their permission level checks it), and a line goes to
    /// everyone, a system chat line, as `/tellraw @a {"text": ...}` (Bukkit's `broadcastMessage`)
    /// and before its mods' `broadcast_message` hook. `target` names one `native_server_players`
    /// player: only they get the line, and nobody when they are not on.
    fn sdk_server_tell(&mut self, id: &str, target: Option<&str>, text: &str) {
        if target.is_none() {
            if let Some(command) = text.strip_prefix('/') {
                if !self.run_command(command) {
                    log::debug!("[mod {id}] tell: the command {text:?} failed");
                }
                return;
            }
        }
        let line = Text::literal(text);
        match target {
            None => self.native_broadcast(line),
            Some(to) => {
                let Some(player) = self
                    .native_server_players()
                    .into_iter()
                    .find(|p| p.name == to)
                else {
                    log::debug!("[mod {id}] tell: no player {to:?} is on");
                    return;
                };
                self.native_tell(player.uuid, line);
            }
        }
    }

    /// `net.send_raw`: one serverbound plugin channel packet to the server this
    /// window is on, with the channel rules and 32 767 byte cap of vanilla's
    /// `ServerboundCustomPayloadPacket`. Not when the game runs a server.
    fn sdk_send_raw(&mut self, channel: &str, data: &[u8]) {
        if !net::valid_serverbound_payload(channel, data) {
            log::debug!("[sdk net] bad packet {channel:?} ({} bytes)", data.len());
            return;
        }
        if let Err(e) = self.native_send_packet(
            horizon_client::mod_api::ServerboundPlayPacket::CustomPayload(
                horizon_protocol::packets::configuration::CustomPayload {
                    channel: channel.to_owned(),
                    data: data.to_vec(),
                },
            ),
        ) {
            log::debug!("[sdk net] {e}");
        }
    }

    /// `native_tick`: each SDK mod's tick on the window; on a server, nothing (its half runs in `level_tick_post`).
    pub(super) fn sdk_tick(&mut self) {
        if !self.native_window() {
            return;
        }
        let mut wants_stats = false;
        for id in ids() {
            if !running(self, &id) {
                continue;
            }
            wants_stats |= with_mod(&id, |m| m.lib.version() >= 2).unwrap_or(false);
            horizon_client::sdk_carry::untaken();
            let Some(ticks) = with_mod(&id, |m| {
                if !m.registration.tick {
                    return None;
                }
                m.ticks += 1;
                Some(m.ticks)
            })
            .flatten() else {
                call(self, &id, Call::Sync);
                flush_work(self, &id);
                continue;
            };
            call(self, &id, Call::Tick(ticks));
            flush_work(self, &id);
        }
        if wants_stats || self.prebuilt_wants_stats() {
            self.mod_refresh_stats();
        }
    }

    /// `native_frame`: each SDK mod's frame.
    pub(super) fn sdk_frame(&mut self, elapsed: std::time::Duration) {
        if !self.native_window() {
            return;
        }
        world_primitives_hook::clear();
        let turn = horizon_client::sdk_carry::turn();
        if turn != 0.0 && self.screen == super::Screen::Playing && self.player.is_some() {
            self.yaw += turn * elapsed.as_secs_f32().min(0.1) * 20.0;
        }
        frame_visuals::reset();
        for id in ids() {
            let on =
                with_mod(&id, |m| m.started == Some(true) && m.registration.frame).unwrap_or(false);
            if on && self.native_on(&id) {
                call(self, &id, Call::Frame(elapsed.as_secs_f32()));
            }
        }
        frame_visuals::publish();
        self.sdk_particles();
    }

    /// `native_command`: a command one of the SDK mods registered; true when it ran it.
    pub(super) fn sdk_command(&mut self, command: &str) -> bool {
        let line = command.trim_start_matches('/');
        let (name, args) = line.split_once(' ').unwrap_or((line, ""));
        if !self.native_window() {
            return false;
        }
        for id in ids() {
            if !running(self, &id) {
                continue;
            }
            let mine = with_mod(&id, |m| m.registration.commands.iter().any(|c| c == name))
                .unwrap_or(false);
            if !mine {
                continue;
            }
            let reply = call(
                self,
                &id,
                Call::Command {
                    name: name.to_owned(),
                    args: args.trim_start().to_owned(),
                },
            );
            match reply.and_then(|r| r.command) {
                Some(Ok(Some(t))) => chat(self, Text::literal(t)),
                Some(Err(t)) => chat(self, Text::literal(t).with_color(text::RED)),
                _ => {}
            }
            flush_work(self, &id);
            return true;
        }
        false
    }

    /// `native_hud`: each SDK mod's panel.
    pub(super) fn sdk_hud(
        &mut self,
        batch: &mut horizon_client::hud::HudBatch,
        corners: &mut horizon_client::extras_hud::Corners,
    ) {
        if !self.native_window() {
            return;
        }
        use horizon_client::extras::Corner;
        for id in ids() {
            let Some(Some((corner, lines))) = with_mod(&id, |m| {
                if m.started == Some(true) {
                    m.panel.clone()
                } else {
                    None
                }
            }) else {
                continue;
            };
            let corner = match corner {
                hud::Corner::TopLeft => Corner::TopLeft,
                hud::Corner::TopRight => Corner::TopRight,
                hud::Corner::BottomLeft => Corner::BottomLeft,
                hud::Corner::BottomRight => Corner::BottomRight,
            };
            if self.debug && corner == Corner::TopLeft {
                continue;
            }
            let lines: Vec<(&str, u32)> =
                lines.iter().map(|l| (l.text.as_str(), l.color)).collect();
            horizon_client::extras_hud::draw_lines(batch, &self.gui.atlas, corners, corner, &lines);
        }
    }

    fn sdk_screen_of(&self, screen: &NativeScreenView<'_>) -> Option<String> {
        if screen.id != "mod" {
            return None;
        }
        let shown = self.native_mod_screen()?;
        ids().into_iter().find(|id| id == shown)
    }

    /// `native_screen_render_post`: an SDK mod's screen, from its centre.
    pub(super) fn sdk_screen_render_post(
        &self,
        batch: &mut horizon_client::hud::HudBatch,
        screen: &NativeScreenView<'_>,
    ) {
        let Some(id) = self.sdk_screen_of(screen) else {
            return;
        };
        let Some(Some(draws)) = with_mod(&id, |m| m.screen.clone()) else {
            return;
        };
        self.sdk_draw(batch, &draws);
    }

    fn sdk_draw(&self, batch: &mut horizon_client::hud::HudBatch, draws: &[ui::Draw]) {
        let (cx, cy) = (batch.width / 2.0, batch.height / 2.0);
        for d in draws {
            match d {
                ui::Draw::Fill((r, c)) => {
                    self.native_fill(batch, [cx + r.x, cy + r.y, r.w, r.h], *c)
                }
                ui::Draw::Quad((p, c)) if p.len() >= 4 => self.native_quad(
                    batch,
                    std::array::from_fn(|i| [cx + p[i].x, cy + p[i].y]),
                    *c,
                ),
                ui::Draw::Quad(_) => {}
                ui::Draw::Sprite((name, r, _)) => {
                    let [w, h] = self.native_sprite_size(name).unwrap_or([r.w, r.h]);
                    self.native_sprite(
                        batch,
                        name,
                        [0.0, 0.0, w, h],
                        [cx + r.x, cy + r.y, r.w, r.h],
                    );
                }
                ui::Draw::Item((item, model, at, scale)) => {
                    let at = [cx + at.x, cy + at.y];
                    if model.is_empty() {
                        self.native_item(batch, item, at, 16.0 * scale);
                    } else {
                        self.native_item_model(batch, item, model, at, 16.0 * scale);
                    }
                }
                ui::Draw::Text((t, at, c, centred)) => {
                    let x = if *centred {
                        cx + at.x - (self.native_text_width(t) / 2.0).floor()
                    } else {
                        cx + at.x
                    };
                    self.native_text(batch, t, [x, cy + at.y], *c, true);
                }
            }
        }
    }

    /// `native_screen_mouse_button_pressed_pre`: a click on an SDK mod's screen.
    pub(super) fn sdk_screen_click(
        &self,
        screen: &NativeScreenView<'_>,
        button: i32,
        canceled: &mut bool,
    ) {
        let Some(id) = self.sdk_screen_of(screen) else {
            return;
        };
        if !(0..=2).contains(&button) {
            return;
        }
        let [cx, cy] = gui_centre(self);
        let [x, y] = screen.mouse;
        let click = input::Click {
            x: x - cx,
            y: y - cy,
            button: button as u32,
        };
        with_mod(&id, |m| {
            m.pending.events.push(input::Event::ScreenClick(click))
        });
        *canceled = true;
    }

    /// `native_screen_key_pressed_pre`: a key on an SDK mod's screen that types no text; Escape stays the game's.
    pub(super) fn sdk_screen_key(
        &self,
        screen: &NativeScreenView<'_>,
        key: &str,
        canceled: &mut bool,
    ) {
        let Some(id) = self.sdk_screen_of(screen) else {
            return;
        };
        if key == "key.keyboard.escape" {
            return;
        }
        let name = key.strip_prefix("key.keyboard.").unwrap_or(key);
        let types_text = name.chars().count() == 1
            || name == "space"
            || name.starts_with("keypad.") && name.len() == 8;
        if !types_text {
            with_mod(&id, |m| {
                m.pending.typed.push(input::Typed::Key(key.to_owned()))
            });
        }
        *canceled = true;
    }

    /// `native_screen_char_typed_pre`: a character typed on an SDK mod's screen.
    pub(super) fn sdk_screen_char(
        &self,
        screen: &NativeScreenView<'_>,
        c: char,
        canceled: &mut bool,
    ) {
        let Some(id) = self.sdk_screen_of(screen) else {
            return;
        };
        with_mod(&id, |m| {
            m.pending.typed.push(input::Typed::Text(c.to_string()))
        });
        *canceled = true;
    }

    /// `native_register_commands`: the SDK mods' commands in the server's tree (the window's `native_command` runs them).
    pub(super) fn sdk_register_commands(
        &mut self,
        commands: &mut Vec<crate::mod_api::NativeCommand>,
    ) {
        let names = COMMANDS.lock().map(|c| c.clone()).unwrap_or_default();
        for (id, name) in names {
            if self.native_on(&id) {
                commands.push(crate::mod_api::NativeCommand::op(
                    &format!("{name} [args:text]"),
                    CONSOLE_LEVEL,
                ));
            }
        }
    }

    /// `native_client_level_load`.
    pub(super) fn sdk_client_level_load(&mut self, dimension: &str) {
        for id in ids() {
            with_mod(&id, |m| m.client.level = Some(dimension.to_owned()));
        }
    }

    /// `native_client_level_unload`: on leaving the world, each SDK mod hears `left-world` on its first command (as
    /// the fork told it), its waiting world work is dropped, and every sound stops.
    pub(super) fn sdk_client_level_unload(&mut self, dimension: &str) {
        if !self.native_window() {
            return;
        }
        let mut any = false;
        for id in ids() {
            let left = with_mod(&id, |m| {
                let left = m.client.level.as_deref() == Some(dimension);
                if left {
                    m.client.level = None;
                }
                left
            })
            .unwrap_or(false);
            if !left {
                continue;
            }
            any = true;
            let (started, first) = with_mod(&id, |m| {
                (m.started, m.registration.commands.first().cloned())
            })
            .unwrap_or_default();
            if started == Some(true) {
                with_mod(&id, |m| m.client.leaving = true);
                if let Some(name) = first {
                    call(
                        self,
                        &id,
                        Call::Command {
                            name,
                            args: "left-world".into(),
                        },
                    );
                }
                with_mod(&id, |m| {
                    m.client.leaving = false;
                    m.client.out.clear();
                    m.client.surface.clear();
                    m.client.columns.clear();
                });
            }
        }
        if any {
            horizon_client::sdk_carry::reset();
            self.audio.stop_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::hand_visual::engine_use_animation;
    use super::{add_part_pose, add_pose, chat::apply_chat_answer, remember_part_pose, snapshot};
    use horizon_client::sdk_visuals::{hand_shown, last_glint, layer_hidden};
    use std::collections::BTreeMap;

    /// The SDK's world-work protocol rides `horizon:mod_net` on the
    /// `sdk_work`/`sdk_answer` paths. A mod's own `mod_id:name` bytes on any
    /// other path must not be mistaken for that protocol: the client-side
    /// answer path hands them on as `Mod::plugin_message`, and the server-side
    /// work path refuses them, instead of reading their first byte as a request
    /// kind.
    #[test]
    fn camera_shake_clamps_decays_and_expires() {
        super::SHAKE.with(|shake| {
            let mut state = shake.borrow_mut();
            *state = super::Shake::default();
            state.add(10.0, 3.0, 2.0);
            assert!((state.trauma(10.0) - 1.0).abs() < 1e-6);
            assert!((state.trauma(11.0) - 0.25).abs() < 1e-6);
            assert!(state.turn(10.0).is_some());
            assert_eq!(state.trauma(12.0), 0.0);
            state.add(12.0, 1.0, 1.0);
            assert_eq!(state.trauma(12.0), 1.0);
            assert_eq!(state.trauma(11.0), 0.0);
        });
    }

    #[test]
    fn only_the_sdk_paths_belong_to_the_work_protocol() {
        // The SDK's own paths, with the mod id before the colon.
        assert_eq!(
            super::sdk_mod_on_path("mymod:sdk_work", super::WORK),
            Some("mymod")
        );
        assert_eq!(
            super::sdk_mod_on_path("mymod:sdk_answer", super::ANSWER),
            Some("mymod")
        );
        // A mod's own reply channel is not the work protocol on either side.
        assert_eq!(super::sdk_mod_on_path("mymod:state", super::WORK), None);
        assert_eq!(super::sdk_mod_on_path("mymod:state", super::ANSWER), None);
        // A path that merely carries the name is not an exact match.
        assert_eq!(super::sdk_mod_on_path("mymod:sdk_work2", super::WORK), None);
        // No namespace: not a mod message at all.
        assert_eq!(super::sdk_mod_on_path("sdk_work", super::WORK), None);
    }

    #[test]
    fn a_mods_own_channel_reaches_the_server_half_but_the_work_channel_does_not() {
        assert_eq!(super::server_plugin_recipient("mymod:state"), Some("mymod"));
        assert_eq!(super::server_plugin_recipient("mymod:sdk_work"), None);
        assert_eq!(
            super::server_plugin_recipient("mymod:sdk_work2"),
            Some("mymod")
        );
        assert_eq!(
            super::server_plugin_recipient("mymod:sdk_answer"),
            Some("mymod")
        );
        assert_eq!(super::server_plugin_recipient("state"), None);
    }

    /// `net::server_chat()` reads only chat that reached the players: the
    /// host keeps the last 64 lines in order and forgets them with the world.
    #[test]
    fn the_server_chat_journal_keeps_broadcast_lines_in_order() {
        super::server_chat_clear();
        super::server_chat_received(1, "Alice", 4, "one");
        super::server_chat_received(2, "Bob", 0, "two");
        let rows = super::server_chat_rows();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].uuid, 1);
        assert_eq!(rows[0].name, "Alice");
        assert_eq!(rows[0].permission, 4);
        assert_eq!(rows[0].text, "one");
        assert_eq!(rows[1].text, "two");

        for i in 0..=super::SERVER_CHAT_LINES {
            super::server_chat_received(3, "Carol", 1, &format!("line {i}"));
        }
        let rows = super::server_chat_rows();
        assert_eq!(rows.len(), super::SERVER_CHAT_LINES);
        assert_eq!(rows[0].text, "line 1");
        assert_eq!(rows.last().unwrap().text, "line 64");

        super::server_chat_clear();
        assert!(super::server_chat_rows().is_empty());
    }

    /// `clipboard::get` reports what Ctrl+V pastes: the live clipboard read,
    /// so a mod sees text copied outside the game, not a stale copy of the
    /// game's own last copy.
    #[test]
    fn the_snapshot_clipboard_is_the_one_paste_uses() {
        use horizon_client::clipboard::{Clipboard, MemoryClipboard};

        let mut clipboard = MemoryClipboard("copied in a browser".into());
        assert_eq!(super::clipboard_text(&mut clipboard), "copied in a browser");
        clipboard.set("written by the game");
        assert_eq!(super::clipboard_text(&mut clipboard), "written by the game");
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn main_hand_snapshot_preserves_item_components() {
        use horizon_client::{command::snbt::parse_fully, items::ItemStack};
        use horizon_world::nbt::Tag;

        let mut game = crate::game::native_machines::tests::server_game();
        assert!(snapshot(&mut game).held.is_none());

        let name = Tag::String("Carved Sword".into());
        let custom_data = Tag::compound([("animation", Tag::String("inspect".into()))]);
        let mut stack = ItemStack::new("minecraft:diamond_sword", 1);
        stack.data_mut().custom_name = Some(name.clone());
        stack
            .data_mut()
            .set_other("minecraft:custom_data", Some(custom_data.clone()));
        game.inventory[4] = Some(stack);
        game.selected = 4;

        let held = snapshot(&mut game).held.unwrap();
        assert_eq!(
            (held.id.as_str(), held.count, held.slot),
            ("minecraft:diamond_sword", 1, 4),
        );
        assert_eq!(
            parse_fully(held.custom_name.as_deref().unwrap()).unwrap(),
            name,
        );
        assert_eq!(
            parse_fully(held.custom_data.as_deref().unwrap()).unwrap(),
            custom_data,
        );
    }

    /// `hud.hud_layers` reports the layers the HUD draws this frame: F1 hides
    /// them all, spectator keeps only the boss bar, the chat option drops the
    /// chat, and an objective or a title is listed only while it shows.
    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn hud_layers_follow_the_same_switches_the_hud_draws_with() {
        use horizon_client::text::Text;
        use horizon_mod_sdk::hud::VanillaLayer;

        let mut game = crate::game::native_machines::tests::server_game();
        game.player = Some(
            horizon_client::motion::PlayerMotion::new(
                game.motion,
                horizon_core::geometry::Vec3::new(0.5, 65.0, 0.5),
            )
            .unwrap(),
        );
        let shown = |g: &crate::game::Game<'_>| g.sdk_hud_layers();

        game.settings.chat_visibility = 2;
        assert!(!shown(&game).contains(&VanillaLayer::Chat));

        game.settings.chat_visibility = 0;
        let combat = shown(&game);
        assert!(combat.contains(&VanillaLayer::Chat));
        assert!(combat.contains(&VanillaLayer::Hotbar));
        assert!(!combat.contains(&VanillaLayer::ScoreboardSidebar));
        assert!(!combat.contains(&VanillaLayer::Title));

        game.titles.set_title(Text::literal("Hello"));
        let sb = &mut game.score.board;
        assert!(sb.add_objective(
            "kills",
            horizon_client::scoreboard::CRITERIA_DUMMY,
            horizon_client::scoreboard::literal("Kills"),
            horizon_client::scoreboard::RenderType::Integer,
            false,
            None,
        ));
        sb.set_display_objective(horizon_client::scoreboard::SLOT_SIDEBAR, Some("kills"));
        let with_title = shown(&game);
        assert!(with_title.contains(&VanillaLayer::ScoreboardSidebar));
        assert!(with_title.contains(&VanillaLayer::Title));

        game.ui.hide_gui = true;
        assert!(shown(&game).is_empty());

        game.ui.hide_gui = false;
        game.mode = horizon_client::command::args::GameMode::Spectator;
        assert_eq!(shown(&game), Vec::new());
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn ridden_boat_rowing_reads_the_interpolated_paddle_phases() {
        use crate::game::boats::Boat;
        use horizon_core::geometry::Vec3;
        use std::{f32::consts::PI, time::Duration};

        let mut game = crate::game::native_machines::tests::server_game();
        game.player = Some(crate::game::PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
        let mut boat = Boat::new(42, "bamboo".into(), Vec3::ZERO, 0.0);
        boat.paddle_controller = true;
        boat.paddling = [true, false];
        boat.paddles = [PI / 2.0, 0.0];
        game.boats.push(boat);

        assert_eq!(game.sdk_boat_rowing(), None);
        game.riding = Some(42);
        game.clock.advance(Duration::from_millis(25));
        let rowing = game.sdk_boat_rowing().unwrap();
        assert_eq!(rowing.boat_id, 42);
        assert!((rowing.phase[0].unwrap() - 7.0 * PI / 16.0).abs() < 1e-6);
        assert_eq!(rowing.phase[1], None);
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn sleep_state_tracks_bed_and_wake_transition() {
        use horizon_core::geometry::Vec3;
        use horizon_mod_sdk::game::SleepState;

        let mut game = crate::game::native_machines::tests::server_game();
        assert_eq!(game.sdk_sleep_state(), None);
        game.player = Some(crate::game::PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
        assert_eq!(game.sdk_sleep_state(), Some(SleepState::Awake));

        game.sleeping = Some([3, 64, 5]);
        game.sleep_timer = 37;
        assert_eq!(
            game.sdk_sleep_state(),
            Some(SleepState::Sleeping {
                bed: [3, 64, 5],
                elapsed_ticks: 37,
            })
        );

        game.wake_up();
        assert_eq!(
            game.sdk_sleep_state(),
            Some(SleepState::Waking { elapsed_ticks: 0 })
        );
        for _ in 0..9 {
            game.tick_sleep();
        }
        assert_eq!(
            game.sdk_sleep_state(),
            Some(SleepState::Waking { elapsed_ticks: 9 })
        );
        game.tick_sleep();
        assert_eq!(game.sdk_sleep_state(), Some(SleepState::Awake));
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn hand_frame_keeps_the_outgoing_item_and_interpolates_each_hand() {
        use horizon_client::{
            first_person::{Hand, SwingAnimation},
            items::ItemStack,
        };
        use horizon_core::geometry::Vec3;

        let mut game = crate::game::native_machines::tests::server_game();
        assert_eq!(game.sdk_hand_frame(), None);
        game.player = Some(crate::game::PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
        game.inventory[0] = Some(ItemStack::new("minecraft:carrot", 1));
        game.inventory[1] = Some(ItemStack::new("minecraft:diamond_sword", 1));
        game.offhand = Some(ItemStack::new("minecraft:torch", 2));
        game.reset_studio_hand_state();

        game.selected = 1;
        game.swing
            .start_if_able(Hand::Off, SwingAnimation::DEFAULT, 4);
        game.swing.tick();
        game.tick_hand();
        game.clock.advance(std::time::Duration::from_millis(25));

        let tick = game.sdk_hand_state().unwrap();
        assert_eq!(tick.equip_height, [0.6, 1.0]);
        assert_eq!(tick.swing.unwrap().progress, 0.25);

        let frame = game.sdk_hand_frame().unwrap();
        assert_eq!(frame.equip_height, [0.8, 1.0]);
        assert_eq!(frame.swing_progress, [0.0, 0.125]);
        let [main, off] = frame.items.map(Option::unwrap);
        assert_eq!((main.id.as_str(), main.slot), ("minecraft:carrot", 0));
        assert_eq!(
            (off.id.as_str(), off.slot, off.count),
            ("minecraft:torch", 40, 2)
        );
        assert_eq!(
            game.mod_held(game.selected).unwrap().id,
            "minecraft:diamond_sword"
        );

        game.tick_hand();
        game.tick_hand();
        let main = game.sdk_hand_frame().unwrap().items[0].take().unwrap();
        assert_eq!(
            (main.id.as_str(), main.slot),
            ("minecraft:diamond_sword", 1)
        );
    }

    #[test]
    fn one_running_mod_hides_a_hand_and_an_inactive_one_does_not() {
        assert!(hand_shown([]));
        assert!(hand_shown([Some(true), None]));
        assert!(!hand_shown([Some(true), Some(false)]));
        assert!(!hand_shown([Some(true), None, Some(false), Some(true)]));
        assert!(hand_shown([Some(true), None, Some(true)]));
    }

    #[test]
    fn a_layer_is_hidden_when_a_running_mod_hides_it() {
        assert!(!layer_hidden([]));
        assert!(!layer_hidden([Some(true), None]));
        assert!(layer_hidden([Some(false)]));
        assert!(layer_hidden([Some(true), Some(false)]));
        assert!(!layer_hidden([Some(true), Some(true)]));
    }

    /// The last mod that answers decides what the player sees: a rewrite
    /// replaces the earlier words, a blank rewrite and a cancel hide the line,
    /// and `Send` leaves the text the native hook showed.
    #[test]
    fn an_incoming_chat_answer_chooses_the_shown_line() {
        use horizon_mod_sdk::chat::Action;
        let mut current = "original".to_owned();
        let mut replaced = false;
        assert!(apply_chat_answer(
            &mut current,
            &mut replaced,
            &Action::Send
        ));
        assert_eq!(current, "original");
        assert!(!replaced);
        assert!(apply_chat_answer(
            &mut current,
            &mut replaced,
            &Action::Replace("  hello  ".into())
        ));
        assert_eq!(current, "hello");
        assert!(replaced);
        assert!(apply_chat_answer(
            &mut current,
            &mut replaced,
            &Action::Replace("second".into())
        ));
        assert_eq!(current, "second");
        assert!(!apply_chat_answer(
            &mut current,
            &mut replaced,
            &Action::Replace("   ".into())
        ));
        assert_eq!(current, "second");
        assert!(apply_chat_answer(
            &mut current,
            &mut replaced,
            &Action::Send
        ));
        assert!(!apply_chat_answer(
            &mut current,
            &mut replaced,
            &Action::Cancel
        ));
    }

    #[test]
    fn poses_from_mods_add_up_and_stay_bounded() {
        let mut pose = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        add_pose(&mut pose, [1.0, -2.0, 0.0, 30.0, 0.0, 0.0, 1.0]);
        add_pose(&mut pose, [2.0, 0.0, 0.0, -10.0, 0.0, 0.0, 2.0]);
        assert_eq!(pose, [3.0, -2.0, 0.0, 20.0, 0.0, 0.0, 2.0]);
        add_pose(&mut pose, [100.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(pose, [16.0, -2.0, 0.0, 20.0, 0.0, 0.0, 2.0]);
    }

    #[test]
    fn the_last_loaded_running_mod_makes_the_choice() {
        let ids = vec!["one:first".to_owned(), "two:last".to_owned()];
        let choices = [("one:first", Some(0.25)), ("two:last", Some(0.75))];
        let read = |id: &str| {
            choices
                .iter()
                .find(|(name, _)| *name == id)
                .and_then(|(_, value)| *value)
        };
        assert_eq!(
            super::hand_visual::last_running_mod(ids.clone(), read),
            Some(0.75)
        );

        let choices = [("one:first", Some(0.25)), ("two:last", None)];
        let read = |id: &str| {
            choices
                .iter()
                .find(|(name, _)| *name == id)
                .and_then(|(_, value)| *value)
        };
        assert_eq!(
            super::hand_visual::last_running_mod(ids.clone(), read),
            Some(0.25)
        );

        let choices = [("one:first", None::<f64>), ("two:last", None)];
        let read = |id: &str| {
            choices
                .iter()
                .find(|(name, _)| *name == id)
                .and_then(|(_, value)| *value)
        };
        assert_eq!(super::hand_visual::last_running_mod(ids, read), None);
        assert_eq!(
            super::hand_visual::last_running_mod(Vec::<String>::new(), |_| Some(1.0)),
            None
        );
    }

    #[test]
    fn the_last_running_mods_glint_choice_wins() {
        assert_eq!(last_glint([None, None]), None);
        assert_eq!(last_glint([Some(true), None]), Some(true));
        assert_eq!(last_glint([Some(true), Some(false)]), Some(false));
        assert_eq!(last_glint([None, Some(false), Some(true)]), Some(true));
    }

    #[test]
    fn sdk_use_animation_variants_reach_the_engine() {
        use horizon_mod_sdk::render::UseAnimation as Sdk;
        use horizon_world::consumable::UseAnimation as Engine;

        let pairs = [
            (Sdk::None, Engine::None),
            (Sdk::Eat, Engine::Eat),
            (Sdk::Drink, Engine::Drink),
            (Sdk::Block, Engine::Block),
            (Sdk::Bow, Engine::Bow),
            (Sdk::Trident, Engine::Trident),
            (Sdk::Crossbow, Engine::Crossbow),
            (Sdk::Spyglass, Engine::Spyglass),
            (Sdk::TootHorn, Engine::TootHorn),
            (Sdk::Brush, Engine::Brush),
            (Sdk::Bundle, Engine::Bundle),
            (Sdk::Spear, Engine::Spear),
        ];
        for (sdk, engine) in pairs {
            assert_eq!(engine_use_animation(sdk), engine);
        }
    }

    #[test]
    fn the_last_running_mods_use_animation_choice_wins() {
        use horizon_world::consumable::UseAnimation as Engine;

        let ids = vec!["one:first".to_owned(), "two:last".to_owned()];
        let choices = [("one:first", Some(Engine::Eat)), ("two:last", None)];
        let read = |id: &str| {
            choices
                .iter()
                .find(|(name, _)| *name == id)
                .and_then(|(_, value)| *value)
        };
        assert_eq!(
            super::hand_visual::last_running_mod(ids.clone(), read),
            Some(Engine::Eat)
        );

        let choices = [
            ("one:first", Some(Engine::Eat)),
            ("two:last", Some(Engine::Block)),
        ];
        let read = |id: &str| {
            choices
                .iter()
                .find(|(name, _)| *name == id)
                .and_then(|(_, value)| *value)
        };
        assert_eq!(
            super::hand_visual::last_running_mod(ids, read),
            Some(Engine::Block)
        );
    }

    #[test]
    fn arm_part_poses_add_up_and_stay_bounded() {
        let mut pose = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        add_part_pose(&mut pose, [1.0, -2.0, 0.0, 30.0, 0.0, 0.0, 2.0, 0.5, 1.0]);
        add_part_pose(&mut pose, [2.0, 0.0, 0.0, -10.0, 0.0, 0.0, 1.5, 2.0, 1.0]);
        assert_eq!(pose, [3.0, -2.0, 0.0, 20.0, 0.0, 0.0, 3.0, 1.0, 1.0]);
        add_part_pose(
            &mut pose,
            [
                f32::NAN,
                1000.0,
                0.0,
                f32::INFINITY,
                0.0,
                0.0,
                f32::NAN,
                0.0,
                1000.0,
            ],
        );
        assert_eq!(pose, [3.0, 64.0, 0.0, 20.0, 0.0, 0.0, 3.0, 1.0, 100.0]);
        add_part_pose(&mut pose, [0.0, 0.0, 0.0, 5000.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
        assert_eq!(pose[3], 3600.0);
    }

    #[test]
    fn held_item_layers_are_bounded_per_hand_and_replace_existing_layers() {
        let mut main = BTreeMap::new();
        for layer in 0u32..32 {
            remember_part_pose(&mut main, layer, [layer as f32; 9], 32);
        }
        assert_eq!(main.len(), 32);
        assert_eq!(main[&31], [31.0; 9]);

        remember_part_pose(&mut main, 32, [99.0; 9], 32);
        assert_eq!(main.len(), 32);
        assert!(!main.contains_key(&32));

        let replaced = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 1.25, 2.5, 4.0];
        remember_part_pose(&mut main, 7, replaced, 32);
        assert_eq!(main.len(), 32);
        assert_eq!(main[&7], replaced);

        let mut off = BTreeMap::new();
        remember_part_pose(&mut off, 7, [8.0; 9], 32);
        assert_eq!(off.len(), 1);
        assert_eq!(off[&7], [8.0; 9]);
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn a_server_mods_tell_and_kick_reach_the_named_player() {
        use crate::game::remote::remote_text;
        use horizon_mod_sdk::{__host as host, net, wire::Reply};

        let mut game = crate::game::native_machines::tests::server_game();
        let player = 0x1234;
        game.lan_acting_uuid = Some(player);
        super::show_output(
            &mut game,
            "demo",
            &Reply {
                out: vec![host::Output::ServerAction(
                    player,
                    net::ServerAction::Tell,
                    "Ready".into(),
                )],
                ..Default::default()
            },
        );
        let [horizon_protocol::packets::play::Clientbound::SystemChat(chat)] =
            game.guest_packets.as_slice()
        else {
            panic!("the acting player gets one system line");
        };
        assert!(!chat.overlay);
        assert_eq!(remote_text(&chat.content).plain(), "Ready");

        game.guest_packets.clear();
        super::show_output(
            &mut game,
            "demo",
            &Reply {
                out: vec![host::Output::ServerAction(
                    player,
                    net::ServerAction::Kick,
                    "Bye".into(),
                )],
                ..Default::default()
            },
        );
        let [(kicked, reason)] = game.native_packets.pending_kicks() else {
            panic!("one kick waits for the tick's end");
        };
        assert_eq!(*kicked, player);
        assert_eq!(reason.plain(), "Bye");
        assert!(game.guest_packets.is_empty());
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn a_server_mods_action_bar_reaches_the_named_player() {
        use crate::game::remote::remote_text;
        use horizon_mod_sdk::{__host as host, net, wire::Reply};

        let mut game = crate::game::native_machines::tests::server_game();
        let player = 0x1234;
        game.lan_acting_uuid = Some(player);
        super::show_output(
            &mut game,
            "demo",
            &Reply {
                out: vec![host::Output::ServerAction(
                    player,
                    net::ServerAction::ActionBar,
                    "Hold Shift".into(),
                )],
                ..Default::default()
            },
        );
        let [horizon_protocol::packets::play::Clientbound::SystemChat(chat)] =
            game.guest_packets.as_slice()
        else {
            panic!("the acting player gets one action bar line");
        };
        assert!(chat.overlay);
        assert_eq!(remote_text(&chat.content).plain(), "Hold Shift");
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn a_player_window_ignores_a_server_mods_tell_and_kick() {
        use crate::game::execution_role::ExecutionRole;
        use horizon_mod_sdk::{__host as host, net, wire::Reply};

        let mut game = crate::game::native_machines::tests::server_game();
        let player = 0x1234;
        game.lan_acting_uuid = Some(player);
        game.options.execution_role = ExecutionRole::Client;
        super::show_output(
            &mut game,
            "demo",
            &Reply {
                out: vec![
                    host::Output::ServerAction(player, net::ServerAction::Tell, "Ready".into()),
                    host::Output::ServerAction(player, net::ServerAction::Kick, "Bye".into()),
                    host::Output::ServerAction(
                        player,
                        net::ServerAction::ActionBar,
                        "Hold Shift".into(),
                    ),
                    host::Output::ServerTitle {
                        player,
                        title: "Ready".into(),
                        subtitle: "Go".into(),
                        fade_in: 5,
                        stay: 70,
                        fade_out: 20,
                    },
                ],
                ..Default::default()
            },
        );
        assert!(game.guest_packets.is_empty());
        assert!(game.native_packets.pending_kicks().is_empty());
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn a_server_mods_title_reaches_the_named_player() {
        use crate::game::remote::remote_text;
        use horizon_mod_sdk::{__host as host, wire::Reply};

        let mut game = crate::game::native_machines::tests::server_game();
        let player = 0x1234;
        game.lan_acting_uuid = Some(player);
        super::show_output(
            &mut game,
            "demo",
            &Reply {
                out: vec![host::Output::ServerTitle {
                    player,
                    title: "Ready".into(),
                    subtitle: "Go".into(),
                    fade_in: 5,
                    stay: 70,
                    fade_out: 20,
                }],
                ..Default::default()
            },
        );
        let [
            horizon_protocol::packets::play::Clientbound::SetTitlesAnimation(times),
            horizon_protocol::packets::play::Clientbound::SetTitleText(title),
            horizon_protocol::packets::play::Clientbound::SetSubtitleText(subtitle),
        ] = game.guest_packets.as_slice()
        else {
            panic!("the acting player gets the timings, title and subtitle");
        };
        assert_eq!((times.fade_in, times.stay, times.fade_out), (5, 70, 20));
        assert_eq!(remote_text(&title.text).plain(), "Ready");
        assert_eq!(remote_text(&subtitle.text).plain(), "Go");
    }

    /// A server game with one placed guest, and what that guest is sent.
    fn game_with_a_boss_bar_guest() -> (
        crate::game::Game<'static>,
        std::sync::mpsc::Receiver<crate::lan::Out>,
    ) {
        use crate::game::lan::LanSettings;
        use horizon_client::lan::{Joined, NetConfig, PlayerSender, guest::Guest, hub::HubConfig};
        use horizon_protocol::packets::configuration::ClientInformation;
        use std::sync::{Arc, atomic::AtomicI32, mpsc};

        let mut game = crate::game::native_machines::tests::server_game();
        game.lan_host(
            LanSettings {
                port: 0,
                guest_commands: false,
                force_game_mode: false,
            },
            NetConfig {
                listen: false,
                announce: false,
                ..NetConfig::loopback(0, String::new(), 2)
            },
            HubConfig {
                default_game_mode: 0,
                guest_commands: false,
                force_game_mode: false,
                hardcore: false,
                view_distance: 2,
                simulation_distance: 2,
                dimension: "minecraft:overworld".into(),
                allow_flight: false,
                seed: 0,
                max_players: 20,
                integrated: true,
                levels: Default::default(),
            },
        )
        .unwrap();
        let (tx, rx) = mpsc::channel();
        let mut guest = Guest::new(
            Joined {
                conn: 1,
                uuid: 7,
                name: "Bob".into(),
                properties: Vec::new(),
                info: ClientInformation::new(2),
                brand: String::new(),
                sender: PlayerSender::new(tx, Arc::default()),
                latency: Arc::new(AtomicI32::new(0)),
                address: "127.0.0.1:1".parse().unwrap(),
                expected: false,
                configured: Default::default(),
            },
            1,
            [0.5, 80.0, 0.5],
            2,
        );
        guest.placed = true;
        game.lan.as_mut().unwrap().hub.guests.push(guest);
        (game, rx)
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn a_server_mods_boss_bar_reaches_its_viewer_and_is_removed() {
        use horizon_client::text::Text;
        use horizon_mod_sdk::{__host as host, net, wire::Reply};
        use horizon_protocol::packets::play::{self, Clientbound as C};
        use std::sync::mpsc::Receiver;

        fn boss_event(rx: &Receiver<crate::lan::Out>) -> play::BossEvent {
            let crate::lan::Out::Packet(body) = rx.try_recv().expect("a boss bar packet") else {
                panic!("expected a packet");
            };
            let mut reader = horizon_protocol::buf::Reader::new(&body);
            let id = reader.varint().unwrap();
            let C::BossEvent(event) = C::decode(id, reader.rest()).unwrap() else {
                panic!("expected a boss event");
            };
            event
        }

        let (mut game, rx) = game_with_a_boss_bar_guest();
        let player = 7;
        super::show_output(
            &mut game,
            "demo",
            &Reply {
                out: vec![host::Output::ServerBossBar(
                    player,
                    0x55,
                    Some(net::BossBarSettings {
                        title: "Warden".into(),
                        progress: 2.0,
                        color: "green".into(),
                        overlay: "notched_10".into(),
                        darken: true,
                        music: false,
                        fog: true,
                    }),
                )],
                ..Default::default()
            },
        );
        let event = boss_event(&rx);
        assert_eq!(event.id, 0x55);
        let play::BossAction::Add {
            name,
            progress,
            color,
            overlay,
            darken,
            music,
            fog,
            ..
        } = event.action
        else {
            panic!("expected an added bar");
        };
        assert_eq!(
            name,
            horizon_client::lan::data::component_nbt(&Text::literal("Warden").component())
        );
        assert_eq!(progress, 1.0);
        assert_eq!(color, 3);
        assert_eq!(overlay, 2);
        assert!(darken && fog && !music);
        assert!(rx.try_recv().is_err());

        super::show_output(
            &mut game,
            "demo",
            &Reply {
                out: vec![host::Output::ServerBossBar(player, 0x55, None)],
                ..Default::default()
            },
        );
        assert_eq!(boss_event(&rx).action, play::BossAction::Remove);
        assert!(rx.try_recv().is_err());

        super::show_output(
            &mut game,
            "demo",
            &Reply {
                out: vec![host::Output::ServerBossBar(
                    0x9999,
                    0x55,
                    Some(net::BossBarSettings {
                        title: "Unknown".into(),
                        progress: 0.5,
                        color: "red".into(),
                        overlay: "progress".into(),
                        darken: false,
                        music: false,
                        fog: false,
                    }),
                )],
                ..Default::default()
            },
        );
        assert!(rx.try_recv().is_err());
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn a_player_window_ignores_a_server_mods_boss_bar() {
        use crate::game::execution_role::ExecutionRole;
        use horizon_mod_sdk::{__host as host, net, wire::Reply};

        let (mut game, rx) = game_with_a_boss_bar_guest();
        game.options.execution_role = ExecutionRole::Client;
        super::show_output(
            &mut game,
            "demo",
            &Reply {
                out: vec![host::Output::ServerBossBar(
                    7,
                    0x55,
                    Some(net::BossBarSettings {
                        title: "Warden".into(),
                        progress: 0.5,
                        color: "green".into(),
                        overlay: "progress".into(),
                        darken: false,
                        music: false,
                        fog: false,
                    }),
                )],
                ..Default::default()
            },
        );
        assert!(rx.try_recv().is_err());
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn the_sdk_lookup_reads_all_three_names_of_a_player() {
        use crate::game::lan::LanSettings;
        use horizon_client::lan::{Joined, NetConfig, PlayerSender, guest::Guest, hub::HubConfig};
        use horizon_client::text::Text;
        use horizon_mod_sdk::net;
        use horizon_protocol::packets::configuration::ClientInformation;
        use std::sync::{Arc, atomic::AtomicI32, mpsc};

        let mut game = crate::game::native_machines::tests::server_game();
        game.lan_host(
            LanSettings {
                port: 0,
                guest_commands: false,
                force_game_mode: false,
            },
            NetConfig {
                listen: false,
                announce: false,
                ..NetConfig::loopback(0, String::new(), 2)
            },
            HubConfig {
                default_game_mode: 0,
                guest_commands: false,
                force_game_mode: false,
                hardcore: false,
                view_distance: 2,
                simulation_distance: 2,
                dimension: "minecraft:overworld".into(),
                allow_flight: false,
                seed: 0,
                max_players: 20,
                integrated: true,
                levels: Default::default(),
            },
        )
        .unwrap();
        let (tx, _rx) = mpsc::channel();
        let mut guest = Guest::new(
            Joined {
                conn: 1,
                uuid: 7,
                name: "Bob".into(),
                properties: Vec::new(),
                info: ClientInformation::new(2),
                brand: String::new(),
                sender: PlayerSender::new(tx, Arc::default()),
                latency: Arc::new(AtomicI32::new(0)),
                address: "127.0.0.1:1".parse().unwrap(),
                expected: false,
                configured: Default::default(),
            },
            1,
            [0.5, 80.0, 0.5],
            2,
        );
        guest.placed = true;
        game.lan.as_mut().unwrap().hub.guests.push(guest);
        assert!(game.native_set_nickname(7, Some("Nick")));
        assert!(game.native_set_list_name(7, Some(&Text::literal("Tab"))));
        assert!(game.native_set_display_name(7, Some(&Text::literal("Chat"))));
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .set_list_latency(7, Some(250));
        game.lan.as_mut().unwrap().hub.set_list_order(7, 4);
        let query = postcard::to_allocvec(&7u128).unwrap();
        for (kind, want) in [
            (net::SERVER_LIST_NAME_READ, "Tab"),
            (net::SERVER_NICKNAME_READ, "Nick"),
            (net::SERVER_DISPLAY_NAME_READ, "Chat"),
        ] {
            let answer = super::server_player_answer(&game, kind, &query).unwrap();
            let got: Option<String> = postcard::from_bytes(&answer).unwrap();
            assert_eq!(got.as_deref(), Some(want), "lookup {kind}");
        }
        let answer =
            super::server_player_answer(&game, net::SERVER_LIST_LATENCY_READ, &query).unwrap();
        let latency: Option<i32> = postcard::from_bytes(&answer).unwrap();
        assert_eq!(latency, Some(250));
        let answer =
            super::server_player_answer(&game, net::SERVER_LIST_ORDER_READ, &query).unwrap();
        let order: Option<i32> = postcard::from_bytes(&answer).unwrap();
        assert_eq!(order, Some(4));
        assert!(super::server_player_answer(&game, net::CHAT_ROWS_READ, &query).is_none());
    }

    #[test]
    #[ignore = "needs prepared resources in HORIZON_TEST_RESOURCES"]
    fn a_server_mod_sends_one_viewer_a_block_by_name() {
        use crate::game::lan::LanSettings;
        use horizon_client::lan::{Joined, NetConfig, PlayerSender, guest::Guest, hub::HubConfig};
        use horizon_protocol::packets::configuration::ClientInformation;
        use horizon_protocol::packets::play::Clientbound as C;
        use std::sync::{Arc, atomic::AtomicI32, mpsc};

        let mut game = crate::game::native_machines::tests::server_game();
        game.lan_host(
            LanSettings {
                port: 0,
                guest_commands: false,
                force_game_mode: false,
            },
            NetConfig {
                listen: false,
                announce: false,
                ..NetConfig::loopback(0, String::new(), 2)
            },
            HubConfig {
                default_game_mode: 0,
                guest_commands: false,
                force_game_mode: false,
                hardcore: false,
                view_distance: 2,
                simulation_distance: 2,
                dimension: "minecraft:overworld".into(),
                allow_flight: false,
                seed: 0,
                max_players: 20,
                integrated: true,
                levels: Default::default(),
            },
        )
        .unwrap();
        let (tx, rx) = mpsc::channel();
        let mut guest = Guest::new(
            Joined {
                conn: 1,
                uuid: 7,
                name: "Bob".into(),
                properties: Vec::new(),
                info: ClientInformation::new(2),
                brand: String::new(),
                sender: PlayerSender::new(tx, Arc::default()),
                latency: Arc::new(AtomicI32::new(0)),
                address: "127.0.0.1:1".parse().unwrap(),
                expected: false,
                configured: Default::default(),
            },
            1,
            [0.5, 80.0, 0.5],
            2,
        );
        guest.placed = true;
        game.lan.as_mut().unwrap().hub.guests.push(guest);

        let next_block = || {
            let horizon_client::lan::Out::Packet(body) = rx.try_recv().expect("a block packet")
            else {
                panic!("expected a packet");
            };
            let mut reader = horizon_protocol::buf::Reader::new(&body);
            let id = reader.varint().unwrap();
            C::decode(id, reader.rest()).unwrap()
        };

        assert!(game.native_send_block_change(7, [10, 64, -3], "stone"));
        let C::BlockUpdate(update) = next_block() else {
            panic!("expected a block update");
        };
        assert_eq!(update.pos, [10, 64, -3]);
        assert_ne!(update.state, 0, "stone is not air");
        assert!(game.native_send_block_change(7, [10, 64, -3], "minecraft:glass"));
        assert!(matches!(next_block(), C::BlockUpdate(_)));

        assert!(!game.native_send_block_change(7, [0, 0, 0], "minecraft:not_a_block"));
        assert!(rx.try_recv().is_err());
        assert!(!game.native_send_block_change(99, [0, 0, 0], "stone"));
    }
}
