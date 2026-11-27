//! The Horizon mod SDK (Stink-O/horizon `horizon-mod-sdk`, wit/horizon.wit) for a native build: the same modules,
//! types and functions the WebAssembly SDK's bindings give, so the mod's code builds unchanged. Each call does what
//! the fork's runtime (`horizon-mods/src/runtime.rs`) did on the host side of the WebAssembly boundary: it reads the
//! snapshot the game gave before the call, or keeps state, or queues an `Output`. The game's glue drives it through
//! `__host`. The WebAssembly sandbox's per-call caps are left out; value clamps stay.
//!
//! SDK 0.4 uses wire v2 for player state and held input. The host also loads wire v1 mods.
//! See [`game::player_state`] and [`input::hand_state`] for the player and hand snapshots.
//! [`net::players`] reads the server tab list, [`net::tab_header`] and [`net::tab_footer`]
//! read its header and footer text, [`net::server_brand`] gives the server's brand,
//! [`net::server_address`] gives the address it connected to, [`net::scoreboard`] reads
//! the sidebar scoreboard, [`net::boss_bars`] reads the boss bars being shown,
//! [`net::titles`] reads the title, subtitle and action bar, and
//! [`game::latency`] gives the local latency.
//! Append new `Output` variants to preserve existing postcard tags. Version the transport
//! through [`wire::VERSION`] when an existing request or reply layout changes.
#![allow(dead_code, clippy::all)]
#[path = "log.rs"]
pub mod log;

#[cfg(feature = "host")]
mod legacy;

/// Local view and camera controls (SDK 0.4).
pub mod camera;
#[path = "chat_impl.rs"]
mod chat_impl;
#[path = "clipboard.rs"]
pub mod clipboard;
/// Player inventory, equipment and open menus (SDK 0.4).
pub mod inventory;
#[path = "net.rs"]
mod net_rows;

pub mod game {
    /// A status effect active on the local player.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
    pub struct StatusEffect {
        pub id: String,
        /// None for an infinite effect. Finite values are game ticks.
        pub remaining_ticks: Option<u32>,
        /// Zero-based effect level (0 is level I).
        pub amplifier: u32,
        pub ambient: bool,
        pub show_particles: bool,
        pub show_icon: bool,
    }

    /// Reads the local player's current effects during a mod callback.
    pub fn status_effects() -> Vec<StatusEffect> {
        super::wire::lookup(super::wire::EFFECTS_READ, &()).unwrap_or_default()
    }

    /// Local movement data for fall, landing and water-entry animations.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
    pub struct Motion {
        /// World-space X, Y and Z velocity in blocks per game tick.
        pub velocity: [f64; 3],
        /// Accumulated fall distance in blocks. Landing or water contact can reset it.
        pub fall_distance: f64,
        pub on_ground: bool,
        /// The player's body touches water.
        pub in_water: bool,
        /// The most recent local-player tick sampled the player's eyes in water.
        pub eyes_in_water: bool,
    }

    /// Reads local movement during a callback, None without the player or host lookup.
    pub fn motion() -> Option<Motion> {
        super::wire::lookup(super::wire::MOTION_READ, &()).flatten()
    }

    /// The paddles of the boat or raft the local player is riding.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
    pub struct BoatRowing {
        /// Entity ID of the ridden boat or raft.
        pub boat_id: u32,
        /// Paddle animation phases in radians, left then right. An idle paddle has no phase.
        pub phase: [Option<f32>; 2],
    }

    /// Reads the ridden boat's paddle phases during a callback, with the renderer's partial tick.
    /// Returns `None` outside a boat or raft, or without the host lookup.
    pub fn boat_rowing() -> Option<BoatRowing> {
        super::wire::lookup(super::wire::BOAT_ROWING_READ, &()).flatten()
    }

    /// The local player's current bed transition.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
    pub enum SleepState {
        Awake,
        Sleeping {
            /// Block coordinates of the bed's head.
            bed: [i32; 3],
            /// Game ticks in bed, capped at 100.
            elapsed_ticks: u32,
        },
        Waking {
            /// Game ticks since waking, from 0 through 9.
            elapsed_ticks: u32,
        },
    }

    /// Reads the local player's bed transition during a mod callback; `None` without a local player or lookup.
    pub fn sleep_state() -> Option<SleepState> {
        super::wire::lookup(super::wire::SLEEP_STATE_READ, &()).flatten()
    }

    /// Tick snapshot of the local player's movement and pose (SDK 0.4).
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
    pub struct PlayerState {
        pub swimming: bool,
        pub sleeping: bool,
        pub in_water: bool,
        /// Airborne and descending, including a fall into water.
        pub falling: bool,
        /// Gliding using an elytra.
        pub fall_flying: bool,
        pub sneaking: bool,
        pub sprinting: bool,
        /// In the low swimming pose without actively swimming.
        pub crawling: bool,
        pub riding: bool,
        /// Active boat paddles, left then right.
        pub rowing: [bool; 2],
        pub offhand: Option<super::input::HeldItem>,
        /// Last known time since rest, in game ticks. None until available.
        pub time_since_rest: Option<u32>,
        /// Attack cooldown progress in 0..=1, where 1 is fully charged.
        pub attack_strength: f32,
    }

    /// Latest tick snapshot, or None outside a world.
    pub fn player_state() -> Option<PlayerState> {
        super::__host::with(|s| s.player_state.clone())
    }

    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Default)]
    pub struct Player {
        pub x: f64,
        pub y: f64,
        pub z: f64,
        pub yaw: f32,
        pub pitch: f32,
        pub health: f32,
        pub food: u32,
        pub dimension: String,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
    pub struct Clock {
        pub game_time: u64,
        pub day_time: u64,
    }
    /// The weather of the player's level, from what the server sends (`/weather` or its own cycle): `raining` and `thundering` are the
    /// level's booleans, `rain` and `thunder` the drawn levels 0..1.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Default)]
    pub struct Weather {
        pub raining: bool,
        pub thundering: bool,
        pub rain: f32,
        pub thunder: f32,
    }
    pub fn get_player() -> Option<Player> {
        super::__host::with(|s| s.snapshot.player.clone())
    }
    pub fn get_clock() -> Option<Clock> {
        super::__host::with(|s| s.snapshot.clock)
    }
    /// Whether the local player flies (creative flight, or a spectator).
    pub fn player_flying() -> bool {
        super::__host::with(|s| s.snapshot.flying)
    }
    /// Whether the vanilla HUD is drawn (hotbar, health, chat, scoreboard, the tab list and the rest): false while F1 hides it (`Options.hideGui`,
    /// `Minecraft.options.hideGui`). A mod's own drawn layers and the debug
    /// screen are separate; read them with their own calls.
    pub fn hud_visible() -> bool {
        super::__host::with(|s| s.snapshot.hud_visible)
    }
    /// Whether F3's debug screen is toggled on (`DebugScreenOverlay.showDebugScreen`,
    /// the F3 key): false until F3 is pressed, then the last F3 leaves it.
    pub fn debug_screen() -> bool {
        super::__host::with(|s| s.snapshot.debug_screen)
    }
    /// The player's round trip to the server, milliseconds, from the server's own keep-alive sampling (vanilla's `PlayerInfo` ping): the
    /// same number the F3 screen's ping line shows and the tab list draws.
    /// None until the server has sampled it (its first sample is a while
    /// after joining) and with no server behind the player.
    pub fn latency() -> Option<u32> {
        super::__host::with(|s| s.snapshot.latency)
    }

    /// One counter of the player's statistics by its type and key, the ids
    /// the stats screen and `/scoreboard` use (`minecraft:custom`/`jump`,
    /// `minecraft:mined`/`minecraft:stone`, `minecraft:killed`/`minecraft:zombie`):
    /// a bare `custom` or `jump` means the `minecraft:` one. `None` when that
    /// statistic was never counted and with no world behind the player. Read
    /// in any callback.
    pub fn stat(kind: &str, key: &str) -> Option<i32> {
        use super::wire;
        let query = (kind.to_owned(), key.to_owned());
        wire::lookup(wire::STAT_READ, &query).flatten()
    }

    /// The weather of the player's level as the server sets it (`Level.isRaining`,
    /// `getRainLevel`, `getThunderLevel`): whether it rains and thunders, and the
    /// drawn levels 0..1. The level follows the server, so it is the same on its
    /// world and on a remote server. `None` with no world behind the player.
    /// Read in any callback.
    pub fn weather() -> Option<Weather> {
        super::wire::lookup(super::wire::WEATHER_READ, &()).flatten()
    }
}

/// Which server has this player (as `game.get_player` finds them): the
/// window's own is a client of it, and a server mod sees `Dedicated` or
/// `Integrated`. None in a world with no server behind it.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Server {
    #[default]
    None,
    /// The world's own server on the game's server thread (single player
    /// and a LAN host, whose guests share it).
    Integrated,
    /// The separate `horizon-server` process.
    Dedicated,
}

pub mod chat {
    pub use crate::chat_impl::{as_player, broadcast, open, tell};
    pub fn show(text: &str) {
        let text = text.to_owned();
        super::__host::with(|s| {
            let name = s.name.clone();
            s.out.push(super::__host::Output::Chat { name, text })
        });
    }
    /// A line in the window's own chat, worded `[<name>] <text>` (the
    /// client-side add of a HUD or a note), never sent to anyone.
    pub fn client(text: &str) {
        let text = text.to_owned();
        super::__host::with(|s| {
            let name = s.name.clone();
            s.out.push(super::__host::Output::Chat { name, text })
        });
    }
    /// What [`super::Mod::player_chat`] does with the line the player is
    /// sending to the server (SDK 0.4).
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub enum Action {
        /// Send the line as typed.
        Send,
        /// Stop the line: nothing reaches the server or the player's chat.
        Cancel,
        /// Send `text` instead of the typed line (trimmed; empty cancels).
        Replace(String),
    }

    /// Answers the outgoing line from inside [`super::Mod::player_chat`].
    /// The line is what the player typed (a command keeps its `/`). Cancel
    /// stops it; Replace sends the words instead. A mod that never calls
    /// this sends the line unchanged.
    pub fn intercept(action: Action) {
        super::__host::with(|s| s.out.push(super::__host::Output::ChatAct { action }));
    }

    /// A line arriving in the player's chat, as [`super::Mod::chat_info`]
    /// receives it (SDK 0.4): the plain text and what vanilla knows about
    /// the line, so a mod can tell player chat from system notices and name
    /// the sender.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
    pub struct ChatLine {
        /// The line as it shows, already carrying the sender's name.
        pub text: String,
        /// A server or game notice (`SystemChatPacket`), not a player's line.
        pub system: bool,
        /// Drawn in the action bar instead of the chat box (vanilla's
        /// `overlay` flag).
        pub overlay: bool,
        /// The sending player's UUID in the canonical hyphenated form, when
        /// a player spoke; empty for a system line or an unknown sender.
        pub sender: String,
        /// The chat type's registry name (`minecraft:chat`, `minecraft:say_command`,
        /// `minecraft:msg_command_incoming`, ...) when the server named one.
        pub chat_type: String,
    }
}

pub mod hud {
    /// The vanilla HUD layer after which an overlay is drawn.
    #[derive(
        serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
    )]
    pub enum Layer {
        Hotbar,
        /// Player health, including the armor row.
        PlayerHealth,
        Effects,
    }

    /// Draws up to 512 primitives after the layer this frame. Coordinates
    /// are GUI pixels relative to the screen center, as in [`super::ui::show`].
    /// Call from `Mod::frame`. A later call replaces this mod's layer.
    pub fn overlay(layer: Layer, draws: &[super::ui::Draw]) {
        let draws = draws.iter().take(512).cloned().collect();
        super::__host::with(|s| {
            s.out
                .push(super::__host::Output::HudOverlay { layer, draws })
        });
    }

    /// Appends up to 16 text lines when the game's item tooltip for `item_id`
    /// is drawn this frame. Use from `Mod::frame` with a namespaced item ID.
    pub fn append_tooltip(item_id: &str, lines: &[Line]) {
        let lines = lines
            .iter()
            .take(super::__host::HUD_LINES)
            .cloned()
            .collect();
        let item_id = item_id.to_owned();
        super::__host::with(|s| {
            s.out
                .push(super::__host::Output::Tooltip { item_id, lines })
        });
    }

    #[derive(
        serde::Serialize,
        serde::Deserialize,
        Clone,
        Copy,
        Debug,
        PartialEq,
        Eq,
        PartialOrd,
        Ord,
        Hash,
    )]
    pub enum Corner {
        TopLeft,
        TopRight,
        BottomLeft,
        BottomRight,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct Line {
        pub text: String,
        pub color: u32,
    }
    pub fn set_panel(corner: Corner, lines: &[Line]) {
        let lines = lines
            .iter()
            .take(super::__host::HUD_LINES)
            .map(|l| Line {
                text: l.text.clone(),
                color: l.color & 0xFF_FFFF,
            })
            .collect();
        super::__host::with(|s| s.panel = Some((corner, lines)));
    }
    pub fn clear() {
        super::__host::with(|s| s.panel = None);
    }

    /// One vanilla HUD layer a mod may hide for a frame, by its vanilla
    /// layer id (the same ids the game's `Gui` layers carry). Only these
    /// draw through the mod-visible path; other layers are ignored.
    #[derive(
        serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
    )]
    pub enum VanillaLayer {
        /// The boss bar column (`BossHealthOverlay`).
        BossOverlay,
        /// The chat and its input line (`ChatComponent`).
        Chat,
        /// The crosshair (`Gui.renderCrosshair`).
        Crosshair,
        /// Status effect icons (`Gui.renderEffects`).
        Effects,
        /// The hotbar and its selection (`Gui.renderItemHotbar`).
        Hotbar,
        /// The health, armor, food and air rows (`Gui.renderPlayerHealth`).
        PlayerHealth,
        /// The sidebar objective (`Gui.renderScoreboardSidebar`).
        ScoreboardSidebar,
        /// The server tab list (`PlayerTabOverlay`).
        TabList,
        /// The title and subtitle (`Gui.renderTitle`).
        Title,
    }

    impl VanillaLayer {
        /// Every layer a mod may hide, in declaration order. `net::hud_layers`
        /// hands its result back in this order, so a mod can tell which of
        /// them the game draws right now by checking membership.
        pub const ALL: [VanillaLayer; 9] = [
            VanillaLayer::BossOverlay,
            VanillaLayer::Chat,
            VanillaLayer::Crosshair,
            VanillaLayer::Effects,
            VanillaLayer::Hotbar,
            VanillaLayer::PlayerHealth,
            VanillaLayer::ScoreboardSidebar,
            VanillaLayer::TabList,
            VanillaLayer::Title,
        ];

        /// The layer a `gui_layer` id names, the reverse of [`id`](Self::id).
        pub fn from_id(id: &str) -> Option<VanillaLayer> {
            Self::ALL.into_iter().find(|layer| layer.id() == id)
        }

        /// The vanilla layer id this maps to (the game's `gui_layer` name).
        pub fn id(self) -> &'static str {
            match self {
                VanillaLayer::BossOverlay => "minecraft:boss_overlay",
                VanillaLayer::Chat => "minecraft:chat",
                VanillaLayer::Crosshair => "minecraft:crosshair",
                VanillaLayer::Effects => "minecraft:effects",
                VanillaLayer::Hotbar => "minecraft:hotbar",
                VanillaLayer::PlayerHealth => "minecraft:player_health",
                VanillaLayer::ScoreboardSidebar => "minecraft:scoreboard_sidebar",
                VanillaLayer::TabList => "minecraft:tab_list",
                VanillaLayer::Title => "minecraft:title",
            }
        }
    }

    /// Hide one vanilla HUD layer for this frame, so a mod can draw its own
    /// bars, list or chat in its place. Call every frame from `Mod::frame`;
    /// a frame without a call lets the game draw the layer again. A running
    /// mod that hides a layer has the last word over one that shows it.
    pub fn hide_layer(layer: VanillaLayer) {
        super::__host::with(|s| {
            s.out.push(super::__host::Output::HudLayerVisible {
                layer: layer.id().to_owned(),
                visible: false,
            })
        });
    }

    /// Keep one vanilla HUD layer drawn for this frame (the default). Lets a
    /// mod turn a layer back on after hiding it, within the same frame.
    pub fn show_layer(layer: VanillaLayer) {
        super::__host::with(|s| {
            s.out.push(super::__host::Output::HudLayerVisible {
                layer: layer.id().to_owned(),
                visible: true,
            })
        });
    }

    /// The vanilla HUD layers the game draws this frame, in [`VanillaLayer::ALL`]
    /// order, so a mod can mirror the game's own visibility (F1, the chat
    /// option, spectator, the open chat) instead of guessing from input. Each
    /// layer is listed only when the HUD would draw it and no running mod's
    /// `hide_layer` takes it away. Empty with no world behind the player.
    pub fn hud_layers() -> Vec<VanillaLayer> {
        super::wire::lookup(super::wire::HUD_LAYERS_READ, &()).unwrap_or_default()
    }
}

pub mod storage {
    fn key_ok(key: &str) -> bool {
        let chars_ok = (1..=64).contains(&key.len())
            && key
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b));
        chars_ok && key != "." && key != ".."
    }
    pub fn get(key: &str) -> Option<Vec<u8>> {
        let dir = super::__host::with(|s| s.data_dir.clone());
        key_ok(key)
            .then(|| std::fs::read(dir.join(key)).ok())
            .flatten()
    }
    pub fn set(key: &str, value: &[u8]) -> Result<(), String> {
        if !key_ok(key) {
            return Err(format!("{key:?} is not [a-z0-9_.-]{{1,64}}"));
        }
        let dir = super::__host::with(|s| s.data_dir.clone());
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(dir.join(key), value).map_err(|e| e.to_string())
    }
    pub fn delete(key: &str) {
        if key_ok(key) {
            let dir = super::__host::with(|s| s.data_dir.clone());
            let _ = std::fs::remove_file(dir.join(key));
        }
    }
}

pub mod input {
    use super::render::Hand;
    use serde::{Deserialize, Serialize};

    /// The local player's current hand animation inputs.
    #[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
    pub struct HandState {
        pub main_hand_left: bool,
        /// Heights for main and off hand in that order. Zero is lowered and
        /// one is fully raised. These are tick values before render interpolation.
        pub equip_height: [f32; 2],
        pub swing: Option<HandSwing>,
        pub using: Option<HandUse>,
    }

    #[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
    pub struct HandSwing {
        pub hand: Hand,
        /// Vanilla swing progress at the current tick, from 0 to 1.
        pub progress: f32,
        pub duration_ticks: u32,
    }

    #[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
    pub struct HandUse {
        pub hand: Hand,
        /// Namespaced ID of the stack that started the use.
        pub item_id: String,
        pub elapsed_ticks: u32,
        /// Remaining ticks at the game's current use rate, clamped to zero.
        /// None for a claimed item whose use lasts until the button is released.
        pub remaining_ticks: Option<u32>,
    }

    /// Reads swing, sustained item use and equip heights in a mod callback.
    /// Works for vanilla items, including eating and blocking with the offhand.
    /// Returns None before the local player is available.
    pub fn hand_state() -> Option<HandState> {
        super::wire::lookup(super::wire::HAND_STATE_READ, &()).flatten()
    }

    /// Interpolated first-person animation inputs in main/off hand order.
    #[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
    pub struct HandFrame {
        /// Interpolated equip heights from 0 (lowered) to 1 (raised).
        pub equip_height: [f32; 2],
        /// Interpolated swing progress passed to the renderer for each hand.
        pub swing_progress: [f32; 2],
        /// Stacks retained by the hand renderer, before visibility checks.
        /// During a swap these can still refer to the old stack and slot.
        /// The offhand uses inventory slot 40.
        pub items: [Option<HeldItem>; 2],
    }

    /// Reads the same interpolation and displayed stacks used to pose the
    /// first-person arm and item. Call from `Mod::frame` for the upcoming frame.
    /// Returns `None` without a local player or on an older host.
    pub fn hand_frame() -> Option<HandFrame> {
        super::wire::lookup(super::wire::HAND_FRAME_READ, &()).flatten()
    }

    /// Whether a key or mouse button is held in the latest snapshot, including
    /// touch controls that the game maps to keys, attack or use.
    /// Uses vanilla input names, for example `key.keyboard.space` or `key.mouse.left`.
    pub fn key_held(key: &str) -> bool {
        super::__host::with(|s| s.held_keys.iter().any(|held| held == key))
    }

