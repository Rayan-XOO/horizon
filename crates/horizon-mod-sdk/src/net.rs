//! The tab list as the overlay draws it, re-exported as `net::{TabRow, ScoreCell, tab_rows}`.
use crate::{__host, wire};
use serde::{Deserialize, Serialize};

/// Vanilla's `ServerboundCustomPayloadPacket.MAX_PAYLOAD_SIZE`: the most a
/// window can put in one plugin channel packet to a server.
pub const SERVERBOUND_PAYLOAD_SIZE: usize = 32_767;

/// The channel and payload rules of a packet a window sends to the server,
/// used by `net::send_raw` and channel announcements. A bigger packet would
/// disconnect the player on a vanilla server, so it is refused here. The
/// clientbound answers of `net::send_to_player` keep the 1 MiB cap.
pub fn valid_serverbound_payload(channel: &str, data: &[u8]) -> bool {
    data.len() <= SERVERBOUND_PAYLOAD_SIZE && crate::net::valid_plugin_payload(channel, data)
}

/// Bytes of one `net::send` message, Horizon's `mod_net::MAX_DATA` limit.
pub const MOD_NET_DATA_SIZE: usize = 30_000;

/// The channel and size rules of a `net::send` message, checked again by the
/// host. Without this check the SDK reports success and the host then drops
/// a bad channel or an oversized payload.
pub fn valid_mod_net_message(channel: &str, data: &[u8]) -> bool {
    let Some((id, name)) = channel.split_once(':') else {
        return false;
    };
    let id_ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
    let name_ok = |b: u8| id_ok(b) || matches!(b, b'.' | b'/' | b'-');
    data.len() <= MOD_NET_DATA_SIZE
        && (1..=64).contains(&id.len())
        && (1..=64).contains(&name.len())
        && !matches!(id, "minecraft" | "horizon")
        && id.bytes().all(id_ok)
        && name.bytes().all(name_ok)
}

/// One row of a tab list as the overlay draws it, with the score column
/// and the ping icon: what a HUD mod needs to redraw the list itself when
/// it hides the vanilla one with `hud::hide_layer(VanillaLayer::TabList)`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TabRow {
    /// The player this row is drawn for (`net::tab_players` order).
    pub uuid: u128,
    /// The name the list draws, team prefix, suffix and colour as plain
    /// text (`PlayerTabOverlay.getNameForDisplay`), as in `TabPlayer`.
    pub drawn_name: String,
    /// Whether this row draws as a spectator's (its name drawn italic).
    pub spectator: bool,
    /// Milliseconds, negative when unknown.
    pub latency: i32,
    /// Whether the row's own ping icon is drawn (above zero latency).
    pub ping_icon: bool,
    /// The sprite of the row's ping icon (`icon/ping_5`, `icon/ping_unknown`,
    /// ...), the sprite `PlayerTabOverlay.renderPingIcon` draws.
    pub ping_sprite: String,
    /// Whether this row's head is drawn (`ClientPacketListener.onlineMode`).
    pub head: bool,
    /// The sprite of the drawn head (the skin's face), None when no head
    /// is drawn.
    pub face: Option<String>,
    /// Whether the head's hat layer is drawn (the profile's `show hat`).
    pub hat: bool,
    /// The score this row shows in the list objective, or `None` when no
    /// `list`-slot objective is drawn (as the overlay draws it).
    pub score: Option<ScoreCell>,
}

/// The score column of one tab list row (`PlayerTabOverlay`'s score
/// extractor): a formatted number or hearts.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ScoreCell {
    /// The formatted score as plain text, `None` for the hearts type
    /// (the overlay draws hearts there instead).
    pub text: Option<String>,
    /// The score itself, for the hearts type's count.
    pub value: i32,
}

/// The tab list exactly as the overlay draws it right now: the rows in
/// display order, the drawn name and ping of each, and the score column
/// (a `list`-slot objective), the same data the vanilla list draws.
/// Empty while the list is down and with no server behind the player.
/// Read in any callback.
pub fn tab_rows() -> Vec<TabRow> {
    wire::lookup(wire::TAB_ROWS_READ, &()).unwrap_or_default()
}

/// Whether the server's tab list (the player list `net::players` reads) is
/// up right now, the same test the HUD runs each frame
/// (`PlayerTabOverlay.setVisible`): the list key held, F1 not hiding the
/// HUD, and a single-player world with more than the local player (or a
/// `list`-slot sidebar). False on the title and with no world.
pub fn tab_list_visible() -> bool {
    __host::with(|s| s.snapshot.tab_list_visible)
}

/// The server's tab list header as plain text (the `SetTabListHeader`
/// packet, Bukkit's `setPlayerListHeaderFooter`), its formatting dropped
/// the way the tab list draws words. Empty when the server set none or
/// there is no server behind the player. Read in any callback.
pub fn tab_header() -> String {
    crate::__host::with(|s| s.snapshot.tab_header.clone())
}

/// The server's tab list footer as plain text, like [`tab_header`].
/// Empty when the server set none or there is no server behind the player.
pub fn tab_footer() -> String {
    crate::__host::with(|s| s.snapshot.tab_footer.clone())
}

