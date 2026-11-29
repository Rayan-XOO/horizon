use crate::{hud, ui};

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
        edit: crate::world::BlockEdit,
    },
    Surface {
        tag: u32,
        columns: Vec<(i32, i32)>,
        heightmap: crate::world::Heightmap,
    },
    Columns {
        tag: u32,
        columns: Vec<(i32, i32)>,
        heightmap: crate::world::Heightmap,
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
        hand: crate::render::Hand,
        pose: [f32; 7],
    },
    /// `render.item_pose`: added pose for the item in one hand, on top of the hand's pose.
    ItemPose {
        hand: crate::render::Hand,
        pose: [f32; 7],
    },
    /// WGSL pass after the hand: `clear` takes it away, `None` keeps the game's.
    HandPost {
        hash: u64,
        source: Option<String>,
        params: Option<[f32; crate::__host::POST_PARAMS]>,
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
    Camera(crate::camera::Change),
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
        hand: crate::render::Hand,
        visible: bool,
    },
    /// `chat.intercept`: send the typed line, cancel it, or send `text`.
    ChatAct {
        action: crate::chat::Action,
    },
    /// `render.arm_pose`: added pose for one first-person arm, on top of the hand's pose.
    ArmPose {
        hand: crate::render::Hand,
        pose: [f32; 7],
    },
    /// `render.set_hud_pre`: the pass just before the HUD, published every frame.
    HudPre {
        hash: u64,
        source: Option<String>,
        params: Option<[f32; crate::__host::POST_PARAMS]>,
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
        hand: crate::render::Hand,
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
        params: Option<[f32; crate::__host::POST_PARAMS]>,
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
    ItemPartPose(crate::render::Hand, u32, [f32; 9]),
    /// `render.item_glint`: show or hide the held item's glint this frame.
    ItemGlint(crate::render::Hand, Option<bool>),
    /// `render.set_translucent`: the pass after translucent terrain, published every frame.
    Translucent {
        hash: u64,
        source: Option<String>,
        params: Option<[f32; crate::__host::POST_PARAMS]>,
        data_version: u64,
        data: Option<Vec<u32>>,
        no_data: bool,
        clear: bool,
    },
    /// `render.set_world_pre`: the pass before the world, published every frame.
    WorldPre {
        hash: u64,
        source: Option<String>,
        params: Option<[f32; crate::__host::POST_PARAMS]>,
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
        shape: crate::render::WorldShape,
        through_walls: bool,
    },
    /// `render.item_visible`: whether one held item is drawn this frame.
    ItemVisible(crate::render::Hand, bool),
    /// `render.arm_visible`: whether one first-person arm is drawn this frame.
    ArmVisible(crate::render::Hand, bool),
    /// `render.hand_layer`: one extra first-person arm layer this frame.
    HandLayer {
        hand: crate::render::Hand,
        model: String,
        texture: String,
        color: Option<u32>,
        full_bright: bool,
    },
    ItemTint(crate::render::Hand, Option<u32>),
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
    ServerAction(u128, crate::net::ServerAction, String),
    UseAnimation(crate::render::Hand, Option<crate::render::UseAnimation>),
    /// `chat::open`: the chat screen with `text` already typed in.
    OpenChat {
        text: String,
    },
    /// `render.held_item_model`: an item id to draw instead of the held stack's model.
    HeldItemModel(crate::render::Hand, Option<String>),
    /// `render.held_item_layer`: one extra held item model layer this frame.
    HeldItemLayer {
        hand: crate::render::Hand,
        item: String,
        color: Option<u32>,
        full_bright: bool,
    },
    /// `render.swing_progress`: one first-person swing progress override this frame.
    SwingProgress(crate::render::Hand, Option<f32>),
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
    EquipProgress(crate::render::Hand, Option<f32>),
    /// `net.set_tab_player_visible`: one viewer's tab list hides or shows a player.
    ServerTabPlayerVisible(u128, u128, bool),
    /// `render.held_item_layer_pose`: pose for one extra held item layer this frame.
    HeldItemLayerPose(crate::render::Hand, u32, crate::render::Pose),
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
    ServerBossBar(u128, u128, Option<crate::net::BossBarSettings>),
    /// `render.particle_visible`: one namespaced particle id hidden or shown this frame.
    ParticleVisible(String, bool),
    /// `net.send_block_change`: one block sent to one viewer's client only.
    ServerBlockChange(u128, [i32; 3], String),
    /// `net.send_block_state`: one block in a chosen state sent to one
    /// viewer's client only.
    ServerBlockState(u128, [i32; 3], String, Vec<(String, String)>),
}