    /// Reads whether a gameplay action is down right now, with rebinding, toggles,
    /// controller and touch input applied. Supports `key.attack`, `key.use`,
    /// `key.forward`, `key.back`, `key.left`, `key.right`, `key.jump`, `key.sneak`
    /// and `key.sprint`. Returns false outside play and on hosts without this lookup.
    pub fn action_held(action: &str) -> bool {
        super::wire::lookup(super::wire::ACTION_HELD_READ, action).unwrap_or(false)
    }

    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct HeldItem {
        pub id: String,
        pub count: u32,
        pub slot: u32,
        /// SNBT of the stack's `minecraft:custom_name` text component, if present.
        pub custom_name: Option<String>,
        /// SNBT of the stack's `minecraft:custom_data` component, if present.
        pub custom_data: Option<String>,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct ItemUse {
        pub item: HeldItem,
        pub ticks: u32,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
    pub struct Click {
        pub x: f32,
        pub y: f32,
        pub button: u32,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub enum Event {
        UseStart(ItemUse),
        UseStop(ItemUse),
        KeyDown(String),
        KeyUp(String),
        ScreenClick(Click),
        ScreenClosed,
        /// Wheel movement after the game's sensitivity and discrete scrolling settings.
        Scroll {
            horizontal: f64,
            vertical: f64,
        },
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub enum Typed {
        Text(String),
        Key(String),
    }
    /// Queues one attack click through the ordinary controls in play.
    pub fn click_attack() {
        super::__host::with(|s| s.out.push(super::__host::Output::Click { attack: true }));
    }
    /// Queues one use click through the ordinary controls in play.
    pub fn click_use() {
        super::__host::with(|s| s.out.push(super::__host::Output::Click { attack: false }));
    }
    pub fn claim_items(ids: &[String]) {
        let ids = ids.iter().take(64).cloned().collect();
        super::__host::with(|s| s.claims = ids);
    }
    pub fn register_key(name: &str, label: &str, key: &str) {
        let k = super::__host::ModKey {
            name: name.to_owned(),
            label: label.to_owned(),
            key: key.to_owned(),
        };
        super::__host::with(|s| {
            if s.keys.contains(&k) {
                return;
            }
            s.keys.retain(|o| o.name != k.name);
            s.keys.push(k);
            s.out.push(super::__host::Output::Keys);
        });
    }
    /// The main-hand stack from the latest tick snapshot, including its custom components.
    pub fn held() -> Option<HeldItem> {
        super::__host::with(|s| s.snapshot.held.clone())
    }
    pub fn poll() -> Vec<Event> {
        super::__host::with(|s| std::mem::take(&mut s.events))
    }
    pub fn poll_typed() -> Vec<Typed> {
        super::__host::with(|s| std::mem::take(&mut s.typed))
    }
}

/// Plugin channel packets (vanilla's `CustomPayloadPacket`, Bukkit's
/// `sendPluginMessage`): `net::send` on a `mod_id:name` channel the server
/// carries mod messages on (`horizon:mod_net`), and `net::send_raw` on any
/// `namespace:path` channel any server takes, a vanilla one included. Both
/// reach the server's mods: `net::send` a Horizon server's mod-message
/// halves, `net::send_raw` their plugin channel hook. A window sends; a
/// server half that opted into `Mod::wants_server_plugin_messages`
/// receives them in `Mod::server_plugin_message` and answers with
/// `net::send_to_player`. `register_channel` announces a channel the
/// same way, so the server knows a `send_raw` answer is expected.
pub mod net {
    pub use crate::net_rows::*;

    /// The channel and payload rules of a vanilla custom payload packet, used
    /// by both `send_raw` and `send_to_player` and checked again by the host.
    #[doc(hidden)]
    pub fn valid_plugin_payload(channel: &str, data: &[u8]) -> bool {
        let Some((namespace, path)) = channel.split_once(':') else {
            return false;
        };
        let ok = |b: u8, slash: bool| {
            b.is_ascii_lowercase()
                || b.is_ascii_digit()
                || matches!(b, b'_' | b'.' | b'-')
                || (slash && b == b'/')
        };
        !namespace.is_empty()
            && !path.is_empty()
            && namespace != "horizon"
            && namespace.bytes().all(|b| ok(b, false))
            && path.bytes().all(|b| ok(b, true))
            && data.len() <= (1 << 20)
    }

    /// Announces `channels` to the server as a `minecraft:register` plugin
    /// message, the NUL-separated names Bukkit, Fabric and proxies use: a
    /// server that only answers registered channels then sends to `send_raw`.
    /// Each name is `namespace:path` up to 256 bytes, outside `horizon:*`.
    /// False with no server, an empty list or a bad name; nothing is queued.
    pub fn register_channels(channels: &[&str]) -> bool {
        registration_packet(channels, true)
    }

    /// Withdraws `channels` from the server with `minecraft:unregister`, in
    /// the same NUL-separated form as [`register_channels`]. False for the
    /// same reasons, and after the server may still send one last answer.
    pub fn unregister_channels(channels: &[&str]) -> bool {
        registration_packet(channels, false)
    }

    /// Announces one channel. See [`register_channels`].
    pub fn register_channel(channel: &str) -> bool {
        register_channels(&[channel])
    }

    /// Withdraws one channel. See [`unregister_channels`].
    pub fn unregister_channel(channel: &str) -> bool {
        unregister_channels(&[channel])
    }

    fn registration_packet(channels: &[&str], register: bool) -> bool {
        if channels.is_empty() {
            return false;
        }
        let mut data = Vec::new();
        for channel in channels {
            if channel.len() > 256 || !valid_plugin_payload(channel, &[]) {
                return false;
            }
            data.extend_from_slice(channel.as_bytes());
            data.push(0);
        }
        send_raw(
            if register {
                "minecraft:register"
            } else {
                "minecraft:unregister"
            },
            &data,
        )
    }

    /// Sends `data` on `channel` to one player as a plain clientbound
    /// plugin channel message (`native_net_send_to_player`, Bukkit's
    /// `sendPluginMessage`), from a server half inside
    /// [`Mod::server_plugin_message`]. The `player` is the UUID the hook
    /// received, as 16 bytes in network order. False for a bad channel or
    /// size, or when this half runs in a window; the host drops the packet
    /// if that player is gone.
    pub fn send_to_player(player: u128, channel: &str, data: &[u8]) -> bool {
        let (channel, data) = (channel.to_owned(), data.to_vec());
        if !crate::net::server_mode() {
            return false;
        }
        super::__host::with(|s| {
            if !valid_plugin_payload(&channel, &data) {
                return false;
            }
            s.out.push(super::__host::Output::ServerPlugin {
                player,
                channel,
                data,
            });
            true
        })
    }

    /// The plugin channels the server registered on this connection
    /// (`minecraft:register`, the set Bukkit's `registerOutgoingPluginChannel`,
    /// Fabric and proxies announce; `minecraft:unregister` withdraws them), in
    /// registration order, namespaced like `namespace:path`. A channel here is
    /// one the server told the client it takes, so [`send_raw`] on it has a
    /// registered receiver; an empty list means the server announced nothing
    /// (vanilla sends none) and is no promise either way. Empty with no server
    /// behind the player. Read in any callback.
    pub fn channels() -> Vec<String> {
        super::wire::lookup(super::wire::CHANNELS_READ, &()).unwrap_or_default()
    }

    /// One player on the server, from the tab list (`PlayerInfo` in the
    /// tab, the list `/list` counts): the client's own entry included.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct Player {
        pub uuid: u128,
        /// `GameProfile.name`.
        pub name: String,
        /// Game mode id: 0 survival, 1 creative, 2 adventure, 3 spectator.
        pub game_mode: i32,
        /// Milliseconds, negative when unknown.
        pub latency: i32,
        /// Whether this is the local player.
        pub me: bool,
        /// The server's `tabListDisplayName` as plain text (colours and
        /// formatting stripped the way the tab list draws it): the custom
        /// name and rank a server gives a player. None when the server sends
        /// none, then [`Player::name`] is what the tab draws.
        pub display_name: Option<String>,
    }

    /// The players the server lists (the tab list's `PlayerInfo` entries), in
    /// tab order. Empty with no server behind the player. Read in any callback.
    /// When the host only supports the original lookup, `display_name` is `None`.
    pub fn players() -> Vec<Player> {
        use super::wire::{self, PlayerListEntryV1};

        wire::lookup(wire::PLAYERS_WITH_DISPLAY_NAMES_READ, &()).unwrap_or_else(|| {
            wire::lookup::<Vec<PlayerListEntryV1>>(wire::PLAYERS_READ, &())
                .unwrap_or_default()
                .into_iter()
                .map(|(uuid, name, game_mode, latency, me)| Player {
                    uuid,
                    name,
                    game_mode,
                    latency,
                    me,
                    display_name: None,
                })
                .collect()
        })
    }

    /// One row of the tab list exactly as the overlay draws it now
    /// (`PlayerTabOverlay`), beyond what [`players`] reads: the sorted display
    /// order, the drawn name with the team's prefix, suffix and colour, and the
    /// new-list-order flag the server can set. The client's own entry included.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct TabPlayer {
        pub uuid: u128,
        /// `GameProfile.name`.
        pub name: String,
        /// The server's `tabListDisplayName` as plain text, or `None`.
        pub display_name: Option<String>,
        /// The name the list draws for this row as plain text: a custom display
        /// name, else the team's prefix, the name and its suffix
        /// (`PlayerTabOverlay.getNameForDisplay`), its colour dropped the way a
        /// drawn name is plain; a spectator's display name is drawn italic.
        pub drawn_name: String,
        /// The team this player is on, by its scoreboard name, or `None`.
        pub team: Option<String>,
        /// Game mode id: 0 survival, 1 creative, 2 adventure, 3 spectator.
        pub game_mode: i32,
        /// Milliseconds, negative when unknown.
        pub latency: i32,
        /// Whether this is the local player.
        pub me: bool,
        /// Whether this row draws as a spectator's (its name drawn italic).
        pub spectator: bool,
        /// The server's tab list order for this row (`PlayerInfoUpdatePacket`
        /// `UPDATE_LIST_ORDER`, `PlayerInfo.getTabListOrder`): a higher number
        /// draws first, the same weight the overlay sorts by. `0` when the
        /// server sends none (the common case), which leaves the team then the
        /// name deciding. Read from a host that answers the order lookup; the
        /// original lookup never carried it, so it is `0` there.
        pub list_order: i32,
    }

    /// The tab list as the overlay draws it right now: its rows in display
    /// order (`PlayerTabOverlay.getPlayerInfos`: higher list order first,
    /// spectators last, then team name, then profile name ignoring case, at
    /// most 80), each with its drawn name, team and list order. Empty while the
    /// list is down (the list key is not held) and with no server behind the
    /// player, like the overlay. Read in any callback.
    pub fn tab_players() -> Vec<TabPlayer> {
        use super::wire::{self, TabPlayerV1};
        wire::lookup(wire::TAB_PLAYERS_WITH_ORDER_READ, &()).unwrap_or_else(|| {
            wire::lookup::<Vec<TabPlayerV1>>(wire::TAB_PLAYERS_READ, &())
                .unwrap_or_default()
                .into_iter()
                .map(|row| TabPlayer {
                    uuid: row.0,
                    name: row.1,
                    display_name: row.2,
                    drawn_name: row.3,
                    team: row.4,
                    game_mode: row.5,
                    latency: row.6,
                    me: row.7,
                    spectator: row.8,
                    list_order: 0,
                })
                .collect()
        })
    }

    /// One row of the sidebar: the holder's name and its score, as the
    /// sidebar draws them (team colours and formatting stripped to plain
    /// text, the number formatted the way vanilla shows it).
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct SidebarRow {
        pub name: String,
        pub score: String,
    }

    /// The scoreboard sidebar the HUD shows on the right: the objective's
    /// title and its rows in display order (highest score first), capped at
    /// the 15 rows vanilla draws and skipping hidden holders. `None` when no
    /// objective is shown in the sidebar (or the player's team's sidebar)
    /// slot. Read in any callback.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct Scoreboard {
        pub objective: String,
        pub title: String,
        pub rows: Vec<SidebarRow>,
    }

    /// The sidebar scoreboard, or `None` when none is displayed. Takes the
    /// player's team's sidebar into account like the HUD does.
    pub fn scoreboard() -> Option<Scoreboard> {
        super::wire::lookup(super::wire::SCOREBOARD_READ, &()).flatten()
    }

    /// One boss bar the client is showing this player (the server's
    /// `BossEvent` packets, vanilla's `BossHealthOverlay`).
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct BossBar {
        /// The bar's name as plain text, formatting dropped the way the HUD
        /// draws it.
        pub name: String,
        /// Progress from 0 to 1, the smoothed value the HUD draws.
        pub progress: f32,
        /// Colour: "pink", "blue", "red", "green", "yellow", "purple",
        /// "white" (`BossBarColor`).
        pub color: String,
        /// Overlay: "progress", "notched_6", "notched_10", "notched_12",
        /// "notched_20" (`BossBarOverlay`).
        pub overlay: String,
    }

    /// The boss bars the client is showing this player, in the order the
    /// server added them (vanilla's `BossHealthOverlay` order). Empty when
    /// the server shows none. Read in any callback.
    pub fn boss_bars() -> Vec<BossBar> {
        super::wire::lookup(super::wire::BOSS_BARS_READ, &()).unwrap_or_default()
    }

    /// The title and action bar the client is drawing this player now (the
    /// server's `SetTitleText`, `SetSubtitleText` and `SetActionBarText`
    /// packets). `None` in a field means nothing is on screen there.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct Titles {
        /// The big centred title as plain text, `None` outside its time.
        pub title: Option<String>,
        /// The subtitle under the title, `None` outside its time.
        pub subtitle: Option<String>,
        /// The line above the hotbar (the `title <targets> actionbar <text>`
        /// line, `/tellraw` on the action bar), `None` outside its time.
        pub action_bar: Option<String>,
    }

    /// One block the client has loaded, named from its block state (every
    /// state of a block keeps the block's name). Its properties are not
    /// given; the name is what `world.raycast` and `atlas` use.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Default)]
    pub struct Block {
        /// `minecraft:stone`, `minecraft:oak_stairs` and the like.
        pub id: String,
        /// The block state the client holds there.
        pub state: u32,
    }

    /// The block at one position of the loaded world, `None` outside the
    /// loaded chunks (the distant terrain included) or in another dimension.
    /// Read in any callback.
    pub fn block_id(x: i32, y: i32, z: i32) -> Option<Block> {
        super::wire::lookup(super::wire::BLOCK_READ, &(x, y, z)).flatten()
    }

    /// What the server is showing as the title, subtitle and action bar right
    /// now, as plain text. Read in any callback.
    pub fn titles() -> Titles {
        super::wire::lookup(super::wire::TITLES_READ, &()).unwrap_or(Titles {
            title: None,
            subtitle: None,
            action_bar: None,
        })
    }

    /// The world border the server set for this player (its `WorldBorder`
    /// packets, vanilla's blue or red wall): the centre, the size in blocks
    /// right now and the size it is growing or shrinking to, with the
    /// direction and the ticks left in that change.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct WorldBorder {
        /// Centre x and z in blocks.
        pub center: [f64; 2],
        /// `getSize`: the size in blocks right now (partial-tick smoothed).
        pub size: f64,
        /// `getLerpTarget`: the size the border is moving to, `size` when
        /// the border is still.
        pub target_size: f64,
        /// Ticks left in the size change, 0 when the border is still.
        pub remaining_ticks: i64,
        /// "stationary", "growing" or "shrinking" (`getStatus`).
        pub status: String,
    }

    /// The server's settings for this player that a HUD or command mod
    /// reads: the permission level, the difficulty and the world border.
    /// Every field is the server's, not the client's own menu.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct ServerInfo {
        /// The player's command permission level the server gave them
        /// (`EntityEvent` 24..28, vanilla's 0 none .. 4 the highest, the
        /// level `/op` grants: `PlayerList.isOp` / `getPermissionLevel`).
        pub permission: u8,
        /// Difficulty: 0 peaceful, 1 easy, 2 normal, 3 hard (`SetDifficulty`).
        pub difficulty: u8,
        /// Whether the difficulty is locked (`SetDifficulty`, `/difficulty`
        /// fails until it is unlocked).
        pub difficulty_locked: bool,
        /// The world border, or `None` before the client has loaded a level.
        pub border: Option<WorldBorder>,
    }

    /// The server settings this player is under right now: permission,
    /// difficulty and world border. `None` with no world behind the player
    /// (the title, a menu). Read in any callback.
    pub fn server_info() -> Option<ServerInfo> {
        super::wire::lookup(super::wire::SERVER_INFO_READ, &()).flatten()
    }

    /// The live facts of the connection this player is on, for a server-info
    /// or reconnect HUD: the server's own view and simulation distances and
    /// whether it kicks clients that do not sign chat. These come from the
    /// server's login and its chunk-cache and simulation-distance packets
    /// (`ServerData` and `ClientboundSetChunkCacheRadiusPacket`), not the
    /// client's own render settings.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
    pub struct Connection {
        /// The server's view distance in chunks (`Options.serverRenderDistance`,
        /// `ServerPlayer.serverViewDistance`): how far it sends and keeps
        /// chunks, which a HUD shows as the server render distance.
        pub view_distance: i32,
        /// The server's simulation distance in chunks
        /// (`ClientLevel.serverSimulationDistance`): how far it ticks.
        pub simulation_distance: i32,
        /// Whether the server enforces secure chat (`serverEnforcesSecureChat`,
        /// the login packet): a client whose chat is unsigned is kicked, so a
        /// mod that sends lines notices when this is true.
        pub secure_chat: bool,
    }

    /// The connection facts for this player. `None` with no world behind the
    /// player (the title, a menu) or on the world's own server thread, where
    /// there is no remote connection to report. Read in any callback.
    pub fn connection() -> Option<Connection> {
        super::wire::lookup(super::wire::CONNECTION_READ, &()).flatten()
    }

    /// One scoreboard team the server gave the client (`PlayerTeam`, the
    /// `/team` command's teams): the prefix, suffix and colour that colour a
    /// player's name in chat, the tab list and nametags, plus its members.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct Team {
        /// The team's own name (`PlayerTeam.getName`).
        pub name: String,
        /// The team's display name as plain text, the name itself by default.
        pub display_name: String,
        /// The team colour's registry name (`red`, `dark_aqua`, ...), `None`
        /// when it takes no colour.
        pub color: Option<String>,
        /// The prefix placed before each member's name, plain text (empty by
        /// default): a server's rank or bracket.
        pub prefix: String,
        /// The suffix placed after each member's name, plain text.
        pub suffix: String,
        /// The team's member names, in `getPlayers()`'s hash-set order.
        pub players: Vec<String>,
    }

    /// The scoreboard teams the server lists, in the order it added them.
    /// Empty on a server with no teams or with no server behind the player.
    /// Read in any callback.
    pub fn teams() -> Vec<Team> {
        super::wire::lookup(super::wire::TEAMS_READ, &()).unwrap_or_default()
    }

    /// One scoreboard objective the server gave the client (the `SetObjective`
    /// packet, vanilla's `Objective`): its name, title and where the HUD
    /// would draw it.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct Objective {
        /// The objective's own name (`getName`, the key `/scoreboard` uses).
        pub name: String,
        /// The title it draws as, plain text (the `SetObjective` display
        /// name, formatting dropped the way a HUD draws words).
        pub title: String,
        /// The display slot showing it, `sidebar`, `list`, `below_name` or
        /// `sidebar.team.<color>` (`DisplaySlot`); `None` when no slot shows
        /// it (a scoreboard the server keeps for commands only).
        pub slot: Option<String>,
    }

    /// The scoreboard objectives the server gave the client, in the scoreboard's
    /// own order (vanilla's `getObjectives()` hash order), with their title and
    /// display slot. `net::scoreboard`
    /// reads only the sidebar the HUD draws; this reads every objective, so a
    /// HUD mod can pick one by name (a server's `sidebar.team.red` list or its
    /// own objective) the way a Hypixel QOL mod does. Empty on a server with
    /// no scoreboard or with no server behind the player. Read in any callback.
    pub fn objectives() -> Vec<Objective> {
        super::wire::lookup(super::wire::OBJECTIVES_READ, &()).unwrap_or_default()
    }

    /// One line of a scoreboard objective: the holder's name and its score, as
    /// the sidebar would draw them (team colours and formatting stripped to
    /// plain text, the number formatted with the objective's own format).
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct ObjectiveScore {
        /// The holder as drawn: a player's or team member's name, or the
        /// literal entry a server uses for a title line.
        pub name: String,
        /// The score formatted the way the sidebar shows it (the objective's
        /// `NumberFormat` applied), plain text.
        pub score: String,
    }

    /// One objective's scores, by its name, sorted highest first (ties by
    /// name, case-insensitive, like `net::scoreboard` and the sidebar), with
    /// hidden holders (`#...` entries) skipped. `None` when no objective has
    /// that name, so a mod can tell a missing objective from an empty one.
    /// Not capped at the sidebar's 15 rows: a QOL mod reading a server's
    /// data wants every line. Read in any callback.
    pub fn objective_scores(objective: &str) -> Option<Vec<ObjectiveScore>> {
        super::wire::lookup(super::wire::OBJECTIVE_SCORES_READ, &objective.to_owned()).flatten()
    }
}