/// The server's brand string (the client's brand channel packet, the
/// name server software reports: "vanilla", "Paper", a proxy's name),
/// as the server sent it. Empty with no server behind the player or
/// before its brand arrives. Read in any callback.
pub fn server_brand() -> String {
    crate::__host::with(|s| s.snapshot.server_brand.clone())
}

/// The address this player connected to (`Minecraft.getCurrentServer`,
/// its `ServerData.ip`): `host` or `host:port`, as the server list holds
/// it. Empty on the single-player world and when there is no server
/// behind the player. Read in any callback.
pub fn server_address() -> String {
    crate::wire::lookup(crate::wire::SERVER_ADDRESS_READ, &()).unwrap_or_default()
}

/// The host lookup that answers [`server_links`].
pub const SERVER_LINKS_READ: u32 = 35;

/// One link the server published on this connection (`ServerLinks` packet,
/// `connection.serverLinks()`): the pause menu's "Server Links..." list,
/// such as a bug report, support or community page.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ServerLink {
    /// The label the game shows for the link as plain text: the built-in
    /// name for a known type (`Bug Report`, `Community Guidelines`, ...)
    /// or the server's own custom label, formatting dropped.
    pub label: String,
    /// The link's type id among the ten built-in kinds (`ServerLinks.KnownLinkType`);
    /// `None` for a server's custom label.
    pub kind: Option<i32>,
    /// The `http`/`https` URL the link opens. Each link here already passed
    /// the game's own check (`Util.parseAndValidateUntrustedUri`), the same
    /// list the pause menu offers.
    pub url: String,
}

/// The links the server published on this connection, in the order it sent
/// them, the same ones the pause menu's "Server Links..." screen lists.
/// Empty with no server behind the player or when the server sent none.
/// Read in any callback.
pub fn server_links() -> Vec<ServerLink> {
    wire::lookup(SERVER_LINKS_READ, &()).unwrap_or_default()
}

/// The host lookup that answers [`entities`] with each entity's custom name.
pub const ENTITIES_WITH_NAME_READ: u32 = 36;

/// One tracked entity before the custom name, as the original host lookup
/// answers it. Three positional fields; a host that only knows
/// `ENTITIES_READ` gets `name: None` from [`entities`].
pub(crate) type EntityV1 = (i32, String, [f64; 3]);

/// One entity the server has told this client about and still tracks:
/// the entity a mob, item or another player is in the level, not the
/// drawing (no skin, no model). The local player is not in the list.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entity {
    /// The entity's network id in this level (`Entity.getId`), the id
    /// rendering and events use.
    pub id: i32,
    /// The entity's type in the registry, like `minecraft:zombie` or
    /// `minecraft:item`. It stays the id the server added the entity
    /// with, so a mod names the kind without reading the model.
    pub kind: String,
    /// The position the server last sent for the entity (x, y, z, block
    /// feet), still being interpolated by the client toward newer steps.
    /// Not the drawing position: that is smoothed each render frame.
    pub position: [f64; 3],
    /// The custom name the server set on the entity
    /// (`SetEntityData`, `Entity.getCustomName`) as plain text, the name
    /// a name tag, a pet or a server NPC carries over the packets; `None`
    /// until the server sets one, and again after it clears it. Read from
    /// a host that answers the named-entities lookup; the original lookup
    /// never carried it, so it is `None` there.
    pub name: Option<String>,
}

/// Where a chat line came from (`GuiMessageSource`): a player spoke, the
/// server or a vanilla feature posted a notice, or the client itself added
/// the line (its own commands and local edits), which a filter never hides.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatSource {
    /// A message or command from another player.
    Player,
    /// A server or game notice (`SystemChatPacket`, `/say`, a system line).
    Server,
    /// A line the client added itself (its own command feedback, local edits),
    /// always shown whatever the Chat option says.
    Client,
}

/// One line of the chat box as it shows now, top to bottom: the plain text
/// (a sender's name already in front, team prefix and colour dropped to
/// words) and where it came from.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ChatRow {
    /// The line as it shows, plain text.
    pub text: String,
    /// Where the line came from.
    pub source: ChatSource,
}

/// The host lookup that answers [`chat_rows`].
pub const CHAT_ROWS_READ: u32 = 37;

/// The lines the chat box shows right now, oldest first so the list reads
/// top to bottom the way the chat draws it, only the messages the Chat option
/// lets show (the `visibleMessagesFilter`): a mod that hides
/// `hud::VanillaLayer::Chat` reads these to draw the same lines back. At most
/// the newest 100 lines the game keeps. Empty while the chat layer is hidden
/// by the Chat option (visibility `Hidden`) or with no messages yet. Read in
/// any callback.
pub fn chat_rows() -> Vec<ChatRow> {
    wire::lookup(CHAT_ROWS_READ, &()).unwrap_or_default()
}

/// The host lookup that answers [`server_players`] from a server half.
pub const SERVER_PLAYERS_READ: u32 = 38;

/// One player connected to the server a mod's server half runs on, as the
/// server sees them (not the client's tab list, which [`players`] reads).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ServerPlayer {
    /// The player's UUID as 16 bytes in network order, the same value
    /// `Mod::server_plugin_message` receives and `send_to_player` takes.
    pub uuid: u128,
    /// The profile name the server has for the player.
    pub name: String,
    /// The connection's round-trip time in milliseconds, as the server
    /// measures it; 0 before the first keep-alive answer.
    pub latency: i32,
    /// Game mode id: 0 survival, 1 creative, 2 adventure, 3 spectator.
    pub game_mode: i32,
    /// The dimension id the player is in (`minecraft:overworld`, ...).
    pub dimension: String,
    /// The operator level, 0 to 4.
    pub permission: u8,
}

