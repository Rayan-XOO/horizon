//! The tab list as the overlay draws it, re-exported as `net::{TabRow, ScoreCell, tab_rows}`.
use crate::{__host, wire};
use serde::{Deserialize, Serialize};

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