pub mod ui {
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Default)]
    pub struct Rect {
        pub x: f32,
        pub y: f32,
        pub w: f32,
        pub h: f32,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Default)]
    pub struct Point {
        pub x: f32,
        pub y: f32,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub enum Draw {
        Fill((Rect, u32)),
        Quad((Vec<Point>, u32)),
        Sprite((String, Rect, u32)),
        Item((String, String, Point, f32)),
        Text((String, Point, u32, bool)),
    }
    pub fn show(draws: &[Draw]) {
        let draws: Vec<Draw> = draws.iter().take(4096).cloned().collect();
        super::__host::with(|s| {
            if s.screen.replace(draws).is_none() {
                s.out.push(super::__host::Output::Screen { open: true });
            }
        });
    }
    pub fn close() {
        super::__host::with(|s| {
            if s.screen.take().is_some() {
                s.typed.clear();
                s.out.push(super::__host::Output::Screen { open: false });
            }
        });
    }
    pub fn cursor() -> Option<Point> {
        super::__host::with(|s| s.cursor)
    }
}

#[path = "render/mod.rs"]
pub mod render;

pub mod world {
    /// How long the local player has gone without sleeping, in game ticks
    /// (`ServerPlayer.timeSinceRest`, what the `time_since_rest` statistic
    /// counts). The game resets it on sleep or respawn and keeps counting
    /// while a phantom's timer would. Read in any callback; `None` outside
    /// a world.
    pub fn time_since_rest() -> Option<u32> {
        super::wire::lookup(super::wire::TIME_SINCE_REST_READ, &()).flatten()
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct Hit {
        pub block_x: i32,
        pub block_y: i32,
        pub block_z: i32,
        pub x: f64,
        pub y: f64,
        pub z: f64,
        pub block: String,
    }
    #[derive(
        serde::Serialize,
        serde::Deserialize,
        Clone,
        Copy,
        Debug,
        PartialEq,
        Eq,
        PartialOrd,
        Ord,
        Hash,
    )]
    pub enum Heightmap {
        WorldSurface,
        MotionBlocking,
        MotionBlockingNoLeaves,
        OceanFloor,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
    pub struct BlockRun {
        pub x: i32,
        pub z: i32,
        pub y: i32,
        pub height: u32,
        pub surface: Option<Heightmap>,
        pub block: u32,
        pub only: Option<u32>,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Default)]
    pub struct BlockEdit {
        pub palette: Vec<String>,
        pub filters: Vec<String>,
        pub runs: Vec<BlockRun>,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct SurfaceHeights {
        pub tag: u32,
        pub heights: Vec<Option<i32>>,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct ColumnBlocks {
        pub tag: u32,
        pub palette: Vec<String>,
        pub bases: Vec<Option<i32>>,
        pub blocks: Vec<u16>,
        pub tints: Vec<u32>,
    }
    use super::__host::{Output, with};
    /// The biome at one block position of the loaded world, by registry id
    /// (`minecraft:plains`, `minecraft:badlands`). The client knows a biome
    /// once the chunk is loaded, from a server or its own world; outside the
    /// loaded chunks and the distant terrain it reads `None`. Read in any
    /// callback.
    pub fn biome(x: i32, y: i32, z: i32) -> Option<String> {
        super::wire::lookup(super::wire::BIOME_READ, &(x, y, z)).flatten()
    }
    pub fn raycast(distance: f32) -> Option<Hit> {
        let max = distance.clamp(0.0, super::__host::RAYCAST_MAX);
        with(|s| {
            s.snapshot
                .view_hit
                .as_ref()
                .filter(|(d, _)| *d <= max)
                .map(|(_, hit)| hit.clone())
        })
    }
    pub fn run_commands(commands: &[String]) {
        if !commands.is_empty() {
            let commands = commands.to_vec();
            with(|s| s.out.push(Output::Commands { commands }));
        }
    }
    pub fn play_sound(event: &str, at: Option<(f64, f64, f64)>, volume: f32, pitch: f32) {
        let event = event.to_owned();
        with(|s| {
            s.out.push(Output::Sound {
                event,
                at: at.map(|(x, y, z)| [x, y, z]),
                volume: if volume.is_finite() {
                    volume.clamp(0.0, 16.0)
                } else {
                    1.0
                },
                pitch: if pitch.is_finite() {
                    pitch.clamp(0.0, 4.0)
                } else {
                    1.0
                },
            })
        });
    }
    pub fn push_player(x: f32, y: f32, z: f32) {
        if x.is_finite() && y.is_finite() && z.is_finite() {
            with(|s| {
                s.out.push(super::__host::Output::Push {
                    velocity: [x.clamp(-4.0, 4.0), y.clamp(-4.0, 4.0), z.clamp(-4.0, 4.0)],
                })
            });
        }
    }
    /// The fork's `world.carry-player`: the local player moved by `x`, `y`, `z` this tick in place of their own
    /// motion, their view turned by `turn` degrees; whether the carry held them (the glue's `carry_step`).
    pub fn carry_player(x: f32, y: f32, z: f32, turn: f32) -> bool {
        if !(x.is_finite() && y.is_finite() && z.is_finite()) {
            return false;
        }
        with(|s| {
            s.out
                .retain(|o| !matches!(o, super::__host::Output::Carry { .. }));
            s.out.push(super::__host::Output::Carry {
                delta: [x.clamp(-4.0, 4.0), y.clamp(-4.0, 4.0), z.clamp(-4.0, 4.0)],
                turn: if turn.is_finite() {
                    turn.clamp(-6.0, 6.0)
                } else {
                    0.0
                },
            });
            s.snapshot.carried
        })
    }
    pub fn set_flying_speed(speed: Option<f32>) {
        let speed = speed
            .filter(|s| s.is_finite())
            .map(|s| s.clamp(0.0, super::__host::FLYING_SPEED_MAX));
        with(|s| s.flying_speed = speed);
    }
    pub fn edit_blocks(edit: &BlockEdit) {
        let palette = edit.palette.len();
        let filters = edit.filters.len();
        if let Some(bad) = edit
            .runs
            .iter()
            .find(|r| r.block as usize >= palette || r.only.is_some_and(|f| f as usize >= filters))
        {
            ::log::warn!(
                "edit-blocks: a run at {} {} {} names palette entry {} or filter {:?}, past the end; left out",
                bad.x,
                bad.y,
                bad.z,
                bad.block,
                bad.only
            );
            return;
        }
        if !edit.runs.is_empty() {
            let edit = edit.clone();
            with(|s| s.out.push(Output::Edit { edit }));
        }
    }
    pub fn surface_height(tag: u32, columns: &[(i32, i32)], heightmap: Heightmap) {
        let columns = columns.to_vec();
        with(|s| {
            s.out.push(Output::Surface {
                tag,
                columns,
                heightmap,
            })
        });
    }
    pub fn poll_surface_heights() -> Vec<SurfaceHeights> {
        with(|s| std::mem::take(&mut s.surface))
    }
    pub fn read_columns(
        tag: u32,
        columns: &[(i32, i32)],
        heightmap: Heightmap,
        below: u32,
        above: u32,
    ) {
        let columns = columns.to_vec();
        with(|s| {
            s.out.push(Output::Columns {
                tag,
                columns,
                heightmap,
                below,
                above,
            })
        });
    }
    pub fn poll_columns() -> Vec<ColumnBlocks> {
        with(|s| std::mem::take(&mut s.columns))
    }
}

/// Capability `atlas` (the fork's API 10): where blocks' textures are in the block sprite arrays, answered at once by
/// the game (`native_block_sprites`, through `__host::Atlas`); the arrays themselves are the post pass's bindings 8
/// to 16 (`WorldDrawn::block_sprites`).
pub mod atlas {
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
    pub enum Tint {
        None,
        Grass,
        Foliage,
        DryFoliage,
        Water,
        Fixed(u32),
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
    pub struct Sprite {
        pub array: u32,
        pub layer: u32,
        pub animated: bool,
        pub cutout: bool,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
    pub struct Face {
        pub sprite: Sprite,
        pub rect: (f32, f32, f32, f32),
        pub inset: f32,
        pub uv: (f32, f32, f32, f32, f32, f32),
        pub tint: Tint,
        pub translucent: bool,
    }
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct BlockFaces {
        pub sides: Vec<Vec<Face>>,
        pub particle: Option<Sprite>,
        pub cube: bool,
    }
    /// At most this many names a call, as the fork's runtime; the rest are none.
    const MAX_NAMES: usize = 4096;
    pub fn block_sprites(names: &[String]) -> Vec<Option<BlockFaces>> {
        let atlas = super::__host::with(|s| s.atlas.clone());
        let mut out = match atlas {
            Some(a) => (a.blocks)(&names[..names.len().min(MAX_NAMES)]),
            None => Vec::new(),
        };
        out.resize(names.len(), None);
        out
    }
    pub fn texture_sprites(names: &[String]) -> Vec<Option<Sprite>> {
        let atlas = super::__host::with(|s| s.atlas.clone());
        let mut out = match atlas {
            Some(a) => (a.textures)(&names[..names.len().min(MAX_NAMES)]),
            None => Vec::new(),
        };
        out.resize(names.len(), None);
        out
    }
    pub fn resources_version() -> u64 {
        super::__host::with(|s| s.atlas.as_ref().map_or(0, |a| a.version))
    }
}

/// Read assets from the current resource-pack stack (SDK 0.4, wire v2).
pub mod resources {
    /// Reads `assets/<namespace>/<path>` under the winning pack, including
    /// assets shipped by content mods and files in a prepared resource index.
    /// Call from a mod callback. Returns None
    /// for an invalid or missing ID, a read error or a file larger than 16 MiB.
    pub fn read(id: &str) -> Option<Vec<u8>> {
        super::wire::lookup(super::wire::RESOURCE_READ, id).flatten()
    }

    /// Up to 4096 namespaced asset IDs in this directory, sorted and recursive.
    /// Pass an empty directory to list the entire namespace, or e.g.
    /// `"animations"` to list assets in that directory. Call from a mod callback.
    pub fn list(namespace: &str, directory: &str) -> Vec<String> {
        super::wire::lookup(super::wire::RESOURCE_LIST, &(namespace, directory)).unwrap_or_default()
    }

    /// Identifier for the current resource load. Cache bytes or decoded assets
    /// until this changes.
    pub fn version() -> u64 {
        super::atlas::resources_version()
    }
}

/// `events.registration`.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Registration {
    pub commands: Vec<String>,
    pub tick: bool,
    pub frame: bool,
    pub chat: bool,
}

/// The game's calls into a mod. Only the hooks [`Registration`] asks for
/// are called; the others may stay as their defaults.
pub trait Mod: Sized + 'static {
    fn init() -> Result<(Self, Registration), String>;
    fn tick(&mut self, _tick: u64) {}
    fn frame(&mut self, _seconds: f32) {}
    fn command(&mut self, _name: &str, _args: &str) -> Result<Option<String>, String> {
        Err("This command does nothing".into())
    }
    /// A line about to show in the player's chat, called only when `init`
    /// registered [`Registration::on_chat`]. The text already carries the
    /// sender's name, after vanilla and native mods shaped the line. Read
    /// only: it cannot change or cancel the line.
    fn chat(&mut self, _text: &str) {}
    /// Opt in to seeing the player's outgoing chat before it is sent (SDK
    /// 0.4). Answer with [`chat::intercept`]; the default leaves the line
    /// alone anyway. Kept opt-in so a mod that only reads incoming chat costs
    /// the game nothing.
    fn wants_player_chat() -> bool {
        false
    }
    /// The line the player is sending to the server (a command keeps its
    /// `/`), called only when [`Mod::wants_player_chat`] is true. Answer with
    /// [`chat::intercept`]; a call that does not leaves the line untouched.
    fn player_chat(&mut self, _text: &str) {}
    /// Opt in to seeing the plugin channel messages the server sends the
    /// window (vanilla's `CustomPayloadPacket`, Bukkit's inbound
    /// `PluginMessageListener`), on any server, a vanilla one included. Kept
    /// opt-in so a mod that only sends costs the game nothing.
    fn wants_plugin_messages() -> bool {
        false
    }
    /// A plugin channel message from the server on `channel` (`namespace:path`),
    /// `data` the server's own bytes, called only when
    /// [`Mod::wants_plugin_messages`] is true. Horizon's own channels do not
    /// reach it: this is a server's to its client, not a native mod's halves.
    fn plugin_message(&mut self, _channel: &str, _data: &[u8]) {}
    /// Opt in to seeing plugin channel messages a player's client sends to
    /// this server (SDK 0.4, `horizon_sdk_wants_server_plugin_messages`).
    /// The game's own channels do not reach the hook. Kept opt-in so a
    /// mod that only runs clients costs the server nothing.
    fn wants_server_plugin_messages() -> bool {
        false
    }
    /// A plugin channel message from one player's client, on this server
    /// (the native `custom_payload_from_client` hook), called only when
    /// [`Mod::wants_server_plugin_messages`] is true. `player` is the UUID
    /// as 16 bytes in network order, `channel` the client's `namespace:path`
    /// and `data` its bytes. Answer with [`net::send_to_player`] to write
    /// back on any channel.
    fn server_plugin_message(&mut self, _player: u128, _channel: &str, _data: &[u8]) {}
    /// Opt in to hearing when players join or leave a server this game hosts
    /// (SDK 0.4, `horizon_sdk_wants_server_player_events`). Kept opt-in so a
    /// mod that only runs in a window pays nothing on a server.
    fn wants_server_player_events() -> bool {
        false
    }
    /// A player joined this server (SDK 0.4), called only when
    /// [`Mod::wants_server_player_events`] is true. `player` is the UUID as
    /// 16 bytes in network order and `name` their plain game name. The player
    /// is already placed and listed by `net::server_players()` when this runs;
    /// `net::send_to_player` reaches them. Read only.
    fn server_player_joined(&mut self, _player: u128, _name: &str) {}
    /// A player left this server (SDK 0.4), called only when
    /// [`Mod::wants_server_player_events`] is true. `player` is the UUID as
    /// 16 bytes in network order and `name` their plain game name. They have
    /// left `net::server_players()`, except when the server is stopping, which
    /// tells before saving while they are still listed. Read only.
    fn server_player_left(&mut self, _player: u128, _name: &str) {}
    /// Opt in to seeing each chat line with what vanilla knows about it (SDK
    /// 0.4): whether it is a system notice, whether it goes to the action
    /// bar, the sender's UUID and the chat type, beside the text. Kept opt-in
    /// and separate from [`Registration::on_chat`] so a mod that only wants
    /// the text keeps paying nothing extra.
    fn wants_chat_info() -> bool {
        false
    }
    /// A line arriving in the player's chat, called only when
    /// [`Mod::wants_chat_info`] is true: the plain text plus the system,
    /// overlay, sender and chat-type fields. Read only, taken after vanilla
    /// and native mods shaped the line.
    fn chat_info(&mut self, _line: chat::ChatLine) {}
    /// Opt in to changing or cancelling a line before it shows in the chat
    /// (SDK 0.4). Answer with [`chat::intercept`]; the default leaves the
    /// line alone. Kept opt-in and separate from [`Mod::chat`] so a mod that
    /// only reads incoming chat costs the game nothing.
    fn wants_incoming_chat() -> bool {
        false
    }
    /// A line about to show in the player's chat, called only when
    /// [`Mod::wants_incoming_chat`] is true: the shown plain text, after
    /// vanilla and the native mods shaped the line. Answer with
    /// [`chat::intercept`]: Cancel hides it, Replace shows `text` as plain
    /// text instead (the line's colours and formatting are not carried over,
    /// the rewritten line is plain). A mod that never answers leaves it.
    fn incoming_chat(&mut self, _text: &str) {}
    /// Opt in to hearing when the player is dropped from a server (a kick, a
    /// network loss, a server shutdown) or otherwise leaves it (SDK 0.4). Kept
    /// opt-in so a mod that does not track the connection pays nothing.
    fn wants_disconnect() -> bool {
        false
    }
    /// The player is no longer on the server (SDK 0.4): `reason` is the
    /// disconnect message as plain text, empty when the server gave none,
    /// called only when [`Mod::wants_disconnect`] is true. Read only: a mod
    /// can log it, close its own HUD, or play a sound.
    fn disconnect(&mut self, _reason: &str) {}
}

impl Registration {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn command(mut self, name: &str) -> Self {
        self.commands.push(name.into());
        self
    }
    pub fn on_tick(mut self) -> Self {
        self.tick = true;
        self
    }
    pub fn on_frame(mut self) -> Self {
        self.frame = true;
        self
    }
    pub fn on_chat(mut self) -> Self {
        self.chat = true;
        self
    }
}

pub fn info(message: &str) {
    log::write(log::Level::Info, message);
}
pub fn warn(message: &str) {
    log::write(log::Level::Warn, message);
}

/// Exports a [`Mod`]: its calls, for the game's glue (`__host::Exports`).
#[macro_export]
macro_rules! export_mod {
    ($t:ty) => {
        ::std::thread_local! {
            static __MOD_STATE: ::std::cell::RefCell<Option<$t>> = const { ::std::cell::RefCell::new(None) };
        }
        fn __mod_with(f: impl FnOnce(&mut $t)) {
            __MOD_STATE.with(|s| {
                if let Some(m) = s.borrow_mut().as_mut() {
                    f(m)
                }
            })
        }
        /// The mod's calls, for the game's glue.
        pub static __EXPORTS: $crate::__host::Exports = $crate::__host::Exports {
            init: || {
                let (m, registration) = <$t as $crate::Mod>::init()?;
                __MOD_STATE.with(|s| *s.borrow_mut() = Some(m));
                Ok(registration)
            },
            tick: |tick| __mod_with(|m| $crate::Mod::tick(m, tick)),
            frame: |seconds| __mod_with(|m| $crate::Mod::frame(m, seconds)),
            command: |name, args| {
                let mut out = Err("The mod is not running".to_string());
                __mod_with(|m| out = $crate::Mod::command(m, name, args));
                out
            },
            chat: |text| __mod_with(|m| $crate::Mod::chat(m, text)),
            player_chat: |text| __mod_with(|m| $crate::Mod::player_chat(m, text)),
            plugin_message: |channel, data| {
                __mod_with(|m| $crate::Mod::plugin_message(m, channel, data))
            },
            server_plugin_message: |player, channel, data| {
                __mod_with(|m| $crate::Mod::server_plugin_message(m, player, channel, data))
            },
            chat_info: |line| __mod_with(|m| $crate::Mod::chat_info(m, line)),
            disconnect: |reason| __mod_with(|m| $crate::Mod::disconnect(m, reason)),
            incoming_chat: |text| __mod_with(|m| $crate::Mod::incoming_chat(m, text)),
            server_player_joined: |player, name| {
                __mod_with(|m| $crate::Mod::server_player_joined(m, player, name))
            },
            server_player_left: |player, name| {
                __mod_with(|m| $crate::Mod::server_player_left(m, player, name))
            },
        };
        /// The transport version requested by this prebuilt SDK mod.
        #[unsafe(no_mangle)]
        pub extern "C" fn horizon_sdk_wire_version() -> u32 {
            $crate::wire::VERSION
        }
        /// Whether this mod wants the player's outgoing chat. Optional export:
        /// an old mod lacks it and the game never sends `player_chat`.
        #[unsafe(no_mangle)]
        pub extern "C" fn horizon_sdk_wants_player_chat() -> u32 {
            <$t as $crate::Mod>::wants_player_chat() as u32
        }
        /// Whether this mod wants the server's plugin channel messages.
        /// Optional export: an old mod lacks it and the game never sends one.
        #[unsafe(no_mangle)]
        pub extern "C" fn horizon_sdk_wants_plugin_messages() -> u32 {
            <$t as $crate::Mod>::wants_plugin_messages() as u32
        }
        /// Whether this mod wants plugin channel messages from players'
        /// clients on a server. Optional export: an old mod lacks it and the
        /// game never sends one.
        #[unsafe(no_mangle)]
        pub extern "C" fn horizon_sdk_wants_server_plugin_messages() -> u32 {
            <$t as $crate::Mod>::wants_server_plugin_messages() as u32
        }
        /// Whether this mod wants each chat line with its system/overlay/
        /// sender/chat-type fields. Optional export: an old mod lacks it and
        /// the game never sends `chat_info`.
        #[unsafe(no_mangle)]
        pub extern "C" fn horizon_sdk_wants_chat_info() -> u32 {
            <$t as $crate::Mod>::wants_chat_info() as u32
        }
        /// Whether this mod wants to hear when the player leaves a server.
        /// Optional export: an old mod lacks it and the game never sends one.
        #[unsafe(no_mangle)]
        pub extern "C" fn horizon_sdk_wants_disconnect() -> u32 {
            <$t as $crate::Mod>::wants_disconnect() as u32
        }
        /// Whether this mod wants to change or cancel an incoming chat line.
        /// Optional export: an old mod lacks it and the game never sends
        /// `incoming_chat`.
        #[unsafe(no_mangle)]
        pub extern "C" fn horizon_sdk_wants_incoming_chat() -> u32 {
            <$t as $crate::Mod>::wants_incoming_chat() as u32
        }
        /// Whether this mod wants to hear when players join or leave a server.
        /// Optional export: an old mod lacks it and the game never sends one.
        #[unsafe(no_mangle)]
        pub extern "C" fn horizon_sdk_wants_server_player_events() -> u32 {
            <$t as $crate::Mod>::wants_server_player_events() as u32
        }
        /// The game's one call into a prebuilt SDK mod.
        #[unsafe(no_mangle)]
        pub extern "C" fn horizon_sdk_entry(call: &$crate::wire::SdkCall) {
            $crate::wire::serve(&__EXPORTS, call)
        }
    };
}

/// The host side: what the game's glue sets before a call and takes after it (the fork's runtime `State`).
pub mod __host {
    use super::{game, hud, input, ui, world};
    use std::{cell::RefCell, path::PathBuf, sync::Arc};

    pub const HUD_LINES: usize = 16;
    pub const POST_SOURCE: usize = 256 << 10;
    pub const POST_PARAMS: usize = 16;
    pub const POST_DATA_WORDS: usize = 1 << 18;
    pub const RAYCAST_MAX: f32 = 1024.0;
    pub const FLYING_SPEED_MAX: f32 = 50.0;
    pub const NAME_TAG_CHARS: usize = 256;
    pub const PARTICLE_NAME_MAX: usize = 128;
    pub const LAYER_NAME_MAX: usize = 128;

    /// The mod's calls.
    pub struct Exports {
        pub init: fn() -> Result<super::Registration, String>,
        pub tick: fn(u64),
        pub frame: fn(f32),
        pub command: fn(&str, &str) -> Result<Option<String>, String>,
        pub chat: fn(&str),
        pub player_chat: fn(&str),
        pub plugin_message: fn(&str, &[u8]),
        pub server_plugin_message: fn(u128, &str, &[u8]),
        pub chat_info: fn(super::chat::ChatLine),
        pub disconnect: fn(&str),
        pub incoming_chat: fn(&str),
        pub server_player_joined: fn(u128, &str),
        pub server_player_left: fn(u128, &str),
    }

    /// The game's answers to `atlas`, given by the glue (and again when the resources load anew): lookups over the
    /// pack's resources, answered at once, and the resources' version.
    #[derive(Clone)]
    pub struct Atlas {
        pub blocks: Arc<dyn Fn(&[String]) -> Vec<Option<super::atlas::BlockFaces>>>,
        pub textures: Arc<dyn Fn(&[String]) -> Vec<Option<super::atlas::Sprite>>>,
        pub version: u64,
    }

    /// What mods may read of the game, copied once per tick by the game.
    /// This struct precedes the events in the postcard input. Prefer optional
    /// host lookups for new data so existing mods keep reading the same layout.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default)]
    pub struct Snapshot {
        pub player: Option<game::Player>,
        pub clock: Option<game::Clock>,
        pub held: Option<input::HeldItem>,
        /// The first block along the view within `RAYCAST_MAX`, and its distance.
        pub view_hit: Option<(f32, world::Hit)>,
        /// Whether the last `carry_player` held the player (true when none was asked: the next holds).
        pub carried: bool,
        /// Whether the local player flies (creative flight, or a spectator).
        pub flying: bool,
        /// Which server the player is on (`chat.tell`): none, own, or dedicated.
        pub server: super::Server,
        /// The player's round trip to the server, milliseconds
        /// (`game.latency`); none until the server samples it.
        pub latency: Option<u32>,
        /// The server carries Horizon mod messages (`net::available`).
        pub mod_net: bool,
        /// What the game last copied (`clipboard.get`).
        pub clipboard: String,
        /// The server's tab list header (`net::tab_header`) as plain text,
        /// empty when the server set none.
        pub tab_header: String,
        /// The server's tab list footer (`net::tab_footer`) as plain text,
        /// empty when the server set none.
        pub tab_footer: String,
        /// The server's brand string (`net::server_brand`), e.g. "vanilla"
        /// or "Paper", empty with no server behind the player.
        pub server_brand: String,
        /// Whether the vanilla HUD is drawn (`game::hud_visible`), false when
        /// F1 hides it (`Options.hideGui`).
        pub hud_visible: bool,
        /// Whether F3's debug screen is showing (`game::debug_screen`).
        pub debug_screen: bool,
        /// Whether the server tab list is up right now (`net::tab_list_visible`).
        pub tab_list_visible: bool,
    }

    /// A keybind the mod registered.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub struct ModKey {
        pub name: String,
        pub label: String,
        pub key: String,
    }

    /// What the mod asked the game to do since the last `drain`.
    #[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
    pub enum Output {
        Chat {
            name: String,
            text: String,
        },
        Screen {
            open: bool,
        },
        Commands {
            commands: Vec<String>,
        },
        Edit {
            edit: world::BlockEdit,
        },
        Surface {
            tag: u32,
            columns: Vec<(i32, i32)>,
            heightmap: world::Heightmap,
        },
        Columns {
            tag: u32,
            columns: Vec<(i32, i32)>,
            heightmap: world::Heightmap,
            below: u32,
            above: u32,
        },
        Keys,
        Sound {
            event: String,
            at: Option<[f64; 3]>,
            volume: f32,
            pitch: f32,
        },
        Shake {
            strength: f32,
            seconds: f32,
        },
        /// `world.push-player`: added to the local player's velocity, blocks a tick.
        Push {
            velocity: [f32; 3],
        },
        /// `world.carry-player`: the local player moved by `delta` this tick, their view turned by `turn` degrees.
        Carry {
            delta: [f32; 3],
            turn: f32,
        },
        /// `render.hand_pose`: added first-person pose for one hand, its arm and held item.
        HandPose {
            hand: super::render::Hand,
            pose: [f32; 7],
        },
        /// `render.item_pose`: added pose for the item in one hand, on top of the hand's pose.
        ItemPose {
            hand: super::render::Hand,
            pose: [f32; 7],
        },
        /// WGSL pass after the hand: `clear` takes it away, `None` keeps the game's.
        HandPost {
            hash: u64,
            source: Option<String>,
            params: Option<[f32; POST_PARAMS]>,
            data_version: u64,
            data: Option<Vec<u32>>,
            no_data: bool,
            clear: bool,
        },
        /// `render.entity_outline`: glow override for one entity this frame, None to remove it.
        EntityOutline {
            entity_id: u32,
            color: Option<u32>,
        },
        /// `chat.tell`: send `text` to everyone or `target`; `/` runs a command.
        Tell {
            target: Option<String>,
            text: String,
        },
        /// `net.send`: `data` on `channel` to the server's mod messages.
        ModNet {
            channel: String,
            data: Vec<u8>,
        },
        /// `net.send_raw`: `data` on `channel` as a plain plugin channel message.
        RawNet {
            channel: String,
            data: Vec<u8>,
        },
        /// `clipboard.set`: copy `text` to the system clipboard.
        Clipboard {
            text: String,
        },
        /// `render.block_highlight`: a depth-tested selection outline for one block this frame.
        BlockHighlight {
            pos: [i32; 3],
            argb: u32,
            width: f32,
        },
        /// `render.light_marker`: block and sky light numbers at one block this frame.
        LightMarker {
            pos: [i32; 3],
            block: Option<u8>,
            sky: Option<u8>,
        },
        /// `render.name_tag`: one entity's name tag visibility or words this frame.
        NameTag {
            entity_id: u32,
            visible: Option<bool>,
            text: Option<String>,
        },
        /// `render.particle`: one of the mod's particles in the client's loaded world.
        Particle {
            name: String,
            at: [f64; 3],
            velocity: [f64; 3],
        },
        /// `render.entity_scale`: one entity's render-only model scale this frame.
        RenderScale {
            entity_id: u32,
            scale: Option<f32>,
        },
        /// A local camera adjustment.
        Camera(super::camera::Change),
        /// A click of the normal attack or use mapping.
        Click {
            attack: bool,
        },
        /// Non-interactive primitives for a vanilla HUD layer.
        HudOverlay {
            layer: hud::Layer,
            draws: Vec<ui::Draw>,
        },
        /// Text to append to the tooltip for this item.
        Tooltip {
            item_id: String,
            lines: Vec<hud::Line>,
        },
        /// `render.entity_tint`: one entity's render-only model colour this frame.
        EntityTint {
            entity_id: u32,
            color: Option<u32>,
        },
        /// `render.hand_visible`: whether one first-person hand and its held item are drawn this frame.
        HandVisible {
            hand: super::render::Hand,
            visible: bool,
        },
        /// `chat.intercept`: send the typed line, cancel it, or send `text`.
        ChatAct {
            action: super::chat::Action,
        },
        /// `render.arm_pose`: added pose for one first-person arm, on top of the hand's pose.
        ArmPose {
            hand: super::render::Hand,
            pose: [f32; 7],
        },
        /// `render.set_hud_pre`: the pass just before the HUD, published every frame.
        HudPre {
            hash: u64,
            source: Option<String>,
            params: Option<[f32; POST_PARAMS]>,
            data_version: u64,
            data: Option<Vec<u32>>,
            no_data: bool,
            clear: bool,
        },
        /// `hud.hide_layer`/`show_layer`: one vanilla HUD layer by `gui_layer` id.
        HudLayerVisible {
            layer: String,
            visible: bool,
        },
        /// `render.entity_layer`: one more model layer over an entity this frame.
        EntityLayer {
            entity_id: u32,
            model: String,
            texture: String,
            color: Option<u32>,
            full_bright: bool,
        },
        /// `render.arm_part_pose`: added pose for one named part of a first-person arm model this frame.
        ArmPartPose {
            hand: super::render::Hand,
            part: String,
            pose: [f32; 9],
        },
        /// `render.entity_part_pose`: added pose for one named part of an entity's model this frame.
        EntityPartPose {
            entity_id: u32,
            part: String,
            pose: [f32; 9],
        },
        /// `render.set_hud_post`: the pass just after the HUD, published every frame.
        HudPost {
            hash: u64,
            source: Option<String>,
            params: Option<[f32; POST_PARAMS]>,
            data_version: u64,
            data: Option<Vec<u32>>,
            no_data: bool,
            clear: bool,
        },
        /// `net.send_to_player`: one clientbound plugin packet to one player.
        ServerPlugin {
            player: u128,
            channel: String,
            data: Vec<u8>,
        },
        /// `render.item_part_pose`: pose for one held-item layer this frame.
        ItemPartPose(super::render::Hand, u32, [f32; 9]),
        /// `render.item_glint`: show or hide the held item's glint this frame.
        ItemGlint(super::render::Hand, Option<bool>),
        /// `render.set_translucent`: the pass after translucent terrain, published every frame.
        Translucent {
            hash: u64,
            source: Option<String>,
            params: Option<[f32; POST_PARAMS]>,
            data_version: u64,
            data: Option<Vec<u32>>,
            no_data: bool,
            clear: bool,
        },
        /// `render.set_world_pre`: the pass before the world, published every frame.
        WorldPre {
            hash: u64,
            source: Option<String>,
            params: Option<[f32; POST_PARAMS]>,
            data_version: u64,
            data: Option<Vec<u32>>,
            no_data: bool,
            clear: bool,
        },
        /// `net.set_list_name`: one player's tab-list name, `None` shows their nickname again.
        ServerListName {
            player: u128,
            name: Option<String>,
        },
        /// `net.set_list_header_footer`: one player's tab header and footer.
        ServerListHeaderFooter {
            player: u128,
            header: Option<String>,
            footer: Option<String>,
        },
        /// `render.world_primitive`: one shape drawn in the world this frame.
        WorldPrimitive {
            shape: super::render::WorldShape,
            through_walls: bool,
        },
        /// `render.item_visible`: whether one held item is drawn this frame.
        ItemVisible(super::render::Hand, bool),
        /// `render.arm_visible`: whether one first-person arm is drawn this frame.
        ArmVisible(super::render::Hand, bool),
        /// `render.hand_layer`: one extra first-person arm layer this frame.
        HandLayer {
            hand: super::render::Hand,
            model: String,
            texture: String,
            color: Option<u32>,
            full_bright: bool,
        },
        ItemTint(super::render::Hand, Option<u32>),
        /// `render.entity_visible`: whether one entity's model is drawn this frame.
        EntityVisible {
            entity_id: u32,
            visible: bool,
        },
        /// `net.set_list_order`: one player's position in the tab list.
        ServerListOrder(u128, i32),
        /// `net.set_nickname`: one player's name in chat and the tab list.
        ServerNickname(u128, Option<String>),
        /// `net.set_display_name`: one player's name in chat lines.
        ServerDisplayName(u128, Option<String>),
        ServerAction(u128, super::net::ServerAction, String),
        UseAnimation(super::render::Hand, Option<super::render::UseAnimation>),
        /// `chat::open`: the chat screen with `text` already typed in.
        OpenChat {
            text: String,
        },
        /// `render.held_item_model`: an item id to draw instead of the held stack's model.
        HeldItemModel(super::render::Hand, Option<String>),
        /// `render.held_item_layer`: one extra held item model layer this frame.
        HeldItemLayer {
            hand: super::render::Hand,
            item: String,
            color: Option<u32>,
            full_bright: bool,
        },
        /// `render.swing_progress`: one first-person swing progress override this frame.
        SwingProgress(super::render::Hand, Option<f32>),
        /// `net.set_list_latency`: one player's shown tab-list ping, `None` to clear it.
        ServerListLatency(u128, Option<i32>),
        /// `net.send_title`: one player's title, subtitle and title timings.
        ServerTitle {
            player: u128,
            title: String,
            subtitle: String,
            fade_in: i32,
            stay: i32,
            fade_out: i32,
        },
        ServerBroadcast(String),
        /// `render.equip_progress`: one first-person equip height override this frame.
        EquipProgress(super::render::Hand, Option<f32>),
        /// `net.set_tab_player_visible`: one viewer's tab list hides or shows a player.
        ServerTabPlayerVisible(u128, u128, bool),
        /// `render.held_item_layer_pose`: pose for one extra held item layer this frame.
        HeldItemLayerPose(super::render::Hand, u32, super::render::Pose),
        /// `render.shader_pack_params`: this frame's eight shader pack `frame.mods` vectors.
        ShaderPackParams([[f32; 4]; 8]),
        /// `net.hide_entity_from`: one entity hidden from one viewer's client.
        ServerHideEntity(u128, u32, bool),
        /// `chat.as_player`: one line in chat as a connected player.
        ServerChatAs(u128, String),
        /// `render.entity_glow`: one full-bright texture layer over an entity's own model.
        EntityGlow {
            entity_id: u32,
            texture: String,
            color: Option<u32>,
        },
        /// `net.set_boss_bar`: one boss bar shown to or removed from a player.
        ServerBossBar(u128, u128, Option<super::net::BossBarSettings>),
        /// `render.particle_visible`: one namespaced particle id hidden or shown this frame.
        ParticleVisible(String, bool),
        /// `net.send_block_change`: one block sent to one viewer's client only.
        ServerBlockChange(u128, [i32; 3], String),
    }
    #[derive(Default)]
    pub struct State {
        pub name: String,
        pub id: String,
        pub snapshot: Snapshot,
        pub player_state: Option<game::PlayerState>,
        pub held_keys: Vec<String>,
        pub out: Vec<Output>,
        pub panel: Option<(hud::Corner, Vec<hud::Line>)>,
        pub data_dir: PathBuf,
        pub claims: Vec<String>,
        pub keys: Vec<ModKey>,
        pub events: Vec<input::Event>,
        pub typed: Vec<input::Typed>,
        pub screen: Option<Vec<ui::Draw>>,
        pub cursor: Option<ui::Point>,
        pub post_source: Option<(Arc<str>, u64)>,
        pub post_params: Option<[f32; POST_PARAMS]>,
        pub post_data: Option<(Arc<[u32]>, u64)>,
        /// The pass over the frame after the first-person hand.
        pub hand_post_source: Option<(Arc<str>, u64)>,
        pub hand_post_params: Option<[f32; POST_PARAMS]>,
        pub hand_post_data: Option<(Arc<[u32]>, u64)>,
        /// The pass over the frame just before the HUD.
        pub hud_pre_source: Option<(Arc<str>, u64)>,
        pub hud_pre_params: Option<[f32; POST_PARAMS]>,
        pub hud_pre_data: Option<(Arc<[u32]>, u64)>,
        /// What the game was last told about that pass, so only changes cross the wire.
        pub hud_pre_sent: Option<(u64, u64)>,
        /// The pass over the frame just after the HUD.
        pub hud_post_source: Option<(Arc<str>, u64)>,
        pub hud_post_params: Option<[f32; POST_PARAMS]>,
        pub hud_post_data: Option<(Arc<[u32]>, u64)>,
        /// What the game was last told about that pass, so only changes cross the wire.
        pub hud_post_sent: Option<(u64, u64)>,
        /// The pass over the frame after translucent terrain.
        pub translucent_source: Option<(Arc<str>, u64)>,
        pub translucent_params: Option<[f32; POST_PARAMS]>,
        pub translucent_data: Option<(Arc<[u32]>, u64)>,
        /// What the game was last told about that pass, so only changes cross the wire.
        pub translucent_sent: Option<(u64, u64)>,
        /// The pass over the frame before the world.
        pub world_pre_source: Option<(Arc<str>, u64)>,
        pub world_pre_params: Option<[f32; POST_PARAMS]>,
        pub world_pre_data: Option<(Arc<[u32]>, u64)>,
        /// What the game was last told about that pass, so only changes cross the wire.
        pub world_pre_sent: Option<(u64, u64)>,
        pub surface: Vec<world::SurfaceHeights>,
        pub columns: Vec<world::ColumnBlocks>,
        pub flying_speed: Option<f32>,
        pub atlas: Option<Atlas>,
        /// Log lines since the last call's answer (level 1 error .. 4 debug), for the game's log.
        pub logs: Vec<(u8, String)>,
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::new(State::default());
    }

    /// The mod's state, for a call or for the glue.
    pub fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
        STATE.with(|s| f(&mut s.borrow_mut()))
    }
}