/// The players connected to the server right now, in the order the server
/// keeps them. A server half reads this to know who can receive a
/// `send_to_player` answer or a plugin message broadcast. Empty in a client
/// window and when no server is running. Read in any callback.
pub fn server_players() -> Vec<ServerPlayer> {
    wire::lookup(SERVER_PLAYERS_READ, &()).unwrap_or_default()
}

/// The host lookup that answers [`server_list_name`].
pub const SERVER_LIST_NAME_READ: u32 = 48;

/// The tab-list name of one connected player as the server sees it: the name
/// a server half set with [`set_list_name`], as plain text. None when that
/// player is offline or has no name set, in a client window, or on an old
/// host. Read in any callback.
pub fn server_list_name(player: u128) -> Option<String> {
    wire::lookup(SERVER_LIST_NAME_READ, &player).unwrap_or_default()
}

/// The host lookup that answers [`server_nickname`].
pub const SERVER_NICKNAME_READ: u32 = 49;

/// The nickname of one connected player as the server sees it: the name a
/// server half set with [`set_nickname`], as plain text. None when that player
/// is offline or has no nickname set, in a client window, or on an old host.
/// Read in any callback.
pub fn server_nickname(player: u128) -> Option<String> {
    wire::lookup(SERVER_NICKNAME_READ, &player).unwrap_or_default()
}

/// The host lookup that answers [`server_display_name`].
pub const SERVER_DISPLAY_NAME_READ: u32 = 50;

/// The chat display name of one connected player as the server sees it: the
/// name a server half set with [`set_display_name`], as plain text. None when
/// that player is offline or has no display name set, in a client window, or
/// on an old host. Read in any callback.
pub fn server_display_name(player: u128) -> Option<String> {
    wire::lookup(SERVER_DISPLAY_NAME_READ, &player).unwrap_or_default()
}

/// The host lookup that answers [`server_list_latency`].
pub const SERVER_LIST_LATENCY_READ: u32 = 53;

/// The ping a server half set for one connected player's tab row with
/// [`set_list_latency`], in milliseconds. None when that player is offline,
/// no override was set, the call comes from a player's window, or the host
/// does not answer this lookup. Read in any callback.
pub fn server_list_latency(player: u128) -> Option<i32> {
    wire::lookup(SERVER_LIST_LATENCY_READ, &player).unwrap_or_default()
}

/// The host lookup that answers [`server_list_order`].
pub const SERVER_LIST_ORDER_READ: u32 = 54;

/// The position a server half set for one connected player's tab row with
/// [`set_list_order`], the `UPDATE_LIST_ORDER` value. None when that player is
/// offline, no order was set, the call comes from a player's window, or the
/// host does not answer this lookup. Read in any callback.
pub fn server_list_order(player: u128) -> Option<i32> {
    wire::lookup(SERVER_LIST_ORDER_READ, &player).unwrap_or_default()
}

/// The live body state of one player connected to a server, as the server
/// holds it: `net::server_players` gives the row a tab list shows, this gives
/// what a health, hunger or experience HUD reads for another player
/// (`Player.getHealth`, `Player.getFoodLevel`, `Player.getLevel`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PlayerState {
    /// Health points in half-hearts, 20.0 at full from the default attribute,
    /// 0.0 once dead. The server's authoritative `health`.
    pub health: f32,
    /// The food level, 0 to 20 (`FoodData.getFoodLevel`).
    pub food: i32,
    /// The saturation level, in points (`FoodData.getSaturationLevel`).
    pub saturation: f32,
    /// The experience level (`Player.getLevel`, 0 by default).
    pub xp_level: i32,
    /// The progress to the next level, 0.0 to 1.0 (`getProgressToNextLevel`).
    pub xp_progress: f32,
    /// Sprinting (`Player.isSprinting`).
    pub sprinting: bool,
    /// Holding sneak (`Player.isShiftKeyDown`).
    pub sneaking: bool,
    /// Gliding with an elytra (`isFallFlying`).
    pub gliding: bool,
    /// Standing on the ground, as the last accepted move said.
    pub on_ground: bool,
    /// Using an item (`LivingEntity.isUsingItem`), for example eating or
    /// drinking.
    pub using_item: bool,
    /// Blocking with a shield (using one).
    pub blocking: bool,
}

/// The host lookup that answers [`server_player_state`].
pub const SERVER_PLAYER_STATE_READ: u32 = 55;

/// The live body state of one connected player on the server this mod's
/// server half runs on: health, food and saturation, experience, sprinting,
/// sneaking, gliding, standing on the ground, using an item and blocking.
/// None when that player is offline or not placed yet, the call comes from a
/// player's window, or the host does not answer this lookup. The fields match
/// the server's own copy, so a HUD need not guess them from the drawn world.
/// Read in any callback of a server half.
pub fn server_player_state(player: u128) -> Option<PlayerState> {
    wire::lookup(SERVER_PLAYER_STATE_READ, &player).unwrap_or_default()
}