/// Prebuilt SDK mods (docs/android-mods.md): a mod written against this SDK, built as a library for the
/// game's target, is driven by the game through one C call, `horizon_sdk_entry`, which carries a [`wire::Request`]
/// and answers a [`wire::Reply`], both postcard-encoded. Everything a mod draws, plays or changes (its post pass and
/// its data, its sounds, its screen, its HUD, its camera shake, its block edits) crosses as data, so a new mod needs
/// no change to the game.
pub mod wire {
    use super::{__host, Registration, chat, game, hud, input, ui, world};
    use serde::{Deserialize, Serialize};
    use std::ffi::c_void;

    /// The SDK's current wire version. Version 2 adds [`Input::player_state`]
    /// and [`Input::held_keys`]. The host also drives prebuilt wire v1 mods.
    pub const VERSION: u32 = 2;
    /// Optional export: `extern "C" fn() -> u32`. Absent on wire v1 mods.
    pub const VERSION_ENTRY: &str = "horizon_sdk_wire_version";
    /// Optional export: `extern "C" fn() -> u32`, nonzero when the mod wants
    /// [`Call::PlayerChat`]. Absent on mods that don't.
    pub const PLAYER_CHAT_ENTRY: &str = "horizon_sdk_wants_player_chat";
    /// Optional export: `extern "C" fn() -> u32`, nonzero when the mod wants
    /// [`Call::PluginMessage`]. Absent on mods that don't.
    pub const PLUGIN_MESSAGES_ENTRY: &str = "horizon_sdk_wants_plugin_messages";
    /// Optional export: `extern "C" fn() -> u32`, nonzero when the mod wants
    /// [`Call::ServerPluginMessage`]. Absent on mods that don't.
    pub const SERVER_PLUGIN_MESSAGES_ENTRY: &str = "horizon_sdk_wants_server_plugin_messages";
    /// Optional export: `extern "C" fn() -> u32`, nonzero when the mod wants
    /// [`Call::ChatInfo`]. Absent on mods that don't.
    pub const CHAT_INFO_ENTRY: &str = "horizon_sdk_wants_chat_info";
    /// Optional export: `extern "C" fn() -> u32`, nonzero when the mod wants
    /// [`Call::Disconnect`]. Absent on mods that don't.
    pub const DISCONNECT_ENTRY: &str = "horizon_sdk_wants_disconnect";
    /// Optional export: `extern "C" fn() -> u32`, nonzero when the mod wants
    /// [`Call::IncomingChat`]. Absent on mods that don't.
    pub const INCOMING_CHAT_ENTRY: &str = "horizon_sdk_wants_incoming_chat";
    /// Optional export: `extern "C" fn() -> u32`, nonzero when the mod wants
    /// [`Call::ServerPlayerJoined`] and [`Call::ServerPlayerLeft`]. Absent on
    /// mods that don't.
    pub const SERVER_PLAYER_EVENTS_ENTRY: &str = "horizon_sdk_wants_server_player_events";
    /// The symbol an SDK mod exports: `extern "C" fn(&SdkCall)`.
    pub const ENTRY: &str = "horizon_sdk_entry";