/// The host lookup that answers [`player_skin`].
pub const PLAYER_SKIN_READ: u32 = 47;

/// The atlas sprite the client shows for one listed profile's head, for
/// example `entity/player/wide/steve`. It is the resolved skin when the
/// texture has arrived, or the vanilla default skin for that UUID until
/// then. Unlike [`tab_rows`], this works while the tab list is hidden, so
/// a mod can draw heads in its own list or HUD. Empty with no server behind
/// the player and on a host that does not answer this lookup. Read in any
/// callback.
pub fn player_skin(player: u128) -> String {
    wire::lookup(PLAYER_SKIN_READ, &player).unwrap_or_default()
}

/// Sets one connected player's tab-list name, the server half's side of
/// `Player.setPlayerListName` (Bukkit's `setPlayerListName`): the name the tab
/// list draws in place of their nickname or profile name, and `None` shows
/// that name again. Only the tab list changes; chat keeps the display name
/// set by other hooks. The game keeps the name until a mod sets it again or
/// the server stops, also when the player leaves and comes back. The `player`
/// is the UUID [`server_players`] and `server_plugin_message` carry. False in
/// a player's window, where no server half can name another player.
pub fn set_list_name(player: u128, name: Option<&str>) -> bool {
    if !server_mode() {
        return false;
    }
    let name = name.map(str::to_owned);
    crate::__host::with(|s| {
        s.out
            .push(crate::__host::Output::ServerListName { player, name });
        true
    })
}

/// Sets the lines above and below one connected player's tab list, the server
/// half's side of `ClientboundTabListPacket` (Bukkit's
/// `setPlayerListHeaderFooter`). A line is plain text; `None` or an empty
/// string clears that line. Only this player's tab list changes, and the lines
/// stay until a mod sets them again or the server stops. The `player` is the
/// UUID [`server_players`] and `server_plugin_message` carry. False in a
/// player's window, where no server half can change another player's list.
pub fn set_list_header_footer(player: u128, header: Option<&str>, footer: Option<&str>) -> bool {
    if !server_mode() {
        return false;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ServerListHeaderFooter {
            player,
            header: header.map(str::to_owned),
            footer: footer.map(str::to_owned),
        });
        true
    })
}

/// Sets one connected player's position in the tab list, the server half's
/// side of `PlayerInfo.updateListOrder` (the `UPDATE_LIST_ORDER` action of
/// `PlayerInfoUpdate`). A higher number draws above lower ones; `0` is the
/// default order. Only this player's list entry changes, and the game keeps
/// the order until a mod sets it again or the server stops, also when the
/// player leaves and comes back. False in a player's window.
pub fn set_list_order(player: u128, order: i32) -> bool {
    if !server_mode() {
        return false;
    }
    crate::__host::with(|s| {
        s.out
            .push(crate::__host::Output::ServerListOrder(player, order));
        true
    })
}

/// Sets the ping shown for one connected player's tab-list row, the server
/// half's side of `PlayerInfoUpdate` `UPDATE_LATENCY`: the number of
/// milliseconds the row's ping icon describes, instead of the keep-alive
/// latency the server measured. `None` shows the measured latency again. The
/// shown value stays until a mod sets it again or the server stops, including
/// when the player leaves and comes back. False in a player's window.
pub fn set_list_latency(player: u128, latency: Option<i32>) -> bool {
    if !server_mode() {
        return false;
    }
    crate::__host::with(|s| {
        s.out
            .push(crate::__host::Output::ServerListLatency(player, latency));
        true
    })
}

/// Hides or shows one connected player in another player's tab list, the
/// server half's side of `ClientboundPlayerInfoRemove` followed by a full
/// `PlayerInfoUpdate` entry when the player is shown again. The viewer is the
/// UUID [`server_players`] carries, and `player` is the row it should see or
/// not see. Only that viewer's list changes; chat, commands and everyone
/// else's lists stay as they were. The choice lasts while the viewer stays
/// connected, then goes away with it. False in a player's window.
pub fn set_tab_player_visible(viewer: u128, player: u128, visible: bool) -> bool {
    if !server_mode() {
        return false;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ServerTabPlayerVisible(
            viewer, player, visible,
        ));
        true
    })
}

/// Hides one entity from one connected player's client, or shows it again,
/// the server half's side of Bukkit's `Player.hideEntity` and `Player.showEntity`.
/// The viewer is a UUID from [`server_players`] and `entity` is the network id
/// the entity tracker gave the entity. The viewer stops tracking it from the
/// next tick and tracks it again when shown; everyone else is unaffected. A
/// viewer cannot hide their own entity. False in a player's window.
pub fn hide_entity_from(viewer: u128, entity: u32, hidden: bool) -> bool {
    if !server_mode() {
        return false;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ServerHideEntity(
            viewer, entity, hidden,
        ));
        true
    })
}

/// Sends one connected player's client a block at `pos` that only they see,
/// the server half's side of Bukkit's `Player.sendBlockChange`: the world keeps
/// the real block, and a later real change overwrites the fake one, so a mod
/// draws a block it does not place. `block` is a `namespace:path` block id
/// (`stone` means `minecraft:stone`) and shows that block's default state. The
/// player is a UUID from [`server_players`]. False in a player's window, for an
/// unknown block, and when the player is not on.
pub fn send_block_change(player: u128, pos: [i32; 3], block: &str) -> bool {
    if !server_mode() {
        return false;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ServerBlockChange(
            player,
            pos,
            block.to_owned(),
        ));
        true
    })
}