    #[doc(hidden)]
    pub const RESOURCE_READ: u32 = 2;
    #[doc(hidden)]
    pub const RESOURCE_LIST: u32 = 3;
    #[doc(hidden)]
    pub const CAMERA_READ: u32 = 4;
    #[doc(hidden)]
    pub const INVENTORY_READ: u32 = 5;
    #[doc(hidden)]
    pub const EFFECTS_READ: u32 = 6;
    #[doc(hidden)]
    pub const PLAYERS_READ: u32 = 7;
    #[doc(hidden)]
    pub const HAND_STATE_READ: u32 = 8;
    #[doc(hidden)]
    pub const SCOREBOARD_READ: u32 = 9;
    #[doc(hidden)]
    pub const SERVER_ADDRESS_READ: u32 = 10;
    #[doc(hidden)]
    pub const BOSS_BARS_READ: u32 = 11;
    #[doc(hidden)]
    pub const TITLES_READ: u32 = 12;
    #[doc(hidden)]
    pub const BLOCK_READ: u32 = 13;
    #[doc(hidden)]
    pub const SERVER_INFO_READ: u32 = 14;
    #[doc(hidden)]
    pub const ACTION_HELD_READ: u32 = 15;
    #[doc(hidden)]
    pub const MOTION_READ: u32 = 16;
    #[doc(hidden)]
    pub const PLAYERS_WITH_DISPLAY_NAMES_READ: u32 = 17;
    #[doc(hidden)]
    pub const TEAMS_READ: u32 = 18;
    #[doc(hidden)]
    pub const OBJECTIVES_READ: u32 = 19;
    #[doc(hidden)]
    pub const OBJECTIVE_SCORES_READ: u32 = 20;
    #[doc(hidden)]
    pub const CONNECTION_READ: u32 = 21;
    #[doc(hidden)]
    pub const HUD_LAYERS_READ: u32 = 22;
    #[doc(hidden)]
    pub const TAB_PLAYERS_READ: u32 = 23;
    #[doc(hidden)]
    pub const STAT_READ: u32 = 24;
    #[doc(hidden)]
    pub const BIOME_READ: u32 = 25;
    #[doc(hidden)]
    pub const WEATHER_READ: u32 = 26;
    #[doc(hidden)]
    pub const TIME_SINCE_REST_READ: u32 = 27;
    #[doc(hidden)]
    pub const CHANNELS_READ: u32 = 28;
    #[doc(hidden)]
    pub const ENTITIES_READ: u32 = 29;
    #[doc(hidden)]
    pub const TAB_PLAYERS_WITH_ORDER_READ: u32 = 30;
    #[doc(hidden)]
    pub const BOAT_ROWING_READ: u32 = 31;
    #[doc(hidden)]
    pub const SLEEP_STATE_READ: u32 = 32;
    #[doc(hidden)]
    pub const HAND_FRAME_READ: u32 = 33;
    #[doc(hidden)]
    pub const TAB_ROWS_READ: u32 = 34;
    #[doc(hidden)]
    pub const CLIPBOARD_READ: u32 = 46;

    // Postcard encodes the original record as five positional fields. A sixth
    // field would be read as the start of the next record by older libraries.
    pub(super) type PlayerListEntryV1 = (u128, String, i32, i32, bool);

    // The tab row before the list order, as the original host answers it. Nine
    // positional fields; reading the newer ten-field row from these bytes would
    // run past the record, so a host that only knows `TAB_PLAYERS_READ` gets a
    // row with `list_order: 0`.
    pub(super) type TabPlayerV1 = (
        u128,
        String,
        Option<String>,
        String,
        Option<String>,
        i32,
        i32,
        bool,
        bool,
    );

    #[doc(hidden)]
    pub fn encode_players_v1(players: Vec<super::net::Player>) -> Vec<u8> {
        let rows: Vec<PlayerListEntryV1> = players
            .into_iter()
            .map(|p| (p.uuid, p.name, p.game_mode, p.latency, p.me))
            .collect();
        postcard::to_allocvec(&rows).unwrap_or_default()
    }

    #[doc(hidden)]
    pub fn encode_tab_players_v1(players: Vec<super::net::TabPlayer>) -> Vec<u8> {
        let rows: Vec<TabPlayerV1> = players
            .into_iter()
            .map(|p| {
                (
                    p.uuid,
                    p.name,
                    p.display_name,
                    p.drawn_name,
                    p.team,
                    p.game_mode,
                    p.latency,
                    p.me,
                    p.spectator,
                )
            })
            .collect();
        postcard::to_allocvec(&rows).unwrap_or_default()
    }

    pub type ReplyFn = extern "C" fn(ctx: *mut c_void, bytes: *const u8, len: usize);
    /// Host lookups over postcard. Kinds 0 and 1 query atlas sprites, 2 and 3
    /// read and list resources. Kinds 4 through 9 read camera, inventory,
    /// effects, the server player list, hand animation state and the sidebar
    /// scoreboard, kind 10 the server address, kind 11 the boss bars shown,
    /// kind 12 the title, subtitle and action bar, kind 13 one block of the
    /// loaded world, kind 14 the server settings (permission, difficulty and
    /// world border), kind 15 whether a gameplay action is down, kind 16
    /// the local player's movement and water contact, kind 17 the
    /// server player list including custom tab names, kind 28 the plugin
    /// channels the server registered, kind 29 the entities the server
    /// tracks in this client level, kind 30 the tab list with each row's
    /// list order, kind 31 the ridden boat's paddle phases, kind 32 the bed
    /// transition, kind 33 the rendered hand inputs and kind 34 the tab list
    /// rows as the overlay draws them.
    pub type AtlasFn = extern "C" fn(
        ctx: *mut c_void,
        kind: u32,
        req: *const u8,
        len: usize,
        reply: ReplyFn,
        reply_ctx: *mut c_void,
    );

    #[repr(C)]
    pub struct SdkCall {
        pub version: u32,
        pub req: *const u8,
        pub len: usize,
        pub reply: ReplyFn,
        pub reply_ctx: *mut c_void,
        pub atlas: AtlasFn,
        pub atlas_ctx: *mut c_void,
        /// The resources' version the atlas answers for.
        pub atlas_version: u64,
    }

    #[derive(Serialize, Deserialize, Debug, Clone)]
    pub enum Call {
        Init {
            id: String,
            name: String,
            data_dir: String,
        },
        Tick(u64),
        Frame(f32),
        Command {
            name: String,
            args: String,
        },
        Chat(String),
        /// Only the input and the answer.
        Sync,
        /// The player's outgoing line, for a mod that exports the opt-in
        /// symbol. Answer with [`super::chat::intercept`].
        PlayerChat(String),
        /// A server plugin channel message, for a mod that exports the
        /// opt-in symbol: the channel and the server's bytes.
        PluginMessage {
            channel: String,
            data: Vec<u8>,
        },
        /// A line arriving in the player's chat, for a mod that exports the
        /// chat-info opt-in symbol: the line with what vanilla knows about it
        /// (`system`, `overlay`, the sender's UUID when a player sent it, the
        /// chat type's registry name) and its plain text.
        ChatInfo(chat::ChatLine),
        /// The player was dropped from a server (or left it), for a mod that
        /// exports the disconnect opt-in symbol: the disconnect reason as
        /// plain text, empty when the server gave none. Read-only.
        Disconnect(String),
        /// A line about to show in the player's chat, for a mod that exports
        /// the incoming-chat opt-in symbol: the shown plain text. Answer with
        /// [`super::chat::intercept`] to cancel or replace it.
        IncomingChat(String),
        /// A plugin channel message from a player's client to a server-side
        /// mod that exports the opt-in symbol: the player's UUID, the channel
        /// and the bytes the client sent.
        ServerPluginMessage {
            player: u128,
            channel: String,
            data: Vec<u8>,
        },
        /// A player joined a server this game hosts, for a mod that exports
        /// the opt-in symbol: the UUID in network order and the plain name.
        ServerPlayerJoined {
            player: u128,
            name: String,
        },
        /// A player left a server this game hosts, for a mod that exports the
        /// opt-in symbol: the UUID in network order and the plain name.
        ServerPlayerLeft {
            player: u128,
            name: String,
        },
    }

    #[derive(Serialize, Deserialize, Debug, Clone, Default)]
    pub struct Input {
        pub snapshot: Option<__host::Snapshot>,
        pub events: Vec<input::Event>,
        pub typed: Vec<input::Typed>,
        /// Set: the cursor on the mod's screen (none when it isn't shown).
        pub cursor: Option<Option<ui::Point>>,
        pub surface: Vec<world::SurfaceHeights>,
        pub columns: Vec<world::ColumnBlocks>,
        /// The game closed the mod's screen.
        pub screen_closed: bool,
        /// The post pass the game holds: its source's hash and its data's version.
        pub post_have: (u64, u64),
        /// The pass after the hand the game holds: source hash and data version.
        pub hand_post_have: (u64, u64),
        /// Wire v2: state for the same tick as `snapshot`.
        pub player_state: Option<game::PlayerState>,
        /// Wire v2: vanilla names of held inputs, supplied with `snapshot`.
        pub held_keys: Vec<String>,
    }

    #[derive(Serialize, Deserialize, Debug, Clone)]
    pub struct Request {
        pub call: Call,
        pub input: Input,
    }

    #[derive(Serialize, Deserialize, Debug, Clone, Default)]
    pub struct Post {
        pub hash: u64,
        /// The source, when the game's `post_have` hash isn't this one.
        pub source: Option<String>,
        pub params: Option<[f32; __host::POST_PARAMS]>,
        pub data_version: u64,
        /// The words, when the game's `post_have` version isn't this one.
        pub data: Option<Vec<u32>>,
        /// Data was cleared.
        pub no_data: bool,
    }

    #[derive(Serialize, Deserialize, Debug, Clone, Default)]
    pub struct Reply {
        pub init: Option<Result<Registration, String>>,
        pub command: Option<Result<Option<String>, String>>,
        pub out: Vec<__host::Output>,
        pub logs: Vec<(u8, String)>,
        pub panel: Option<(hud::Corner, Vec<hud::Line>)>,
        pub screen: Option<Vec<ui::Draw>>,
        pub claims: Vec<String>,
        pub keys: Vec<__host::ModKey>,
        pub flying_speed: Option<f32>,
        /// None: no post pass.
        pub post: Option<Post>,
        /// The mod panicked in this call.
        pub panicked: bool,
    }

    std::thread_local! {
        static ATLAS: std::cell::Cell<Option<(AtlasFn, usize)>> = const { std::cell::Cell::new(None) };
    }

    extern "C" fn take(ctx: *mut c_void, bytes: *const u8, len: usize) {
        // SAFETY: `ctx` is the caller's Vec, `bytes` live for the call.
        unsafe {
            (*ctx.cast::<Vec<u8>>()).extend_from_slice(std::slice::from_raw_parts(bytes, len))
        };
    }

    pub(super) fn lookup<T: for<'a> Deserialize<'a>>(
        kind: u32,
        query: &(impl Serialize + ?Sized),
    ) -> Option<T> {
        let (f, ctx) = ATLAS.with(std::cell::Cell::get)?;
        let req = postcard::to_allocvec(query).ok()?;
        let mut out: Vec<u8> = Vec::new();
        f(
            ctx as *mut c_void,
            kind,
            req.as_ptr(),
            req.len(),
            take,
            (&raw mut out).cast(),
        );
        postcard::from_bytes(&out).ok()
    }

    /// The mod's side of `horizon_sdk_entry` (made by `export_mod!`).
    pub fn serve(exports: &__host::Exports, call: &SdkCall) {
        let previous = ATLAS.with(|a| a.replace(Some((call.atlas, call.atlas_ctx as usize))));
        let reply = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(exports, call)))
            .unwrap_or_else(|_| {
                __host::with(|s| s.out.clear());
                Reply {
                    panicked: true,
                    ..Reply::default()
                }
            });
        ATLAS.with(|a| a.set(previous));
        if let Ok(bytes) = postcard::to_allocvec(&reply) {
            (call.reply)(call.reply_ctx, bytes.as_ptr(), bytes.len());
        }
    }

    fn run(exports: &__host::Exports, call: &SdkCall) -> Reply {
        if call.version != VERSION || call.req.is_null() {
            return Reply {
                panicked: true,
                ..Reply::default()
            };
        }
        // SAFETY: the game's bytes, alive for the call.
        let bytes = unsafe { std::slice::from_raw_parts(call.req, call.len) };
        let Ok(req) = postcard::from_bytes::<Request>(bytes) else {
            return Reply {
                panicked: true,
                ..Reply::default()
            };
        };
        let version = call.atlas_version;
        let frame = matches!(req.call, Call::Frame(_));
        let have = req.input.post_have;
        let have_hand = req.input.hand_post_have;
        __host::with(|s| {
            if s.atlas.as_ref().is_none_or(|a| a.version != version) {
                s.atlas = Some(__host::Atlas {
                    blocks: std::sync::Arc::new(|names: &[String]| {
                        lookup(0, names).unwrap_or_default()
                    }),
                    textures: std::sync::Arc::new(|names: &[String]| {
                        lookup(1, names).unwrap_or_default()
                    }),
                    version,
                });
            }
            let i = req.input;
            if let Some(snapshot) = i.snapshot {
                s.snapshot = snapshot;
                s.player_state = i.player_state;
                s.held_keys = i.held_keys;
            }
            if i.screen_closed {
                s.screen = None;
                s.typed.clear();
            }
            s.events.extend(i.events);
            s.typed.extend(i.typed);
            if let Some(c) = i.cursor {
                s.cursor = c;
            }
            s.surface.extend(i.surface);
            s.columns.extend(i.columns);
        });
        let mut reply = Reply::default();
        match req.call {
            Call::Init { id, name, data_dir } => {
                __host::with(|s| {
                    s.id = id;
                    s.name = name;
                    s.data_dir = data_dir.into();
                });
                reply.init = Some((exports.init)());
            }
            Call::Tick(t) => (exports.tick)(t),
            Call::Frame(f) => (exports.frame)(f),
            Call::Command { name, args } => reply.command = Some((exports.command)(&name, &args)),
            Call::Chat(t) => (exports.chat)(&t),
            Call::PlayerChat(t) => (exports.player_chat)(&t),
            Call::PluginMessage { channel, data } => (exports.plugin_message)(&channel, &data),
            Call::ServerPluginMessage {
                player,
                channel,
                data,
            } => (exports.server_plugin_message)(player, &channel, &data),
            Call::ChatInfo(line) => (exports.chat_info)(line),
            Call::Disconnect(reason) => (exports.disconnect)(&reason),
            Call::IncomingChat(t) => (exports.incoming_chat)(&t),
            Call::ServerPlayerJoined { player, name } => {
                (exports.server_player_joined)(player, &name)
            }
            Call::ServerPlayerLeft { player, name } => (exports.server_player_left)(player, &name),
            Call::Sync => {}
        }
        ATLAS.with(|a| a.set(None));
        __host::with(|s| {
            reply.out = std::mem::take(&mut s.out);
            reply.logs = std::mem::take(&mut s.logs);
            reply.panel = s.panel.clone();
            reply.screen = s.screen.clone();
            reply.claims = s.claims.clone();
            reply.keys = s.keys.clone();
            reply.flying_speed = s.flying_speed;
            reply.post = s.post_source.as_ref().map(|(src, hash)| Post {
                hash: *hash,
                source: (*hash != have.0).then(|| src.to_string()),
                params: s.post_params,
                data_version: s.post_data.as_ref().map_or(0, |(_, v)| *v),
                data: s
                    .post_data
                    .as_ref()
                    .filter(|(_, v)| *v != have.1)
                    .map(|(d, _)| d.to_vec()),
                no_data: s.post_data.is_none(),
            });
            if s.hand_post_source.is_none()
                && s.hand_post_params.is_none()
                && s.hand_post_data.is_none()
            {
                if have_hand != (0, 0) {
                    reply.out.push(__host::Output::HandPost {
                        hash: 0,
                        source: None,
                        params: None,
                        data_version: 0,
                        data: None,
                        no_data: true,
                        clear: true,
                    });
                }
            } else if let Some((src, hash)) = &s.hand_post_source {
                reply.out.push(__host::Output::HandPost {
                    hash: *hash,
                    source: (*hash != have_hand.0).then(|| src.to_string()),
                    params: s.hand_post_params,
                    data_version: s.hand_post_data.as_ref().map_or(0, |(_, v)| *v),
                    data: s
                        .hand_post_data
                        .as_ref()
                        .filter(|(_, v)| *v != have_hand.1)
                        .map(|(d, _)| d.to_vec()),
                    no_data: s.hand_post_data.is_none(),
                    clear: false,
                });
            }
            if frame {
                let sent = s.hud_pre_sent;
                if let Some((src, hash)) = &s.hud_pre_source {
                    let data_version = s.hud_pre_data.as_ref().map_or(0, |(_, v)| *v);
                    reply.out.push(__host::Output::HudPre {
                        hash: *hash,
                        source: (Some(*hash) != sent.map(|(h, _)| h)).then(|| src.to_string()),
                        params: s.hud_pre_params,
                        data_version,
                        data: s
                            .hud_pre_data
                            .as_ref()
                            .filter(|(_, v)| Some(*v) != sent.map(|(_, v)| v))
                            .map(|(d, _)| d.to_vec()),
                        no_data: s.hud_pre_data.is_none(),
                        clear: false,
                    });
                    s.hud_pre_sent = Some((*hash, data_version));
                } else if sent.is_some() {
                    reply.out.push(__host::Output::HudPre {
                        hash: 0,
                        source: None,
                        params: None,
                        data_version: 0,
                        data: None,
                        no_data: true,
                        clear: true,
                    });
                    s.hud_pre_sent = None;
                }
                let sent = s.hud_post_sent;
                if let Some((src, hash)) = &s.hud_post_source {
                    let data_version = s.hud_post_data.as_ref().map_or(0, |(_, v)| *v);
                    reply.out.push(__host::Output::HudPost {
                        hash: *hash,
                        source: (Some(*hash) != sent.map(|(h, _)| h)).then(|| src.to_string()),
                        params: s.hud_post_params,
                        data_version,
                        data: s
                            .hud_post_data
                            .as_ref()
                            .filter(|(_, v)| Some(*v) != sent.map(|(_, v)| v))
                            .map(|(d, _)| d.to_vec()),
                        no_data: s.hud_post_data.is_none(),
                        clear: false,
                    });
                    s.hud_post_sent = Some((*hash, data_version));
                } else if sent.is_some() {
                    reply.out.push(__host::Output::HudPost {
                        hash: 0,
                        source: None,
                        params: None,
                        data_version: 0,
                        data: None,
                        no_data: true,
                        clear: true,
                    });
                    s.hud_post_sent = None;
                }
                let sent = s.translucent_sent;
                if let Some((src, hash)) = &s.translucent_source {
                    let data_version = s.translucent_data.as_ref().map_or(0, |(_, v)| *v);
                    reply.out.push(__host::Output::Translucent {
                        hash: *hash,
                        source: (Some(*hash) != sent.map(|(h, _)| h)).then(|| src.to_string()),
                        params: s.translucent_params,
                        data_version,
                        data: s
                            .translucent_data
                            .as_ref()
                            .filter(|(_, v)| Some(*v) != sent.map(|(_, v)| v))
                            .map(|(d, _)| d.to_vec()),
                        no_data: s.translucent_data.is_none(),
                        clear: false,
                    });
                    s.translucent_sent = Some((*hash, data_version));
                } else if sent.is_some() {
                    reply.out.push(__host::Output::Translucent {
                        hash: 0,
                        source: None,
                        params: None,
                        data_version: 0,
                        data: None,
                        no_data: true,
                        clear: true,
                    });
                    s.translucent_sent = None;
                }
                let sent = s.world_pre_sent;
                if let Some((src, hash)) = &s.world_pre_source {
                    let data_version = s.world_pre_data.as_ref().map_or(0, |(_, v)| *v);
                    reply.out.push(__host::Output::WorldPre {
                        hash: *hash,
                        source: (Some(*hash) != sent.map(|(h, _)| h)).then(|| src.to_string()),
                        params: s.world_pre_params,
                        data_version,
                        data: s
                            .world_pre_data
                            .as_ref()
                            .filter(|(_, v)| Some(*v) != sent.map(|(_, v)| v))
                            .map(|(d, _)| d.to_vec()),
                        no_data: s.world_pre_data.is_none(),
                        clear: false,
                    });
                    s.world_pre_sent = Some((*hash, data_version));
                } else if sent.is_some() {
                    reply.out.push(__host::Output::WorldPre {
                        hash: 0,
                        source: None,
                        params: None,
                        data_version: 0,
                        data: None,
                        no_data: true,
                        clear: true,
                    });
                    s.world_pre_sent = None;
                }
            }
        });
        reply
    }
}

/// The game's side: opening an SDK mod's library and calling it.
#[cfg(feature = "host")]
pub mod host {
    use super::wire::{self, Reply, Request, SdkCall};
    use std::ffi::c_void;

    pub struct SdkLib {
        _lib: libloading::Library,
        entry: extern "C" fn(&SdkCall),
        version: u32,
        legacy: Option<super::legacy::Layout>,
        wants_player_chat: bool,
        wants_plugin_messages: bool,
        wants_server_plugin_messages: bool,
        wants_chat_info: bool,
        wants_disconnect: bool,
        wants_incoming_chat: bool,
        wants_server_player_events: bool,
    }