/// Sends one connected player's client a block at `pos` in a chosen state that
/// only they see, the server half's side of Bukkit's `Player.sendBlockChange`
/// with a `BlockData`: the same as [`send_block_change`], but `properties` picks
/// the state instead of the block's default one. `block` is a `namespace:path`
/// block id (`stairs` means `minecraft:stairs`) and each property is by its
/// vanilla name in plain text, e.g. `[("facing", "east"), ("half", "top")]`;
/// a property the block does not have, or a value it does not take, makes the
/// call return `false`. An empty slice shows the default state, like
/// [`send_block_change`].
pub fn send_block_state(
    player: u128,
    pos: [i32; 3],
    block: &str,
    properties: &[(&str, &str)],
) -> bool {
    if !server_mode() {
        return false;
    }
    let properties = properties
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ServerBlockState(
            player,
            pos,
            block.to_owned(),
            properties,
        ));
        true
    })
}

/// The look of one boss bar a server half shows a player, the fields of
/// `ClientboundBossEventPacket`'s `ADD` action. Colour and overlay are the
/// vanilla names below; progress is 0..1.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct BossBarSettings {
    pub title: String,
    pub progress: f32,
    pub color: String,
    pub overlay: String,
    pub darken: bool,
    pub music: bool,
    pub fog: bool,
}

/// The colour names of `BossBarColor`, in their packet ordinal order.
pub const BOSS_COLORS: [&str; 7] = ["pink", "blue", "red", "green", "yellow", "purple", "white"];

/// The overlay names of `BossBarOverlay`, in their packet ordinal order.
pub const BOSS_OVERLAYS: [&str; 5] = [
    "progress",
    "notched_6",
    "notched_10",
    "notched_12",
    "notched_20",
];

/// Whether the bar can be sent: a title a chat packet can carry, a finite
/// progress in 0..1, and names the client knows.
pub fn valid_boss_bar(bar: &BossBarSettings) -> bool {
    server_text_fits(&bar.title)
        && bar.progress.is_finite()
        && (0.0..=1.0).contains(&bar.progress)
        && BOSS_COLORS.contains(&bar.color.as_str())
        && BOSS_OVERLAYS.contains(&bar.overlay.as_str())
}

/// Shows or removes one boss bar for one connected player, the server half's
/// side of Bukkit's `BossBar` (`ClientboundBossEventPacket`). The id is the
/// mod's own, so one player can have several bars; `None` removes that id.
/// Only that player sees the change. The bar stays until it is removed or the
/// player leaves, and a mod sets it again after a reconnect. The UUID is the
/// one [`server_players`] carries. False in a player's window and for a bar
/// that fails [`valid_boss_bar`]; nothing is queued then.
pub fn set_boss_bar(player: u128, id: u128, bar: Option<BossBarSettings>) -> bool {
    if !server_mode() || bar.as_ref().is_some_and(|b| !valid_boss_bar(b)) {
        return false;
    }
    __host::with(|s| {
        s.out.push(__host::Output::ServerBossBar(player, id, bar));
        true
    })
}

/// Names one connected player in chat and in the tab list, the server half's
/// side of Bukkit's `Player.setNickname`: the name shown in their messages,
/// `/me` and `/msg`, also where no list name covers it. `None` shows their
/// profile name again. Hovering the shown name still reveals the real one,
/// which commands and selectors keep using. Plain text, kept until a mod
/// sets it again or the server stops, also if the player leaves and comes
/// back. False in a player's window.
pub fn set_nickname(player: u128, nickname: Option<&str>) -> bool {
    if !server_mode() {
        return false;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ServerNickname(
            player,
            nickname.map(str::to_owned),
        ));
        true
    })
}

/// Shows `name` in that player's chat lines, the server half's side of
/// Bukkit's `Player.setDisplayName`: their messages, `/me` and `/msg` both
/// ways, and their join and leave lines. `None` shows their nickname or
/// profile name again. Their team's prefix, suffix and colour still go
/// around it, and hovering reveals the real name, which stays in the log,
/// commands and selectors. The tab list keeps the list name or nickname.
/// Plain text, kept until a mod sets it again or the server stops, also if
/// the player leaves and comes back. False in a player's window.
pub fn set_display_name(player: u128, name: Option<&str>) -> bool {
    if !server_mode() {
        return false;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ServerDisplayName(
            player,
            name.map(str::to_owned),
        ));
        true
    })
}

/// Vanilla's `FriendlyByteBuf` string limit for a system chat or disconnect
/// packet, counted in UTF-16 units as Java's `String` counts them.
const SERVER_TEXT_MAX: usize = 32767;

pub(crate) fn server_text_fits(text: &str) -> bool {
    text.encode_utf16().count() <= SERVER_TEXT_MAX
}

/// Which server answer [`tell_player`] or [`kick_player`] queued.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServerAction {
    Tell,
    Kick,
    ActionBar,
}