    /// The game's atlas and resource lookups for one call. See [`wire::AtlasFn`].
    pub type Lookup<'a> = &'a dyn Fn(u32, &[u8]) -> Vec<u8>;

    extern "C" fn take(ctx: *mut c_void, bytes: *const u8, len: usize) {
        // SAFETY: `ctx` is the caller's Vec, `bytes` live for the call.
        unsafe {
            (*ctx.cast::<Vec<u8>>()).extend_from_slice(std::slice::from_raw_parts(bytes, len))
        };
    }
    extern "C" fn atlas(
        ctx: *mut c_void,
        kind: u32,
        req: *const u8,
        len: usize,
        reply: wire::ReplyFn,
        reply_ctx: *mut c_void,
    ) {
        // SAFETY: `ctx` is the `Lookup` of the call in progress; `req` the mod's live bytes.
        let (f, bytes) = unsafe {
            (
                &*ctx.cast::<Lookup<'_>>(),
                std::slice::from_raw_parts(req, len),
            )
        };
        let out = f(kind, bytes);
        reply(reply_ctx, out.as_ptr(), out.len());
    }

    impl SdkLib {
        /// Opens `path` if it exports [`wire::ENTRY`]; `Ok(None)` when it is a plain ABI mod.
        ///
        /// The library runs with the game's rights. The player installed it and left it on.
        pub fn open(path: &std::path::Path) -> Result<Option<Self>, String> {
            // SAFETY: the caller's promise.
            let lib = unsafe { libloading::Library::new(path) }.map_err(|e| e.to_string())?;
            // SAFETY: the symbol has this type by the ABI.
            let entry = match unsafe { lib.get::<extern "C" fn(&SdkCall)>(wire::ENTRY.as_bytes()) }
            {
                Ok(f) => *f,
                Err(_) => return Ok(None),
            };
            // SAFETY: SDK mods exporting this symbol implement the wire version function.
            let version =
                unsafe { lib.get::<extern "C" fn() -> u32>(wire::VERSION_ENTRY.as_bytes()) }
                    .map(|f| f())
                    .unwrap_or(1);
            if !matches!(version, 1 | wire::VERSION) {
                return Err(format!("unsupported SDK wire version {version}"));
            }
            // SAFETY: the optional symbol has this type by the ABI.
            let wants_player_chat =
                unsafe { lib.get::<extern "C" fn() -> u32>(wire::PLAYER_CHAT_ENTRY.as_bytes()) }
                    .map(|f| f() != 0)
                    .unwrap_or(false);
            // SAFETY: the optional symbol has this type by the ABI.
            let wants_plugin_messages = unsafe {
                lib.get::<extern "C" fn() -> u32>(wire::PLUGIN_MESSAGES_ENTRY.as_bytes())
            }
            .map(|f| f() != 0)
            .unwrap_or(false);
            // SAFETY: the optional symbol has this type by the ABI.
            let wants_server_plugin_messages = unsafe {
                lib.get::<extern "C" fn() -> u32>(wire::SERVER_PLUGIN_MESSAGES_ENTRY.as_bytes())
            }
            .map(|f| f() != 0)
            .unwrap_or(false);
            // SAFETY: the optional symbol has this type by the ABI.
            let wants_chat_info =
                unsafe { lib.get::<extern "C" fn() -> u32>(wire::CHAT_INFO_ENTRY.as_bytes()) }
                    .map(|f| f() != 0)
                    .unwrap_or(false);
            // SAFETY: the optional symbol has this type by the ABI.
            let wants_disconnect =
                unsafe { lib.get::<extern "C" fn() -> u32>(wire::DISCONNECT_ENTRY.as_bytes()) }
                    .map(|f| f() != 0)
                    .unwrap_or(false);
            // SAFETY: the optional symbol has this type by the ABI.
            let wants_incoming_chat =
                unsafe { lib.get::<extern "C" fn() -> u32>(wire::INCOMING_CHAT_ENTRY.as_bytes()) }
                    .map(|f| f() != 0)
                    .unwrap_or(false);
            let wants_server_player_events = unsafe {
                lib.get::<extern "C" fn() -> u32>(wire::SERVER_PLAYER_EVENTS_ENTRY.as_bytes())
            }
            .map(|f| f() != 0)
            .unwrap_or(false);
            let mut sdk = Self {
                _lib: lib,
                entry,
                version,
                legacy: None,
                wants_player_chat,
                wants_plugin_messages,
                wants_server_plugin_messages,
                wants_chat_info,
                wants_disconnect,
                wants_incoming_chat,
                wants_server_player_events,
            };
            if version == 1 {
                sdk.legacy =
                    super::legacy::detect(|bytes| sdk.call_bytes(bytes, 0, &|_, _| Vec::new()));
                if sdk.legacy.is_none() {
                    return Err("unsupported wire v1 SDK layout".into());
                }
            } else {
                sdk.legacy =
                    super::legacy::detect_v2(|bytes| sdk.call_bytes(bytes, 0, &|_, _| Vec::new()));
            }
            Ok(Some(sdk))
        }

        /// The wire version this library uses.
        pub fn version(&self) -> u32 {
            self.version
        }

        /// Whether this mod exported the opt-in to see outgoing chat.
        pub fn wants_player_chat(&self) -> bool {
            self.wants_player_chat
        }

        /// Whether this mod exported the opt-in to see server plugin messages.
        pub fn wants_plugin_messages(&self) -> bool {
            self.wants_plugin_messages
        }

        /// Whether this mod exported the opt-in to see plugin messages from
        /// players' clients on a server.
        pub fn wants_server_plugin_messages(&self) -> bool {
            self.wants_server_plugin_messages
        }

        /// Whether this mod exported the opt-in to see chat lines with their
        /// system/overlay/sender/chat-type fields.
        pub fn wants_chat_info(&self) -> bool {
            self.wants_chat_info
        }

        /// Whether this mod exported the opt-in to hear when the player
        /// leaves a server.
        pub fn wants_disconnect(&self) -> bool {
            self.wants_disconnect
        }

        /// Whether this mod exported the opt-in to change or cancel an
        /// incoming chat line.
        pub fn wants_incoming_chat(&self) -> bool {
            self.wants_incoming_chat
        }

        /// Whether this mod exported the opt-in to hear players joining and
        /// leaving a hosted server.
        pub fn wants_server_player_events(&self) -> bool {
            self.wants_server_player_events
        }

        /// One call; none when the mod's answer can't be read.
        pub fn call(&self, req: &Request, atlas_version: u64, lookup: Lookup<'_>) -> Option<Reply> {
            let bytes = match self.legacy {
                Some(layout) => layout.encode(req),
                None => postcard::to_allocvec(req),
            }
            .ok()?;
            let mut out = self.call_bytes(&bytes, atlas_version, lookup);
            match self.legacy {
                Some(layout) => layout.decode(&mut out).ok(),
                None => postcard::from_bytes(&out).ok(),
            }
        }

        fn call_bytes(&self, bytes: &[u8], atlas_version: u64, lookup: Lookup<'_>) -> Vec<u8> {
            let mut out: Vec<u8> = Vec::new();
            let mut l: Lookup<'_> = lookup;
            let call = SdkCall {
                version: self.version,
                req: bytes.as_ptr(),
                len: bytes.len(),
                reply: take,
                reply_ctx: (&raw mut out).cast(),
                atlas,
                atlas_ctx: (&raw mut l).cast(),
                atlas_version,
            };
            (self.entry)(&call);
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{__host, Server, chat, clipboard, game, net, render};

    #[derive(serde::Serialize, serde::Deserialize, Debug, PartialEq)]
    enum V1Output {
        Chat { name: String, text: String },
        Screen { open: bool },
        Commands { commands: Vec<String> },
        Edit { edit: u32 },
        Surface { tag: u32 },
        Columns { tag: u32 },
        Keys,
        Sound { event: String },
        Shake { strength: f32, seconds: f32 },
        Push { velocity: [f32; 3] },
        Carry { delta: [f32; 3], turn: f32 },
    }

    #[test]
    fn appended_outputs_leave_the_v1_variant_numbers_alone() {
        let old = V1Output::Carry {
            delta: [1.0, 2.0, 3.0],
            turn: 4.0,
        };
        let bytes = postcard::to_allocvec(&old).unwrap();
        let decoded: __host::Output = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(
            decoded,
            __host::Output::Carry {
                delta: [1.0, 2.0, 3.0],
                turn: 4.0
            }
        );
        let bytes = postcard::to_allocvec(&decoded).unwrap();
        assert_eq!(postcard::from_bytes::<V1Output>(&bytes).unwrap(), old);
    }

    #[derive(serde::Serialize, serde::Deserialize)]
    struct V1Input {
        snapshot: Option<super::__host::Snapshot>,
        events: Vec<super::input::Event>,
        typed: Vec<super::input::Typed>,
        cursor: Option<Option<super::ui::Point>>,
        surface: Vec<super::world::SurfaceHeights>,
        columns: Vec<super::world::ColumnBlocks>,
        screen_closed: bool,
        post_have: (u64, u64),
    }

    #[test]
    fn entity_outline_is_an_appended_output() {
        __host::with(|s| s.out.clear());
        render::entity_outline(42, Some(0xff0000));
        render::entity_outline(43, None);
        let out = __host::with(|s| s.out.clone());
        assert_eq!(
            out,
            vec![
                __host::Output::EntityOutline {
                    entity_id: 42,
                    color: Some(0xff0000)
                },
                __host::Output::EntityOutline {
                    entity_id: 43,
                    color: None
                },
            ]
        );
    }

    #[test]
    fn entity_visibility_is_an_appended_output() {
        __host::with(|s| s.out.clear());
        render::entity_visible(45, false);
        render::entity_visible(46, true);
        let out = __host::with(|s| s.out.clone());
        assert_eq!(
            out,
            vec![
                __host::Output::EntityVisible {
                    entity_id: 45,
                    visible: false
                },
                __host::Output::EntityVisible {
                    entity_id: 46,
                    visible: true
                },
            ]
        );
    }

    #[test]
    fn use_animation_is_an_appended_output() {
        __host::with(|s| s.out.clear());
        render::use_animation(render::Hand::Main, Some(render::UseAnimation::Eat));
        render::use_animation(render::Hand::Off, None);
        let out = __host::with(|s| s.out.clone());
        assert_eq!(
            out,
            vec![
                __host::Output::UseAnimation(render::Hand::Main, Some(render::UseAnimation::Eat)),
                __host::Output::UseAnimation(render::Hand::Off, None),
            ]
        );
    }

    #[test]
    fn held_item_model_is_an_appended_output() {
        __host::with(|s| s.out.clear());
        render::held_item_model(render::Hand::Main, Some("mymod:view_model"));
        render::held_item_model(render::Hand::Off, Some(&"x".repeat(129)));
        render::held_item_model(render::Hand::Off, Some("no_namespace"));
        render::held_item_model(render::Hand::Off, None);
        assert_eq!(
            __host::with(|s| s.out.clone()),
            vec![
                __host::Output::HeldItemModel(
                    render::Hand::Main,
                    Some("mymod:view_model".to_owned())
                ),
                __host::Output::HeldItemModel(render::Hand::Off, None),
            ]
        );
    }

    #[test]
    fn held_item_layers_are_validated_and_appended() {
        __host::with(|s| s.out.clear());
        render::held_item_layer(render::Hand::Main, "mymod:view", Some(0x80FF_0080), true);
        render::held_item_layer(render::Hand::Off, &"x".repeat(129), None, false);
        render::held_item_layer(render::Hand::Off, "no_namespace", None, false);
        render::held_item_layer(render::Hand::Off, "mymod:cover", None, false);
        assert_eq!(
            __host::with(|s| s.out.clone()),
            vec![
                __host::Output::HeldItemLayer {
                    hand: render::Hand::Main,
                    item: "mymod:view".to_owned(),
                    color: Some(0x80FF_0080),
                    full_bright: true,
                },
                __host::Output::HeldItemLayer {
                    hand: render::Hand::Off,
                    item: "mymod:cover".to_owned(),
                    color: None,
                    full_bright: false,
                },
            ]
        );
    }

    #[test]
    fn held_item_layer_poses_are_sanitized_bounded_and_appended() {
        __host::with(|s| s.out.clear());
        render::held_item_layer_pose(
            render::Hand::Main,
            1,
            [0.5, -1.0, 2.0, 15.0, f32::NAN, -10.0, 2.0],
        );
        render::held_item_layer_pose(render::Hand::Off, 0, [0.0; 7]);
        render::held_item_layer_pose(render::Hand::Off, 32, [9.0; 7]);
        assert_eq!(
            __host::with(|s| s.out.clone()),
            vec![
                __host::Output::HeldItemLayerPose(
                    render::Hand::Main,
                    1,
                    [0.5, -1.0, 2.0, 15.0, 0.0, -10.0, 2.0],
                ),
                __host::Output::HeldItemLayerPose(
                    render::Hand::Off,
                    0,
                    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]
                ),
            ]
        );
    }

    #[test]
    fn world_overlay_requests_are_bounded_and_appended() {
        __host::with(|s| s.out.clear());
        render::block_highlight([1, 2, 3], 0xffff_0000, 99.0);
        render::block_highlight([4, 5, 6], 0xff00_ff00, f32::NAN);
        render::light_marker([7, 8, 9], Some(200), Some(3));
        render::light_marker([10, 11, 12], None, None);
        let out = __host::with(|s| s.out.clone());
        assert_eq!(
            out,
            vec![
                __host::Output::BlockHighlight {
                    pos: [1, 2, 3],
                    argb: 0xffff_0000,
                    width: 4.0
                },
                __host::Output::BlockHighlight {
                    pos: [4, 5, 6],
                    argb: 0xff00_ff00,
                    width: 1.0
                },
                __host::Output::LightMarker {
                    pos: [7, 8, 9],
                    block: Some(15),
                    sky: Some(3)
                },
            ]
        );
        let bytes = postcard::to_allocvec(&out[0]).unwrap();
        assert_eq!(
            postcard::from_bytes::<__host::Output>(&bytes).unwrap(),
            out[0]
        );
    }

    #[test]
    fn world_primitives_are_bounded_and_appended() {
        __host::with(|s| s.out.clear());
        assert!(!render::world_primitive(
            render::WorldShape::Line {
                from: [f64::NAN, 0.0, 0.0],
                to: [0.0; 3],
                color: 0xffff_0000,
                width: 1.0,
            },
            false
        ));
        assert!(render::world_primitive(
            render::WorldShape::BoxOutline {
                min: [0.0; 3],
                max: [1.0, 2.0, 3.0],
                color: 0xff00_ff00,
                width: 99.0,
            },
            true
        ));
        assert!(render::world_primitive(
            render::WorldShape::Beam {
                base: [1.0, 2.0, 3.0],
                height: 9999,
                color: 0xff00_00ff,
            },
            false
        ));
        assert!(render::world_primitive(
            render::WorldShape::Text {
                at: [4.0, 5.0, 6.0],
                text: "x".repeat(200),
                color: 0xffff_ffff,
                scale: f32::NAN,
                scale_with_distance: true,
                background: true,
            },
            false
        ));
        let out = __host::with(|s| s.out.clone());
        assert_eq!(
            out,
            vec![
                __host::Output::WorldPrimitive {
                    shape: render::WorldShape::BoxOutline {
                        min: [0.0; 3],
                        max: [1.0, 2.0, 3.0],
                        color: 0xff00_ff00,
                        width: 4.0,
                    },
                    through_walls: true,
                },
                __host::Output::WorldPrimitive {
                    shape: render::WorldShape::Beam {
                        base: [1.0, 2.0, 3.0],
                        height: 2048,
                        color: 0xff00_00ff,
                    },
                    through_walls: false,
                },
                __host::Output::WorldPrimitive {
                    shape: render::WorldShape::Text {
                        at: [4.0, 5.0, 6.0],
                        text: "x".repeat(render::WORLD_TEXT_CHARS),
                        color: 0xffff_ffff,
                        scale: 1.0,
                        scale_with_distance: true,
                        background: true,
                    },
                    through_walls: false,
                },
            ]
        );
        for want in &out {
            let bytes = postcard::to_allocvec(want).unwrap();
            assert_eq!(
                postcard::from_bytes::<__host::Output>(&bytes).unwrap(),
                *want
            );
        }
    }

    #[test]
    fn entity_visuals_are_bounded_and_appended() {
        __host::with(|s| s.out.clear());
        render::name_tag(7, Some(false), Some("x".repeat(300)));
        render::name_tag(8, None, None);
        assert!(!render::particle("spark", [0.0; 3], [0.0; 3]));
        assert!(!render::particle(
            "mymod:spark",
            [f64::NAN, 0.0, 0.0],
            [0.0; 3]
        ));
        assert!(render::particle(
            "mymod:spark",
            [1.0, 2.0, 3.0],
            [4.0, 5.0, 6.0]
        ));
        render::entity_scale(7, None);
        render::entity_scale(9, Some(200.0));
        render::entity_scale(10, Some(f32::NAN));
        render::entity_scale(11, Some(1.5));
        render::entity_tint(7, None);
        render::entity_tint(12, Some(0x80FF_8040));
        let long = "x".repeat(__host::LAYER_NAME_MAX + 1);
        render::entity_layer(13, "", "entity/cape", None, false);
        render::entity_layer(13, "humanoid", &long, None, false);
        render::entity_layer(13, "humanoid", "entity/cape", Some(0x40FF_0080), true);
        let out = __host::with(|s| s.out.clone());
        assert_eq!(
            out,
            vec![
                __host::Output::NameTag {
                    entity_id: 7,
                    visible: Some(false),
                    text: Some("x".repeat(__host::NAME_TAG_CHARS)),
                },
                __host::Output::Particle {
                    name: "mymod:spark".to_owned(),
                    at: [1.0, 2.0, 3.0],
                    velocity: [4.0, 5.0, 6.0],
                },
                __host::Output::RenderScale {
                    entity_id: 7,
                    scale: None
                },
                __host::Output::RenderScale {
                    entity_id: 9,
                    scale: Some(100.0)
                },
                __host::Output::RenderScale {
                    entity_id: 11,
                    scale: Some(1.5)
                },
                __host::Output::EntityTint {
                    entity_id: 7,
                    color: None
                },
                __host::Output::EntityTint {
                    entity_id: 12,
                    color: Some(0x80FF_8040)
                },
                __host::Output::EntityLayer {
                    entity_id: 13,
                    model: "humanoid".to_owned(),
                    texture: "entity/cape".to_owned(),
                    color: Some(0x40FF_0080),
                    full_bright: true,
                },
            ]
        );
        for want in &out {
            let bytes = postcard::to_allocvec(want).unwrap();
            assert_eq!(
                postcard::from_bytes::<__host::Output>(&bytes).unwrap(),
                *want
            );
        }
    }

    #[test]
    fn entity_glow_keeps_valid_names_and_colors_and_drops_bad_names() {
        __host::with(|s| s.out.clear());
        let long = "x".repeat(__host::LAYER_NAME_MAX + 1);
        render::entity_glow(41, "", Some(0x40FF_0080));
        render::entity_glow(42, &long, None);
        render::entity_glow(43, "entity/cape", None);
        render::entity_glow(44, "entity/spark", Some(0x80FF_8040));
        let out = __host::with(|s| s.out.clone());
        assert_eq!(
            out,
            vec![
                __host::Output::EntityGlow {
                    entity_id: 43,
                    texture: "entity/cape".to_owned(),
                    color: None,
                },
                __host::Output::EntityGlow {
                    entity_id: 44,
                    texture: "entity/spark".to_owned(),
                    color: Some(0x80FF_8040),
                },
            ]
        );
        for want in &out {
            let bytes = postcard::to_allocvec(want).unwrap();
            assert_eq!(
                postcard::from_bytes::<__host::Output>(&bytes).unwrap(),
                *want
            );
        }
    }

    #[test]
    fn particle_visibility_is_validated_and_appended() {
        __host::with(|s| s.out.clear());
        assert!(!render::particle_visible("spark", false));
        assert!(!render::particle_visible("mymod:", false));
        assert!(!render::particle_visible(
            &format!("mymod:{}", "x".repeat(__host::PARTICLE_NAME_MAX)),
            false
        ));
        assert!(render::particle_visible("minecraft:rain", false));
        assert!(render::particle_visible("minecraft:rain", true));
        let out = __host::with(|s| s.out.clone());
        assert_eq!(
            out,
            vec![
                __host::Output::ParticleVisible("minecraft:rain".into(), false),
                __host::Output::ParticleVisible("minecraft:rain".into(), true),
            ]
        );
        for want in &out {
            let bytes = postcard::to_allocvec(want).unwrap();
            assert_eq!(
                postcard::from_bytes::<__host::Output>(&bytes).unwrap(),
                *want
            );
        }
    }

    #[test]
    fn a_v1_mod_decodes_an_input_with_the_appended_field() {
        let mut input = super::wire::Input::default();
        input.hand_post_have = (7, 9);
        let bytes = postcard::to_allocvec(&input).unwrap();
        let old: V1Input = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(old.post_have, (0, 0));
    }