/// Sends one system line to a connected player, the server half's side of
/// Bukkit's `Player.sendMessage(String)`: no sender, no `<name>` prefix, and
/// no command is run when `text` starts with `/`. The UUID is the one
/// [`crate::net::server_players`] and [`crate::net::server_plugin_message`]
/// use. Plain text, rendered with the player's chat settings. False in a
/// player's window and for text longer than 32767 UTF-16 units; a character
/// outside the BMP counts twice. Nothing is queued then. A player who left
/// before the tick gets nothing. This reuses the host's output, so no wire or
/// ABI version changes and older mods are unaffected.
pub fn tell_player(player: u128, text: &str) -> bool {
    if !server_mode() || !server_text_fits(text) {
        return false;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ServerAction(
            player,
            ServerAction::Tell,
            text.to_owned(),
        ));
        true
    })
}

/// Disconnects one connected player with `reason`, the server half's side of
/// Bukkit's `Player.kickPlayer(String)`. Their client shows the reason, the
/// server log's "lost connection" line names it, and the host's
/// `native_player_kicked` hook hears it. The UUID is the one
/// [`crate::net::server_players`] uses. Plain text. False in a player's
/// window and for a reason longer than 32767 UTF-16 units; a character
/// outside the BMP counts twice. Nothing is queued then. A player who left
/// before the tick is not kicked.
pub fn kick_player(player: u128, reason: &str) -> bool {
    if !server_mode() || !server_text_fits(reason) {
        return false;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ServerAction(
            player,
            ServerAction::Kick,
            reason.to_owned(),
        ));
        true
    })
}

/// Shows a title and a subtitle on one connected player's screen, the server
/// half's side of Bukkit's `Player.sendTitle(player, title, subtitle, fadeIn,
/// stay, fadeOut)` and vanilla's `title` command: the three clientbound title
/// packets, with the timings in ticks and the two lines as plain text. An
/// empty line shows nothing there. A negative timing leaves that part of the
/// timing the client already has, as vanilla's `Titles.setTimes` does. False
/// in a player's window and when either line is longer than 32767 UTF-16
/// units; nothing is queued then. A player who left before the tick gets
/// nothing. This reuses a new host output appended at the end, so wire v1 and
/// ABI 4 are unaffected.
pub fn send_title(
    player: u128,
    title: &str,
    subtitle: &str,
    fade_in: i32,
    stay: i32,
    fade_out: i32,
) -> bool {
    if !server_mode() || !server_text_fits(title) || !server_text_fits(subtitle) {
        return false;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ServerTitle {
            player,
            title: title.to_owned(),
            subtitle: subtitle.to_owned(),
            fade_in,
            stay,
            fade_out,
        });
        true
    })
}

/// Shows one line over a connected player's hotbar, the server half's side of
/// Bukkit's `Player.sendActionBar(String)`. Plain text replaces the line the
/// client shows now; an empty line clears it. False in a player's window and for text longer
/// than 32767 UTF-16 units; a character outside the BMP counts twice. Nothing
/// is queued then. A player who left before the tick gets nothing. It reuses
/// the host's server action output, so wire v1 and ABI 4 are unaffected.
pub fn send_action_bar(player: u128, text: &str) -> bool {
    if !server_mode() || !server_text_fits(text) {
        return false;
    }
    crate::__host::with(|s| {
        s.out.push(crate::__host::Output::ServerAction(
            player,
            ServerAction::ActionBar,
            text.to_owned(),
        ));
        true
    })
}

/// The host lookup that answers [`player_channels`] from a server half.
pub const PLAYER_CHANNELS_READ: u32 = 39;

/// The plugin channels one player's client announced with
/// `minecraft:register` and has not withdrawn with `minecraft:unregister`,
/// in the order it registered them. This is what [`channels`] reads on that
/// client, seen here by a server half: the same UUID `server_players` gives
/// and `server_plugin_message` receives. At most 128 names of 256 bytes,
/// empty for a player who is gone, in a client window, or on an old host
/// without this lookup. Read in any callback.
pub fn player_channels(player: u128) -> Vec<String> {
    wire::lookup(PLAYER_CHANNELS_READ, &player).unwrap_or_default()
}

/// The host lookup that answers [`player_client`] from a server half.
pub const PLAYER_CLIENT_READ: u32 = 44;

/// What one player's client told the server about itself: the `minecraft:brand`
/// custom payload and the `ClientInformation` packet, as Paper's
/// `getClientBrandName`, `getLocale` and `getClientViewDistance` read them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PlayerClient {
    /// The client's brand, `vanilla`, `fabric`, `horizon` and so on.
    pub brand: String,
    /// The client's language from `ClientInformation`, such as `en_us`.
    pub language: String,
    /// The view distance in chunks the client asked for.
    pub view_distance: i8,
    /// Chat visibility: 0 all, 1 system only, 2 hidden.
    pub chat_visibility: i32,
    /// The main hand: 0 left, 1 right.
    pub main_hand: i32,
    /// Particle status: 0 all, 1 decreased, 2 minimal.
    pub particle_status: i32,
    /// How many chunks the server has sent this client and still holds as sent.
    pub sent_chunks: usize,
    /// Bytes received from and sent to this client, where its connection
    /// counts them; `None` when the transport does not keep the counts.
    pub wire_bytes: Option<(u64, u64)>,
}