    #[test]
    fn hand_pose_replaces_values_the_game_would_reject() {
        __host::with(|s| s.out.clear());
        render::hand_pose(render::Hand::Main, [f32::NAN, 1.0, 2.0, 3.0, 4.0, 5.0, 0.0]);
        render::item_pose(
            render::Hand::Off,
            [0.0, f32::INFINITY, 0.0, 0.0, 0.0, 0.0, f32::NAN],
        );
        let out = __host::with(|s| s.out.clone());
        assert!(matches!(
            &out[0],
            __host::Output::HandPose { hand: render::Hand::Main, pose }
                if *pose == [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 1.0]
        ));
        assert!(matches!(
            &out[1],
            __host::Output::ItemPose { hand: render::Hand::Off, pose }
                if *pose == [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]
        ));
    }
    fn state<T>(f: impl FnOnce(&mut __host::State) -> T) -> T {
        __host::with(f)
    }

    /// Without a server behind the player, the network asks are refused and
    /// queue nothing: there is nowhere to send.
    #[test]
    fn no_server_means_no_tell_no_net() {
        state(|s| s.snapshot.server = Server::None);
        assert!(!chat::tell(None, "hello"));
        assert!(!chat::tell(Some("Bob"), "hi"));
        assert!(!net::send("cells:state", b"x"));
        assert!(!net::send_raw("my:channel", b"x"));
        assert!(!net::register_channel("cells:state"));
        assert!(state(|s| s.out.is_empty()));
    }

    /// A server that carries mod messages takes `net::send`; the bytes reach
    /// the server half unchanged.
    #[test]
    fn a_server_with_mod_messages_takes_a_message() {
        state(|s| {
            s.snapshot.server = Server::Integrated;
            s.snapshot.mod_net = true;
        });
        assert!(net::send("cells:state", b"\x01\x02"));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![__host::Output::ModNet {
                channel: "cells:state".into(),
                data: vec![1, 2]
            }]
        );
    }