/// What one connected player's client told the server about itself, seen by a
/// server half as the native `native_player_client` hook sees it: its brand,
/// language, view distance, chat visibility, main hand, particle status and
/// the chunks and wire bytes the server has for it. The UUID is the one
/// [`server_players`], [`player_channels`] and `server_plugin_message` carry.
/// `None` for a player who is not on, in a client window, and on a host without
/// this lookup. Read in any callback.
pub fn player_client(player: u128) -> Option<PlayerClient> {
    wire::lookup(PLAYER_CLIENT_READ, &player).flatten()
}

/// The host lookup that answers [`latency_history`].
pub const LATENCY_HISTORY_READ: u32 = 40;

/// The last ping samples of this connection, in milliseconds, oldest first:
/// the same samples the F3+3 network chart draws, up to 240. The game asks
/// the server for a sample even with the chart closed, so a mod that redraws
/// the tab list or shows a network graph has history from the moment it joins.
/// Empty with no server behind the player and on a host without this lookup.
/// Read in any callback.
pub fn latency_history() -> Vec<i32> {
    wire::lookup(LATENCY_HISTORY_READ, &()).unwrap_or_default()
}

/// The host lookup that answers [`server_chat`] from a server half.
pub const SERVER_CHAT_READ: u32 = 41;

/// One chat message a player sent on the server a mod's server half runs on,
/// after the secure-chat chain, the chat filter and native mods let it through
/// and broadcast it to everyone (the game keeps the last 64 for mods).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ServerChatLine {
    /// The sender's UUID as 16 bytes in network order, the same value
    /// `server_plugin_message` receives and `send_to_player` takes.
    pub uuid: u128,
    /// The profile name the server has for the sender.
    pub name: String,
    /// The sender's operator level, 0 to 4.
    pub permission: u8,
    /// The message the player sent, without the `<name>` prefix.
    pub text: String,
}

/// The last chat messages players sent on this server, oldest first, as the
/// server broadcast them: a server half reads this to log chat, feed its own
/// filters or answer a word without waiting for a plugin channel message.
/// Cancelled messages and commands are not in the list. Empty in a client
/// window and on an old host without this lookup. Read in any callback.
pub fn server_chat() -> Vec<ServerChatLine> {
    wire::lookup(SERVER_CHAT_READ, &()).unwrap_or_default()
}

/// The host lookup that answers [`server_mode`].
pub const SERVER_MODE_READ: u32 = 42;

/// The host lookup that answers [`serverbound_ready`].
pub const SERVERBOUND_READY_READ: u32 = 43;

/// Whether this window is in a server's play state and can send it play
/// packets now: connected, past login and not being reconfigured. A mod calls
/// this before queuing a plugin packet; the host drops a packet sent while
/// the connection is still joining. A host without this lookup reports true,
/// so a mod built against this SDK keeps sending on older games.
pub fn serverbound_ready() -> bool {
    wire::lookup(SERVERBOUND_READY_READ, &()).unwrap_or(true)
}

/// The host lookup that answers [`send_state`].
pub const SEND_STATE_READ: u32 = 45;

/// Where this half runs and whether the server takes Horizon mod messages,
/// read live rather than from the last tick's snapshot. A mod calling a
/// send from `Mod::frame` right after joining must not see the title
/// screen's old state.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SendState {
    /// Which server is behind this player, as `net::available` sees it.
    pub server: crate::Server,
    /// Whether `net::send` can reach a server mod.
    pub mod_net: bool,
}

/// The live send state of this half: `None` on a host without this lookup,
/// where the tick snapshot remains the answer as before. Read in any
/// callback.
pub fn send_state() -> Option<SendState> {
    wire::lookup(SEND_STATE_READ, &())
}

/// Whether the server takes Horizon mod messages, so [`send`] works. The
/// live state is used on a host that knows the lookup; older hosts keep
/// reporting what the last tick's snapshot said.
pub fn available() -> bool {
    send_state().map_or_else(
        || __host::with(|s| s.snapshot.mod_net),
        |state| state.mod_net,
    )
}

/// Sends `data` on `mod_id:name` (at most 30 000 bytes) to the server's mods
/// via `horizon:mod_net`; false for a bad channel, size, server or play state.
pub fn send(channel: &str, data: &[u8]) -> bool {
    let (channel, data) = (channel.to_owned(), data.to_vec());
    if !valid_mod_net_message(&channel, &data) || !crate::net::serverbound_ready() {
        return false;
    }
    let state = send_state().unwrap_or_else(|| {
        __host::with(|s| SendState {
            server: s.snapshot.server,
            mod_net: s.snapshot.mod_net,
        })
    });
    if !state.mod_net || state.server == crate::Server::None {
        return false;
    }
    __host::with(|s| {
        s.out.push(crate::__host::Output::ModNet { channel, data });
        true
    })
}

/// Sends `data` on `channel` (`namespace:path`, at most 32 767 bytes) as a
/// plain serverbound plugin channel packet, refused for a bad channel, an
/// oversized payload, no server or a connection still joining/reconfiguring.
/// The 1 MiB cap belongs to clientbound answers.
pub fn send_raw(channel: &str, data: &[u8]) -> bool {
    let (channel, data) = (channel.to_owned(), data.to_vec());
    let has_server = send_state().map_or_else(
        || __host::with(|s| s.snapshot.server != crate::Server::None),
        |state| state.server != crate::Server::None,
    );
    __host::with(|s| {
        if !has_server
            || !crate::net::serverbound_ready()
            || !valid_serverbound_payload(&channel, &data)
        {
            return false;
        }
        s.out.push(crate::__host::Output::RawNet { channel, data });
        true
    })
}