    /// Without mod messages a vanilla server still takes a raw plugin channel
    /// packet on the mod's own channel, and refuses Horizon's namespace.
    #[test]
    fn a_vanilla_server_takes_raw_packets_only() {
        state(|s| {
            s.snapshot.server = Server::Integrated;
            s.snapshot.mod_net = false;
        });
        assert!(!net::send("cells:state", b"x"));
        assert!(net::send_raw("cells:state", b"\x07"));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![__host::Output::RawNet {
                channel: "cells:state".into(),
                data: vec![7]
            }]
        );
    }

    /// Mod messages are checked before queueing, so a call that reports
    /// success is not dropped by the host later.
    #[test]
    fn mod_net_messages_are_checked_before_queueing() {
        state(|s| {
            s.snapshot.server = Server::Integrated;
            s.snapshot.mod_net = true;
        });
        assert!(!net::send("Bad:id", &[1]));
        assert!(!net::send("minecraft:state", &[1]));
        assert!(!net::send("cells:", &[1]));
        assert!(!net::send("cells:state", &[0; net::MOD_NET_DATA_SIZE + 1]));
        assert!(state(|s| s.out.is_empty()));
        assert!(net::send("cells:state", &[0; net::MOD_NET_DATA_SIZE]));
        let out = state(|s| std::mem::take(&mut s.out));
        assert!(matches!(&out[..], [__host::Output::ModNet { data, .. }]
                if data.len() == net::MOD_NET_DATA_SIZE));
    }

    /// A window's plugin packets fit vanilla's serverbound cap: a bigger
    /// payload is refused, the full limit still goes out, and a channel
    /// announcement past the same cap queues nothing.
    #[test]
    fn raw_packets_fit_the_serverbound_payload_limit() {
        state(|s| s.snapshot.server = Server::Integrated);
        assert!(!net::send_raw(
            "cells:state",
            &[0; net::SERVERBOUND_PAYLOAD_SIZE + 1]
        ));
        assert!(state(|s| s.out.is_empty()));
        assert!(net::send_raw(
            "cells:state",
            &[7; net::SERVERBOUND_PAYLOAD_SIZE]
        ));
        let out = state(|s| std::mem::take(&mut s.out));
        assert!(matches!(&out[..], [__host::Output::RawNet { data, .. }]
                if data.len() == net::SERVERBOUND_PAYLOAD_SIZE));
        let names: Vec<String> = (0..128).map(|i| format!("cells:{:0250}", i)).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        assert!(!net::register_channels(&names));
        assert!(state(|s| s.out.is_empty()));
    }

    /// A mod tells the server which plugin channels it answers on, in one
    /// packet per announcement, with the same names the host keeps.
    #[test]
    fn channel_registration_sends_the_vanilla_announcement() {
        state(|s| s.snapshot.server = Server::Integrated);
        assert!(net::register_channel("cells:state"));
        assert!(net::unregister_channels(&["cells:state", "cells:recipe"]));
        assert!(!net::register_channels(&[]));
        assert!(!net::register_channel("horizon:mod_net"));
        assert!(!net::register_channel("nocolon"));
        assert!(!net::register_channel(&"a".repeat(257)));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![
                __host::Output::RawNet {
                    channel: "minecraft:register".into(),
                    data: b"cells:state\0".to_vec(),
                },
                __host::Output::RawNet {
                    channel: "minecraft:unregister".into(),
                    data: b"cells:state\0cells:recipe\0".to_vec(),
                },
            ]
        );
    }

    /// `chat::tell` says a line, and a line only once, as the player.
    #[test]
    fn tell_queues_the_players_own_line() {
        state(|s| s.snapshot.server = Server::Dedicated);
        assert!(chat::tell(None, "  hi  "));
        assert!(!chat::tell(None, "   "));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![__host::Output::Tell {
                target: None,
                text: "hi".into()
            }]
        );
    }

    /// A server half changes one player's tab name and clears it with None.
    #[test]
    fn set_list_name_queues_the_tab_name_and_its_reset() {
        state(|s| s.snapshot.server = Server::Dedicated);
        assert!(net::set_list_name(0x1234, Some("[ADMIN] Bob")));
        assert!(net::set_list_name(0x1234, None));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![
                __host::Output::ServerListName {
                    player: 0x1234,
                    name: Some("[ADMIN] Bob".into()),
                },
                __host::Output::ServerListName {
                    player: 0x1234,
                    name: None,
                },
            ]
        );
    }

    /// A server half changes one player's tab lines and clears the header.
    #[test]
    fn set_list_header_footer_queues_the_tab_lines_and_their_reset() {
        state(|s| s.snapshot.server = Server::Dedicated);
        assert!(net::set_list_header_footer(
            0x1234,
            Some("Welcome"),
            Some("Ready")
        ));
        assert!(net::set_list_header_footer(0x1234, None, Some("")));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![
                __host::Output::ServerListHeaderFooter {
                    player: 0x1234,
                    header: Some("Welcome".into()),
                    footer: Some("Ready".into()),
                },
                __host::Output::ServerListHeaderFooter {
                    player: 0x1234,
                    header: None,
                    footer: Some(String::new()),
                },
            ]
        );
    }

    /// A server half places one player in the tab list and leaves the order set.
    #[test]
    fn set_list_order_queues_the_tab_position() {
        state(|s| s.snapshot.server = Server::Dedicated);
        assert!(net::set_list_order(0x1234, -3));
        assert!(net::set_list_order(0x1234, 7));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![
                __host::Output::ServerListOrder(0x1234, -3),
                __host::Output::ServerListOrder(0x1234, 7),
            ]
        );
    }

    /// A server half hides one entity from a viewer and shows it again.
    #[test]
    fn hide_entity_from_queues_the_viewers_choice() {
        state(|s| s.snapshot.server = Server::Dedicated);
        assert!(net::hide_entity_from(0x1234, 42, true));
        assert!(net::hide_entity_from(0x1234, 42, false));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![
                __host::Output::ServerHideEntity(0x1234, 42, true),
                __host::Output::ServerHideEntity(0x1234, 42, false),
            ]
        );
    }

    /// A server half renames one player in chat and clears the name again.
    #[test]
    fn set_nickname_queues_the_chat_name() {
        state(|s| s.snapshot.server = Server::Dedicated);
        assert!(net::set_nickname(0x1234, Some("Sir Bob")));
        assert!(net::set_nickname(0x1234, None));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![
                __host::Output::ServerNickname(0x1234, Some("Sir Bob".into())),
                __host::Output::ServerNickname(0x1234, None),
            ]
        );
    }

    /// A server half sets and clears one player's name in chat lines.
    #[test]
    fn set_display_name_queues_the_chat_line_name() {
        state(|s| s.snapshot.server = Server::Dedicated);
        assert!(net::set_display_name(0x1234, Some("Count Bob")));
        assert!(net::set_display_name(0x1234, None));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![
                __host::Output::ServerDisplayName(0x1234, Some("Count Bob".into())),
                __host::Output::ServerDisplayName(0x1234, None),
            ]
        );
    }

    /// A server half shows one player a title, keeping negative timings so
    /// the client holds the ones it already has, and refusing bad text.
    #[test]
    fn send_title_queues_the_title_subtitle_and_timings() {
        state(|s| s.snapshot.server = Server::Dedicated);
        assert!(net::send_title(0x1234, "Ready", "Go", 5, 70, 20));
        assert!(net::send_title(0x1234, "", "", -1, -1, -1));
        assert!(!net::send_title(0x1234, &"x".repeat(32768), "", 0, 0, 0));
        assert!(!net::send_title(
            0x1234,
            "t",
            &"\u{1F600}".repeat(16384),
            0,
            0,
            0
        ));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![
                __host::Output::ServerTitle {
                    player: 0x1234,
                    title: "Ready".into(),
                    subtitle: "Go".into(),
                    fade_in: 5,
                    stay: 70,
                    fade_out: 20,
                },
                __host::Output::ServerTitle {
                    player: 0x1234,
                    title: String::new(),
                    subtitle: String::new(),
                    fade_in: -1,
                    stay: -1,
                    fade_out: -1,
                },
            ]
        );
    }

    /// A server half broadcasts one line to everyone, refusing text longer
    /// than the system chat packet allows.
    #[test]
    fn broadcast_queues_the_server_line() {
        state(|s| s.snapshot.server = Server::Dedicated);
        assert!(chat::broadcast("Ready"));
        assert!(chat::broadcast(""));
        assert!(!chat::broadcast(&"x".repeat(32768)));
        assert!(!chat::broadcast(&"\u{1F600}".repeat(16384)));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![
                __host::Output::ServerBroadcast("Ready".into()),
                __host::Output::ServerBroadcast(String::new()),
            ]
        );
    }

    /// A server half sends one line as the named player, with the packet's
    /// length limit checked before the call is queued.
    #[test]
    fn as_player_queues_the_disguised_line_within_the_packet_limit() {
        state(|s| s.snapshot.server = Server::Dedicated);
        assert!(chat::as_player(0x1234, "Ready"));
        assert!(!chat::as_player(0x1234, &"x".repeat(32768)));
        assert!(!chat::as_player(0x1234, &"\u{1F600}".repeat(16384)));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![__host::Output::ServerChatAs(0x1234, "Ready".into())]
        );
    }

    /// A server half shows one bar and removes it again, with the packet's
    /// title and progress limits checked before anything is queued.
    #[test]
    fn set_boss_bar_queues_the_bar_and_its_removal() {
        state(|s| s.snapshot.server = Server::Dedicated);
        let bar = net::BossBarSettings {
            title: "Warden".into(),
            progress: 0.5,
            color: "green".into(),
            overlay: "notched_10".into(),
            darken: true,
            music: false,
            fog: false,
        };
        assert!(net::set_boss_bar(0x1234, 0x55, Some(bar.clone())));
        let bad = net::BossBarSettings {
            title: "x".repeat(32768),
            ..bar.clone()
        };
        assert!(!net::set_boss_bar(0x1234, 0x55, Some(bad)));
        let bad = net::BossBarSettings {
            progress: 2.0,
            ..bar.clone()
        };
        assert!(!net::set_boss_bar(0x1234, 0x55, Some(bad)));
        let bad = net::BossBarSettings {
            color: "cyan".into(),
            ..bar
        };
        assert!(!net::set_boss_bar(0x1234, 0x55, Some(bad)));
        assert!(net::set_boss_bar(0x1234, 0x55, None));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(out.len(), 2);
        assert_eq!(
            out[0],
            __host::Output::ServerBossBar(
                0x1234,
                0x55,
                Some(net::BossBarSettings {
                    title: "Warden".into(),
                    progress: 0.5,
                    color: "green".into(),
                    overlay: "notched_10".into(),
                    darken: true,
                    music: false,
                    fog: false,
                })
            )
        );
        assert_eq!(out[1], __host::Output::ServerBossBar(0x1234, 0x55, None));
    }

    /// The ping is the snapshot's, and none before the server samples it.
    #[test]
    fn latency_reads_the_snapshot() {
        state(|s| s.snapshot.latency = None);
        assert_eq!(game::latency(), None);
        state(|s| s.snapshot.latency = Some(42));
        assert_eq!(game::latency(), Some(42));
    }

    /// The tab list header and footer read the snapshot the game filled, and
    /// stay empty when the server set none.
    #[test]
    fn tab_header_and_footer_read_the_snapshot() {
        assert_eq!(net::tab_header(), "");
        assert_eq!(net::tab_footer(), "");
        state(|s| {
            s.snapshot.tab_header = "Welcome to the server".into();
            s.snapshot.tab_footer = "24 players online".into();
        });
        assert_eq!(net::tab_header(), "Welcome to the server");
        assert_eq!(net::tab_footer(), "24 players online");
    }

    /// The server brand reads the snapshot, empty until the server sends it.
    #[test]
    fn server_brand_reads_the_snapshot() {
        assert_eq!(net::server_brand(), "");
        state(|s| s.snapshot.server_brand = "Paper".into());
        assert_eq!(net::server_brand(), "Paper");
    }

    /// The clipboard queues a copy, and an empty copy is skipped; `get`
    /// reads the snapshot the game filled.
    #[test]
    fn clipboard_set_queues_and_get_reads_the_snapshot() {
        assert_eq!(clipboard::get(), "");
        clipboard::set("");
        assert!(state(|s| s.out.is_empty()));
        clipboard::set("/tp 0 64 0");
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![__host::Output::Clipboard {
                text: "/tp 0 64 0".into()
            }]
        );
        state(|s| s.snapshot.clipboard = "copied".into());
        assert_eq!(clipboard::get(), "copied");
    }

    /// An empty target is not a name anyone has.
    #[test]
    fn an_empty_target_is_refused() {
        state(|s| s.snapshot.server = Server::Integrated);
        assert!(!chat::tell(Some(""), "hi"));
        assert!(state(|s| s.out.is_empty()));
    }

    #[test]
    fn intercept_queues_the_chosen_action() {
        state(|s| s.out.clear());
        chat::intercept(chat::Action::Cancel);
        chat::intercept(chat::Action::Replace("/warp home".into()));
        chat::intercept(chat::Action::Send);
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![
                __host::Output::ChatAct {
                    action: chat::Action::Cancel
                },
                __host::Output::ChatAct {
                    action: chat::Action::Replace("/warp home".into())
                },
                __host::Output::ChatAct {
                    action: chat::Action::Send
                },
            ]
        );
    }

    /// `PlayerChat` reaches only a mod that opted in; its `ChatAct` answer
    /// crosses as an appended `Output` without shifting the earlier tags.
    #[test]
    fn player_chat_is_an_appended_call_and_output() {
        let call = super::wire::Call::PlayerChat("hello".into());
        let bytes = postcard::to_allocvec(&call).unwrap();
        assert!(matches!(
            postcard::from_bytes::<super::wire::Call>(&bytes).unwrap(),
            super::wire::Call::PlayerChat(t) if t == "hello"
        ));
        state(|s| s.out.clear());
        chat::intercept(chat::Action::Cancel);
        let out = state(|s| std::mem::take(&mut s.out));
        assert!(matches!(
            &out[..],
            [__host::Output::ChatAct {
                action: chat::Action::Cancel
            }]
        ));
    }

    /// A mod hears a server plugin message only when it opts in: the trait
    /// default leaves a mod that never overrides it costing the game nothing.
    #[test]
    fn plugin_messages_are_opt_in() {
        struct Quiet;
        impl super::Mod for Quiet {
            fn init() -> Result<(Self, super::Registration), String> {
                Ok((Quiet, super::Registration::new()))
            }
        }
        assert!(!<Quiet as super::Mod>::wants_plugin_messages());
        assert!(!<Quiet as super::Mod>::wants_server_plugin_messages());
        assert!(!<Quiet as super::Mod>::wants_server_player_events());
        let boxed: Box<Quiet> = Box::new(Quiet);
        let _ = boxed;
    }

    /// `PluginMessage` carries the channel and the server's bytes through the
    /// wire, appended after `PlayerChat` so the earlier variants' numbers hold.
    #[test]
    fn plugin_message_is_an_appended_call() {
        let call = super::wire::Call::PluginMessage {
            channel: "bungee:main".into(),
            data: vec![1, 2, 3],
        };
        let bytes = postcard::to_allocvec(&call).unwrap();
        assert!(matches!(
            postcard::from_bytes::<super::wire::Call>(&bytes).unwrap(),
            super::wire::Call::PluginMessage { channel, data }
                if channel == "bungee:main" && data == vec![1, 2, 3]
        ));
        // `Sync` keeps tag 5 and `PlayerChat` 6: the appended `PluginMessage`
        // takes 7, so the earlier variants' numbers hold.
        let sync = postcard::to_allocvec(&super::wire::Call::Sync).unwrap();
        assert_eq!(sync[0], 5);
        let chat = postcard::to_allocvec(&super::wire::Call::PlayerChat("x".into())).unwrap();
        assert_eq!(chat[0], 6);
        assert_eq!(bytes[0], 7);
    }

    /// `ServerPluginMessage` carries the player and the client's bytes through
    /// the wire, appended after `IncomingChat` so earlier tags hold.
    #[test]
    fn server_plugin_message_is_an_appended_call() {
        let call = super::wire::Call::ServerPluginMessage {
            player: 42,
            channel: "voicechat:secret".into(),
            data: vec![7, 9],
        };
        let bytes = postcard::to_allocvec(&call).unwrap();
        assert!(matches!(
            postcard::from_bytes::<super::wire::Call>(&bytes).unwrap(),
            super::wire::Call::ServerPluginMessage { player, channel, data }
                if player == 42 && channel == "voicechat:secret" && data == vec![7, 9]
        ));
        // `IncomingChat` keeps tag 10: the appended call takes 11.
        let incoming = postcard::to_allocvec(&super::wire::Call::IncomingChat("x".into())).unwrap();
        assert_eq!(incoming[0], 10);
        assert_eq!(bytes[0], 11);
    }

    /// Join and leave calls carry the player's UUID and plain name, appended
    /// after `ServerPluginMessage` so an older mod never decodes one.
    #[test]
    fn server_player_events_are_appended_calls() {
        let player = 0x0011_2233_4455_6677_8899_aabb_ccdd_eeff;
        let joined = super::wire::Call::ServerPlayerJoined {
            player,
            name: "Bob".into(),
        };
        let left = super::wire::Call::ServerPlayerLeft {
            player,
            name: "Bob".into(),
        };
        let joined_bytes = postcard::to_allocvec(&joined).unwrap();
        let left_bytes = postcard::to_allocvec(&left).unwrap();
        assert!(matches!(
            postcard::from_bytes::<super::wire::Call>(&joined_bytes).unwrap(),
            super::wire::Call::ServerPlayerJoined { player: p, name } if p == player && name == "Bob"
        ));
        assert!(matches!(
            postcard::from_bytes::<super::wire::Call>(&left_bytes).unwrap(),
            super::wire::Call::ServerPlayerLeft { player: p, name } if p == player && name == "Bob"
        ));
        let plugin = postcard::to_allocvec(&super::wire::Call::ServerPluginMessage {
            player,
            channel: "a:b".into(),
            data: vec![1],
        })
        .unwrap();
        assert_eq!(plugin[0], 11);
        assert_eq!(joined_bytes[0], 12);
        assert_eq!(left_bytes[0], 13);
    }

    /// `ChatInfo` carries the line's system/overlay/sender/chat-type fields
    /// through the wire, appended after `PluginMessage` so the earlier
    /// variants keep their numbers.
    #[test]
    fn chat_info_is_an_appended_call_with_the_extra_fields() {
        let line = chat::ChatLine {
            text: "<Bob> hi".into(),
            system: false,
            overlay: false,
            sender: "123e4567-e89b-12d3-a456-426614174000".into(),
            chat_type: "minecraft:chat".into(),
        };
        let call = super::wire::Call::ChatInfo(line.clone());
        let bytes = postcard::to_allocvec(&call).unwrap();
        assert!(matches!(
            postcard::from_bytes::<super::wire::Call>(&bytes).unwrap(),
            super::wire::Call::ChatInfo(got) if got == line
        ));
        // `PluginMessage` keeps tag 7: the appended `ChatInfo` takes 8.
        let plugin = postcard::to_allocvec(&super::wire::Call::PluginMessage {
            channel: "x:y".into(),
            data: vec![],
        })
        .unwrap();
        assert_eq!(plugin[0], 7);
        assert_eq!(bytes[0], 8);
    }

    /// The chat-info hook is opt-in: a mod that never overrides it neither
    /// asks for the call nor costs the game anything extra.
    #[test]
    fn chat_info_is_opt_in() {
        struct Quiet;
        impl super::Mod for Quiet {
            fn init() -> Result<(Self, super::Registration), String> {
                Ok((Quiet, super::Registration::new()))
            }
        }
        assert!(!<Quiet as super::Mod>::wants_chat_info());
    }

    /// `Disconnect` carries the reason through the wire, appended after
    /// `ChatInfo` so the earlier variants keep their numbers.
    #[test]
    fn disconnect_is_an_appended_call() {
        let call = super::wire::Call::Disconnect("Server is restarting".into());
        let bytes = postcard::to_allocvec(&call).unwrap();
        assert!(matches!(
            postcard::from_bytes::<super::wire::Call>(&bytes).unwrap(),
            super::wire::Call::Disconnect(reason) if reason == "Server is restarting"
        ));
        // `ChatInfo` keeps tag 8: the appended `Disconnect` takes 9.
        let info = postcard::to_allocvec(&super::wire::Call::ChatInfo(chat::ChatLine {
            text: String::new(),
            system: false,
            overlay: false,
            sender: String::new(),
            chat_type: String::new(),
        }))
        .unwrap();
        assert_eq!(info[0], 8);
        assert_eq!(bytes[0], 9);
    }

    /// The disconnect hook is opt-in: a mod that never overrides it is not
    /// offered the call.
    #[test]
    fn disconnect_is_opt_in() {
        struct Quiet;
        impl super::Mod for Quiet {
            fn init() -> Result<(Self, super::Registration), String> {
                Ok((Quiet, super::Registration::new()))
            }
        }
        assert!(!<Quiet as super::Mod>::wants_disconnect());
    }

    /// `IncomingChat` carries the shown line through the wire, appended after
    /// `Disconnect` so the earlier variants keep their numbers.
    #[test]
    fn incoming_chat_is_an_appended_call() {
        let call = super::wire::Call::IncomingChat("<Bob> hi".into());
        let bytes = postcard::to_allocvec(&call).unwrap();
        assert!(matches!(
            postcard::from_bytes::<super::wire::Call>(&bytes).unwrap(),
            super::wire::Call::IncomingChat(t) if t == "<Bob> hi"
        ));
        // `Disconnect` keeps tag 9: the appended `IncomingChat` takes 10.
        let disconnect =
            postcard::to_allocvec(&super::wire::Call::Disconnect(String::new())).unwrap();
        assert_eq!(disconnect[0], 9);
        assert_eq!(bytes[0], 10);
    }

    /// The incoming-chat hook is opt-in: a mod that never overrides it neither
    /// asks for the call nor costs the game anything extra.
    #[test]
    fn incoming_chat_is_opt_in() {
        struct Quiet;
        impl super::Mod for Quiet {
            fn init() -> Result<(Self, super::Registration), String> {
                Ok((Quiet, super::Registration::new()))
            }
        }
        assert!(!<Quiet as super::Mod>::wants_incoming_chat());
    }

    #[test]
    fn arm_part_pose_sanitizes_and_rejects_bad_names() {
        super::render::arm_part_pose(
            super::render::Hand::Main,
            "right_arm",
            [
                f32::NAN,
                1.0,
                2.0,
                f32::INFINITY,
                4.0,
                5.0,
                0.0,
                -1.0,
                f32::NAN,
            ],
        );
        super::render::arm_part_pose(super::render::Hand::Off, "", [0.0; 9]);
        super::render::arm_part_pose(
            super::render::Hand::Off,
            &"x".repeat(super::__host::LAYER_NAME_MAX + 1),
            [0.0; 9],
        );
        super::__host::with(|s| {
            assert_eq!(
                s.out,
                [super::__host::Output::ArmPartPose {
                    hand: super::render::Hand::Main,
                    part: "right_arm".into(),
                    pose: [0.0, 1.0, 2.0, 0.0, 4.0, 5.0, 1.0, 1.0, 1.0],
                }]
            );
        });
    }

    #[test]
    fn item_part_pose_sanitizes_and_bounds_the_layer() {
        super::__host::with(|s| s.out.clear());
        render::item_part_pose(
            render::Hand::Main,
            2,
            [
                f32::NAN,
                1.0,
                2.0,
                f32::INFINITY,
                4.0,
                5.0,
                0.0,
                -1.0,
                f32::NAN,
            ],
        );
        render::item_part_pose(render::Hand::Off, 32, [0.0; 9]);
        super::__host::with(|s| {
            assert_eq!(
                s.out,
                [super::__host::Output::ItemPartPose(
                    render::Hand::Main,
                    2,
                    [0.0, 1.0, 2.0, 0.0, 4.0, 5.0, 1.0, 1.0, 1.0],
                )]
            );
        });
    }

    #[test]
    fn item_glint_keeps_each_hands_choice() {
        super::__host::with(|s| s.out.clear());
        render::item_glint(render::Hand::Main, Some(true));
        render::item_glint(render::Hand::Off, Some(false));
        render::item_glint(render::Hand::Main, None);
        super::__host::with(|s| {
            assert_eq!(
                s.out,
                [
                    super::__host::Output::ItemGlint(render::Hand::Main, Some(true)),
                    super::__host::Output::ItemGlint(render::Hand::Off, Some(false)),
                    super::__host::Output::ItemGlint(render::Hand::Main, None),
                ]
            );
        });
    }

    #[test]
    fn item_tint_keeps_each_hands_choice() {
        super::__host::with(|s| s.out.clear());
        render::item_tint(render::Hand::Main, Some(0x80FF_0080));
        render::item_tint(render::Hand::Off, None);
        render::item_tint(render::Hand::Main, None);
        super::__host::with(|s| {
            assert_eq!(
                s.out,
                [
                    super::__host::Output::ItemTint(render::Hand::Main, Some(0x80FF_0080)),
                    super::__host::Output::ItemTint(render::Hand::Off, None),
                    super::__host::Output::ItemTint(render::Hand::Main, None),
                ]
            );
        });
    }

    #[test]
    fn entity_part_pose_sanitizes_and_rejects_bad_names() {
        super::render::entity_part_pose(
            42,
            "right_arm",
            [
                1.0,
                f32::NAN,
                2.0,
                3.0,
                f32::INFINITY,
                5.0,
                0.0,
                -2.0,
                f32::NAN,
            ],
        );
        super::render::entity_part_pose(42, "", [0.0; 9]);
        super::render::entity_part_pose(
            42,
            &"x".repeat(super::__host::LAYER_NAME_MAX + 1),
            [0.0; 9],
        );
        super::__host::with(|s| {
            assert_eq!(
                s.out,
                [super::__host::Output::EntityPartPose {
                    entity_id: 42,
                    part: "right_arm".into(),
                    pose: [1.0, 0.0, 2.0, 3.0, 0.0, 5.0, 1.0, 1.0, 1.0],
                }]
            );
        });
    }

    /// `net::channels()` reads the host lookup (kind 28): a mod's `frame`
    /// sees exactly the channels the game answers with, and an empty answer
    /// (no server registered any) reads as an empty list.
    #[test]
    fn net_channels_reach_the_mod_through_the_host_lookup() {
        use std::cell::RefCell;

        thread_local! {
            static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
            static ANSWER: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        }

        extern "C" fn lookup(
            _ctx: *mut std::ffi::c_void,
            kind: u32,
            _req: *const u8,
            _len: usize,
            reply: super::wire::ReplyFn,
            reply_ctx: *mut std::ffi::c_void,
        ) {
            let out = if kind == super::wire::CHANNELS_READ {
                postcard::to_allocvec(&ANSWER.with(|a| a.borrow().clone())).unwrap_or_default()
            } else {
                Vec::new()
            };
            reply(reply_ctx, out.as_ptr(), out.len());
        }
        fn init() -> Result<super::Registration, String> {
            Ok(super::Registration::new())
        }
        fn noop_u64(_: u64) {}
        fn noop_f32(_: f32) {}
        fn noop_command(_: &str, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn noop_str(_: &str) {}
        fn noop_plugin(_: &str, _: &[u8]) {}
        fn noop_chat_info(_: super::chat::ChatLine) {}
        fn frame(_: f32) {
            SEEN.with(|s| *s.borrow_mut() = super::net::channels());
        }
        let exports = super::__host::Exports {
            init,
            tick: noop_u64,
            frame,
            command: noop_command,
            chat: noop_str,
            player_chat: noop_str,
            plugin_message: noop_plugin,
            chat_info: noop_chat_info,
            disconnect: noop_str,
            server_plugin_message: |_, _, _| {},
            incoming_chat: noop_str,
            server_player_joined: |_, _| {},
            server_player_left: |_, _| {},
        };

        let run_once = || {
            let req = postcard::to_allocvec(&super::wire::Request {
                call: super::wire::Call::Frame(0.0),
                input: super::wire::Input::default(),
            })
            .unwrap();
            let mut out: Vec<u8> = Vec::new();
            extern "C" fn take(ctx: *mut std::ffi::c_void, bytes: *const u8, len: usize) {
                // SAFETY: `ctx` is the caller's Vec, `bytes` live for the call.
                unsafe {
                    (*ctx.cast::<Vec<u8>>())
                        .extend_from_slice(std::slice::from_raw_parts(bytes, len));
                }
            }
            let call = super::wire::SdkCall {
                version: super::wire::VERSION,
                req: req.as_ptr(),
                len: req.len(),
                reply: take,
                reply_ctx: (&raw mut out).cast(),
                atlas: lookup,
                atlas_ctx: std::ptr::null_mut(),
                atlas_version: 0,
            };
            super::wire::serve(&exports, &call);
        };

        ANSWER.with(|a| *a.borrow_mut() = vec!["fabric:registry/sync".into(), "voxy:info".into()]);
        run_once();
        SEEN.with(|s| assert_eq!(*s.borrow(), ["fabric:registry/sync", "voxy:info"]));

        ANSWER.with(|a| a.borrow_mut().clear());
        run_once();
        SEEN.with(|s| assert!(s.borrow().is_empty()));
    }

    /// `net::entities()` reads the host lookup (kind 29): a mod's `frame`
    /// sees exactly the entities the game answers with (id, type, position),
    /// and an empty answer (no server, no tracked entities) reads as empty.
    #[test]
    fn net_entities_reach_the_mod_through_the_host_lookup() {
        use std::cell::RefCell;

        thread_local! {
            static SEEN: RefCell<Vec<super::net::Entity>> = const { RefCell::new(Vec::new()) };
            static ANSWER: RefCell<Vec<super::net::Entity>> = const { RefCell::new(Vec::new()) };
        }

        extern "C" fn lookup(
            _ctx: *mut std::ffi::c_void,
            kind: u32,
            _req: *const u8,
            _len: usize,
            reply: super::wire::ReplyFn,
            reply_ctx: *mut std::ffi::c_void,
        ) {
            let out = if kind == super::net::ENTITIES_WITH_NAME_READ {
                postcard::to_allocvec(&ANSWER.with(|a| a.borrow().clone())).unwrap_or_default()
            } else {
                Vec::new()
            };
            reply(reply_ctx, out.as_ptr(), out.len());
        }
        fn init() -> Result<super::Registration, String> {
            Ok(super::Registration::new())
        }
        fn noop_u64(_: u64) {}
        fn noop_f32(_: f32) {}
        fn noop_command(_: &str, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn noop_str(_: &str) {}
        fn noop_plugin(_: &str, _: &[u8]) {}
        fn noop_chat_info(_: super::chat::ChatLine) {}
        fn frame(_: f32) {
            SEEN.with(|s| *s.borrow_mut() = super::net::entities());
        }
        let exports = super::__host::Exports {
            init,
            tick: noop_u64,
            frame,
            command: noop_command,
            chat: noop_str,
            player_chat: noop_str,
            plugin_message: noop_plugin,
            chat_info: noop_chat_info,
            disconnect: noop_str,
            server_plugin_message: |_, _, _| {},
            incoming_chat: noop_str,
            server_player_joined: |_, _| {},
            server_player_left: |_, _| {},
        };

        let run_once = || {
            let req = postcard::to_allocvec(&super::wire::Request {
                call: super::wire::Call::Frame(0.0),
                input: super::wire::Input::default(),
            })
            .unwrap();
            let mut out: Vec<u8> = Vec::new();
            extern "C" fn take(ctx: *mut std::ffi::c_void, bytes: *const u8, len: usize) {
                // SAFETY: `ctx` is the caller's Vec, `bytes` live for the call.
                unsafe {
                    (*ctx.cast::<Vec<u8>>())
                        .extend_from_slice(std::slice::from_raw_parts(bytes, len));
                }
            }
            let call = super::wire::SdkCall {
                version: super::wire::VERSION,
                req: req.as_ptr(),
                len: req.len(),
                reply: take,
                reply_ctx: (&raw mut out).cast(),
                atlas: lookup,
                atlas_ctx: std::ptr::null_mut(),
                atlas_version: 0,
            };
            super::wire::serve(&exports, &call);
        };

        ANSWER.with(|a| {
            *a.borrow_mut() = vec![
                super::net::Entity {
                    id: 12,
                    kind: "minecraft:zombie".into(),
                    position: [10.5, 64.0, -3.25],
                    name: Some("Biter".into()),
                },
                super::net::Entity {
                    id: 44,
                    kind: "minecraft:item".into(),
                    position: [0.0, 70.0, 0.0],
                    name: None,
                },
            ]
        });
        run_once();
        SEEN.with(|s| {
            let got = s.borrow();
            assert_eq!(got.len(), 2);
            assert_eq!(got[0].id, 12);
            assert_eq!(got[0].kind, "minecraft:zombie");
            assert_eq!(got[0].position, [10.5, 64.0, -3.25]);
            assert_eq!(got[0].name.as_deref(), Some("Biter"));
            assert_eq!(got[1].id, 44);
            assert_eq!(got[1].name, None);
        });

        ANSWER.with(|a| a.borrow_mut().clear());
        run_once();
        SEEN.with(|s| assert!(s.borrow().is_empty()));
    }

    /// `net::server_chat()` reads the host lookup (kind 41): a server half
    /// sees exactly the lines the host kept from players' chat, and an empty
    /// answer (a client window, an old host or a quiet server) reads as empty.
    #[test]
    fn server_chat_lines_reach_the_mod_through_the_host_lookup() {
        use std::cell::RefCell;

        thread_local! {
            static SEEN: RefCell<Vec<super::net::ServerChatLine>> = const { RefCell::new(Vec::new()) };
            static ANSWER: RefCell<Vec<super::net::ServerChatLine>> = const { RefCell::new(Vec::new()) };
        }

        extern "C" fn lookup(
            _ctx: *mut std::ffi::c_void,
            kind: u32,
            _req: *const u8,
            _len: usize,
            reply: super::wire::ReplyFn,
            reply_ctx: *mut std::ffi::c_void,
        ) {
            let out = if kind == super::net::SERVER_CHAT_READ {
                postcard::to_allocvec(&ANSWER.with(|a| a.borrow().clone())).unwrap_or_default()
            } else {
                Vec::new()
            };
            reply(reply_ctx, out.as_ptr(), out.len());
        }
        fn init() -> Result<super::Registration, String> {
            Ok(super::Registration::new())
        }
        fn noop_u64(_: u64) {}
        fn noop_f32(_: f32) {}
        fn noop_command(_: &str, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn noop_str(_: &str) {}
        fn noop_plugin(_: &str, _: &[u8]) {}
        fn noop_chat_info(_: super::chat::ChatLine) {}
        fn frame(_: f32) {
            SEEN.with(|s| *s.borrow_mut() = super::net::server_chat());
        }
        let exports = super::__host::Exports {
            init,
            tick: noop_u64,
            frame,
            command: noop_command,
            chat: noop_str,
            player_chat: noop_str,
            plugin_message: noop_plugin,
            chat_info: noop_chat_info,
            disconnect: noop_str,
            server_plugin_message: |_, _, _| {},
            incoming_chat: noop_str,
            server_player_joined: |_, _| {},
            server_player_left: |_, _| {},
        };

        let run_once = || {
            let req = postcard::to_allocvec(&super::wire::Request {
                call: super::wire::Call::Frame(0.0),
                input: super::wire::Input::default(),
            })
            .unwrap();
            let mut out: Vec<u8> = Vec::new();
            extern "C" fn take(ctx: *mut std::ffi::c_void, bytes: *const u8, len: usize) {
                // SAFETY: `ctx` is the caller's Vec, `bytes` live for the call.
                unsafe {
                    (*ctx.cast::<Vec<u8>>())
                        .extend_from_slice(std::slice::from_raw_parts(bytes, len));
                }
            }
            let call = super::wire::SdkCall {
                version: super::wire::VERSION,
                req: req.as_ptr(),
                len: req.len(),
                reply: take,
                reply_ctx: (&raw mut out).cast(),
                atlas: lookup,
                atlas_ctx: std::ptr::null_mut(),
                atlas_version: 0,
            };
            super::wire::serve(&exports, &call);
        };

        ANSWER.with(|a| {
            *a.borrow_mut() = vec![
                super::net::ServerChatLine {
                    uuid: 7,
                    name: "Alice".into(),
                    permission: 4,
                    text: "hello".into(),
                },
                super::net::ServerChatLine {
                    uuid: 8,
                    name: "Bob".into(),
                    permission: 0,
                    text: "world".into(),
                },
            ]
        });
        run_once();
        SEEN.with(|s| {
            let got = s.borrow();
            assert_eq!(got.len(), 2);
            assert_eq!(got[0].uuid, 7);
            assert_eq!(got[0].name, "Alice");
            assert_eq!(got[0].permission, 4);
            assert_eq!(got[0].text, "hello");
            assert_eq!(got[1].text, "world");
        });

        ANSWER.with(|a| a.borrow_mut().clear());
        run_once();
        SEEN.with(|s| assert!(s.borrow().is_empty()));
    }

    #[test]
    fn the_pass_after_the_hud_limits_its_inputs_and_clears() {
        __host::with(|s| {
            s.hud_post_source = None;
            s.hud_post_params = None;
            s.hud_post_data = None;
        });
        render::set_hud_post(&"x".repeat(__host::POST_SOURCE + 1));
        render::set_hud_post_data(&vec![7; __host::POST_DATA_WORDS + 1]);
        render::set_hud_post_params(&[f32::NAN, f32::INFINITY, 1.5]);
        let (source, params, data) = __host::with(|s| {
            (
                s.hud_post_source.as_ref().map(|(src, _)| src.to_string()),
                s.hud_post_params,
                s.hud_post_data.as_ref().map(|(d, v)| (d.to_vec(), *v)),
            )
        });
        assert!(source.is_none() && data.is_none());
        assert_eq!(params.unwrap()[..3], [0.0, 0.0, 1.5]);

        render::set_hud_post("fn tint() {}");
        render::set_hud_post_data(&[3, 5]);
        let first = __host::with(|s| s.hud_post_data.as_ref().unwrap().1);
        assert_eq!(first, 1);
        render::set_hud_post_data(&[3, 5]);
        assert_eq!(__host::with(|s| s.hud_post_data.as_ref().unwrap().1), first);
        render::set_hud_post_data(&[5, 3]);
        assert_eq!(
            __host::with(|s| s.hud_post_data.as_ref().unwrap().1),
            first + 1
        );

        render::clear_hud_post();
        __host::with(|s| {
            assert!(s.hud_post_source.is_none());
            assert!(s.hud_post_params.is_none());
            assert!(s.hud_post_data.is_none());
        });
    }

    #[test]
    fn the_pass_before_the_world_limits_its_inputs_and_clears() {
        render::set_world_pre(&"x".repeat(__host::POST_SOURCE + 1));
        render::set_world_pre_data(&vec![7; __host::POST_DATA_WORDS + 1]);
        render::set_world_pre_params(&[f32::NAN, f32::INFINITY, 1.5]);
        let (source, params, data) = __host::with(|s| {
            (
                s.world_pre_source.as_ref().map(|(src, _)| src.to_string()),
                s.world_pre_params,
                s.world_pre_data.as_ref().map(|(d, v)| (d.to_vec(), *v)),
            )
        });
        assert!(source.is_none() && data.is_none());
        assert_eq!(params.unwrap()[..3], [0.0, 0.0, 1.5]);

        render::set_world_pre("fn tint() {}");
        render::set_world_pre_data(&[3, 5]);
        let first = __host::with(|s| s.world_pre_data.as_ref().unwrap().1);
        assert_eq!(first, 1);
        render::set_world_pre_data(&[3, 5]);
        assert_eq!(
            __host::with(|s| s.world_pre_data.as_ref().unwrap().1),
            first
        );
        render::set_world_pre_data(&[5, 3]);
        assert_eq!(
            __host::with(|s| s.world_pre_data.as_ref().unwrap().1),
            first + 1
        );

        render::clear_world_pre();
        __host::with(|s| {
            assert!(s.world_pre_source.is_none());
            assert!(s.world_pre_params.is_none());
            assert!(s.world_pre_data.is_none());
        });
    }
}