/// Whether this mod's half runs on the game's server side rather than in
/// a player's window, the same test the host uses when it sends a
/// `ServerPlugin` answer to a player. Server-only calls such as
/// [`crate::net::send_to_player`], [`send_to_players`] and
/// [`broadcast_to_players`] return false in a window instead of reporting
/// success for a packet the host would drop. A host without this lookup
/// reports true, so a mod built against this SDK still works on it as
/// before. Read in any callback.
pub fn server_mode() -> bool {
    wire::lookup(SERVER_MODE_READ, &()).unwrap_or(true)
}

/// The entities the server has added to this client level and still
/// tracks, sorted by id so a read is stable across frames: a minimap
/// radar, a per-mob health bar or a party list reads what the server
/// sent without guessing from the drawing. Empty with no server behind
/// the player. Read in any callback.
pub fn entities() -> Vec<Entity> {
    crate::wire::lookup(ENTITIES_WITH_NAME_READ, &()).unwrap_or_else(|| {
        crate::wire::lookup::<Vec<EntityV1>>(crate::wire::ENTITIES_READ, &())
            .unwrap_or_default()
            .into_iter()
            .map(|(id, kind, position)| Entity {
                id,
                kind,
                position,
                name: None,
            })
            .collect()
    })
}

/// Sends the same plain clientbound plugin channel packet to each player in
/// `players`, the UUIDs [`crate::net::server_players`] uses. Each UUID gets
/// one packet unless the UUID repeats in the list.
/// False in a player's window, with an empty list, a bad channel or a
/// payload over 1 MiB, with nothing queued then; a player who left before
/// the tick gets nothing.
/// This uses the same host output as [`crate::net::send_to_player`], so no
/// wire or ABI version changes and older mods are unaffected.
pub fn send_to_players(players: &[u128], channel: &str, data: &[u8]) -> bool {
    if !server_mode() || players.is_empty() || !crate::net::valid_plugin_payload(channel, data) {
        return false;
    }
    let (channel, data) = (channel.to_owned(), data.to_vec());
    crate::__host::with(|s| {
        let mut seen = Vec::with_capacity(players.len());
        for &player in players {
            if seen.contains(&player) {
                continue;
            }
            seen.push(player);
            s.out.push(crate::__host::Output::ServerPlugin {
                player,
                channel: channel.clone(),
                data: data.clone(),
            });
        }
    });
    true
}

/// Sends one plugin channel packet to every player connected to the server,
/// the way Bukkit's `Bukkit.getOnlinePlayers()` plus `sendPluginMessage`
/// reaches everyone. It reads [`crate::net::server_players`] and queues one
/// [`crate::net::send_to_player`] packet for each UUID, in server order.
/// False with no players (a client window, or a host without the player
/// lookup), a bad channel or an oversized payload; nothing is queued then.
pub fn broadcast_to_players(channel: &str, data: &[u8]) -> bool {
    let players: Vec<u128> = crate::net::server_players()
        .into_iter()
        .map(|player| player.uuid)
        .collect();
    send_to_players(&players, channel, data)
}

fn registration_payload(channels: &[&str]) -> Option<Vec<u8>> {
    if channels.is_empty() {
        return None;
    }
    let mut data = Vec::new();
    for channel in channels {
        if channel.len() > 256 || !crate::net::valid_plugin_payload(channel, &[]) {
            return None;
        }
        data.extend_from_slice(channel.as_bytes());
        data.push(0);
    }
    (data.len() <= (1 << 20)).then_some(data)
}

/// Announces `channels` to each player with a clientbound `minecraft:register`
/// packet, the NUL-separated form Bukkit and Fabric servers use to tell a
/// client which plugin channels they answer on. The UUIDs are the ones from
/// [`crate::net::server_players`] and `Mod::server_plugin_message`.
/// False with no players, an empty list, a bad name or a packet over 1 MiB,
/// with nothing queued then; repeated UUIDs get one packet.
pub fn server_register_channels(players: &[u128], channels: &[&str]) -> bool {
    let Some(data) = registration_payload(channels) else {
        return false;
    };
    send_to_players(players, "minecraft:register", &data)
}

/// Withdraws `channels` from each player with `minecraft:unregister`, in the
/// same form as [`server_register_channels`]. False for the same reasons.
pub fn server_unregister_channels(players: &[u128], channels: &[&str]) -> bool {
    let Some(data) = registration_payload(channels) else {
        return false;
    };
    send_to_players(players, "minecraft:unregister", &data)
}

/// Announces one channel to one player. See [`server_register_channels`].
pub fn server_register_channel(player: u128, channel: &str) -> bool {
    server_register_channels(&[player], &[channel])
}

/// Withdraws one channel from one player. See [`server_unregister_channels`].
pub fn server_unregister_channel(player: u128, channel: &str) -> bool {
    server_unregister_channels(&[player], &[channel])
}
