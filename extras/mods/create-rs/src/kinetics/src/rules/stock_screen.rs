//! The Stock Ticker's request screen (`StockKeeperRequestScreen`, `StockKeeperRequestMenu`, `LogisticalStockRequestPacket`,
//! `LogisticalStockResponsePacket`, `PackageOrderRequestPacket`, `StockKeeperLockPacket`, `StockKeeperCategoryHidingPacket`): where
//! everything sits, what a click, the wheel or a key does to the search, the order and the scroll, what the server sends (the network's
//! stock in lists of a hundred, sorted into the ticker's categories) and what the screen says back. No game types: the glue draws
//! what [`Browser`] and [`Layout`] describe and carries the messages.
//!
//! The item grid itself (columns, headers, the count font, the scroll bar) is [`super::stock_grid`], shared with other screens.
//! The category editor is [`super::stock_categories`]. The order a player builds is [`super::stock_ticker::OrderList`].
//!
//! Known differences from Create, for the README:
//! - A mod screen cannot hold real item slots and has no tooltips for stacks, so an item is drawn flat and named by its id
//!   (`Oak Planks` for `minecraft:oak_planks`); a custom name or enchantments are not shown (the server keeps stacks with different
//!   components apart, each with an id number of its own for the order).
//! - The search matches names and the id's path, `@` the mod's namespace (as Create), and `#` the item's tags: the tags come from the
//!   server, which answers a query with the items of the stock that carry a matching tag (`Up::Tags`, `Down::Tags`).
//! - The recipe viewer (JEI) sync button, the craftable recipes strip, the clipboard's "schematic list" mode, the address box's
//!   suggestions and the shopkeeper's picture are not ported. The scroll bar is dragged by following the pointer while the left
//!   button is down, without hiding or holding the cursor.
//! - The text box places the cursor at the end of the text on a click.

use std::collections::{BTreeMap, BTreeSet};

use super::filter::display_name;
use super::gui_textures::{Blit, Gui};
use super::gui_textures_logistics as art;
use super::package::INF;
use super::stock_grid::{Bar, Grid, Scroll, COLS, COL_WIDTH, ROW_HEIGHT};
use super::stock_ticker::{Change, OrderList};
use super::trains::station_screen::TextField;
use super::ui_sounds::{UiSound, SCROLL_VALUE};

/// The server's messages to the screen and the screen's to the server, one channel each (a text, see [`Down`] and [`Up`]).
pub const DOWN_CHANNEL: &str = "create:stock_down";
pub const UP_CHANNEL: &str = "create:stock_up";

/// The unit separator between a message's fields; the record separator between a list's entries; the group separator inside one.
pub const SEP: char = '\u{1f}';
pub const LIST_SEP: char = '\u{1e}';
pub const PART_SEP: char = '\u{1d}';

/// `AddressEditBox.setMaxLength(25)`, `searchBox.setMaxLength(50)`.
pub const ADDRESS_LENGTH: usize = 25;
pub const SEARCH_LENGTH: usize = 50;
/// `refreshClientStockSnapshot` is asked for once the last answer is older than this many ticks (`ticksSinceLastUpdate > 15`).
pub const REFRESH_TICKS: u32 = 15;
/// What a screen further than this from its ticker is closed (`canInteractWithBlock(pos, 4)`: 4.5 + 4 blocks, from the block).
pub const REACH: f64 = 9.0;
/// How far from the ticker a player may send what the screen says (`LogisticalStockRequestPacket.maxRange`).
pub const PACKET_RANGE: f64 = 4096.0;
/// `BlockEntityConfigurationPacket.maxRange` for the packets that don't say.
pub const CONFIG_RANGE: f64 = 20.0;
/// Remembered stack kinds a session's id numbers are kept for.
pub const MAX_KINDS: usize = 100_000;

// --- the sounds ---------------------------------------------------------------------------------------------------

/// What `playUiSound` plays in the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// `init`: `WOOD_HIT` and `BOOK_PAGE_TURN`.
    Open,
    /// `UI_BUTTON_CLICK`.
    Click,
    /// A new kind in the order: `WOOL_STEP` and `BAMBOO_WOOD_STEP`, low.
    Added,
    /// A kind taken out of the order: the same, high.
    Removed,
    /// The count of a kind changed: `SCROLL_VALUE`.
    Counted,
    /// A category folded (`true`) or unfolded: `ITEM_FRAME_ROTATE_ITEM`.
    Fold(bool),
}

impl Cue {
    pub fn sounds(self) -> Vec<UiSound> {
        let ui = |event, volume, pitch| UiSound { event, volume, pitch };
        match self {
            Cue::Open => vec![ui("minecraft:block.wood.hit", 0.5, 1.5), ui("minecraft:item.book.page_turn", 1.0, 1.0)],
            Cue::Click => vec![ui("minecraft:ui.button.click", 1.0, 1.0)],
            Cue::Added => vec![ui("minecraft:block.wool.step", 0.75, 1.2), ui("minecraft:block.bamboo_wood.step", 0.75, 0.8)],
            Cue::Removed => vec![ui("minecraft:block.wool.step", 0.75, 1.8), ui("minecraft:block.bamboo_wood.step", 0.75, 1.8)],
            Cue::Counted => vec![ui(SCROLL_VALUE, 0.25, 1.2)],
            Cue::Fold(hide) => vec![ui("minecraft:entity.item_frame.rotate_item", 1.0, if hide { 1.5 } else { 0.675 })],
        }
    }
}

// --- the messages -------------------------------------------------------------------------------------------------

/// What the server tells the screen when it opens (`StockKeeperRequestMenu`'s extra data, and the ticker's categories).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Open {
    pub ticker: [i32; 3],
    /// `showLockOption`: the player may lock the network, and it can be locked.
    pub admin: bool,
    /// `isCurrentlyLocked`.
    pub locked: bool,
    /// `encodeRequester`: the order is written onto the Redstone Requester or Table Cloth in the hand ("Configure").
    pub program: bool,
    /// `previouslyUsedAddress`.
    pub address: String,
    /// `hiddenCategoriesByPlayer` of the player (`-1` is the unsorted list).
    pub hidden: Vec<i32>,
    /// The ticker's categories' names (a filter's hover name; empty for an empty slot).
    pub names: Vec<String>,
}

/// One kind of stack in the stock: `kid` is the id number the server gave the kind (it stays the same all session), `list` the
/// category it fell in (`names.len()` for the unsorted one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WireEntry {
    pub list: u32,
    pub kid: u32,
    pub id: String,
    pub count: u32,
}

/// A part of the network's stock (`LogisticalStockResponsePacket`: `lastPacket`, the stacks).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    /// `0` for the first part of a snapshot.
    pub index: u32,
    pub last: bool,
    /// `activeLinks`.
    pub links: u32,
    pub entries: Vec<WireEntry>,
}

/// What the server says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Down {
    Open(Open),
    Stock(Chunk),
    /// The items of the last stock that have a tag matching the query.
    Tags { query: String, kids: Vec<u32> },
    Categories(super::stock_categories::Open),
    /// The screen closes (the ticker or the keeper is gone, the player is too far).
    Close,
}

/// What the screen says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Up {
    /// `LogisticalStockRequestPacket`.
    Refresh,
    /// `PackageOrderRequestPacket`: `(kid, count)` of each kind.
    Order { program: bool, address: String, items: Vec<(u32, u32)> },
    /// `StockKeeperLockPacket`.
    Lock(bool),
    /// `removed()`: the address to remember (an empty `PackageOrderRequestPacket`) and `StockKeeperCategoryHidingPacket`.
    Leave { address: String, hidden: Vec<i32> },
    Tags(String),
    /// `StockKeeperCategoryEditPacket` (with what `StockKeeperCategoryRefundPacket` gave back).
    Categories(Vec<super::stock_categories::Edit>),
}

fn clean(text: &str) -> String {
    text.chars().map(|c| if matches!(c, SEP | LIST_SEP | PART_SEP) || c.is_control() { ' ' } else { c }).collect()
}

fn join<I: IntoIterator<Item = String>>(items: I, sep: char) -> String {
    items.into_iter().collect::<Vec<_>>().join(&sep.to_string())
}

fn split(text: &str, sep: char) -> Vec<&str> {
    if text.is_empty() { Vec::new() } else { text.split(sep).collect() }
}

fn flag(text: &str) -> Option<bool> {
    match text {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

fn bit(on: bool) -> &'static str {
    if on { "1" } else { "0" }
}

fn pos_fields(pos: [i32; 3]) -> [String; 3] {
    pos.map(|v| v.to_string())
}

pub(crate) fn parse_pos(x: &str, y: &str, z: &str) -> Option<[i32; 3]> {
    Some([x.parse().ok()?, y.parse().ok()?, z.parse().ok()?])
}

impl Down {
    pub fn encode(&self) -> String {
        let f = |parts: Vec<String>| parts.join(&SEP.to_string());
        match self {
            Down::Open(o) => {
                let [x, y, z] = pos_fields(o.ticker);
                f(vec![
                    "open".into(),
                    x,
                    y,
                    z,
                    bit(o.admin).into(),
                    bit(o.locked).into(),
                    bit(o.program).into(),
                    clean(&o.address),
                    join(o.hidden.iter().map(|h| h.to_string()), LIST_SEP),
                    o.names.len().to_string(),
                    join(o.names.iter().map(|n| clean(n)), LIST_SEP),
                ])
            }
            Down::Stock(c) => f(vec![
                "stock".into(),
                c.index.to_string(),
                bit(c.last).into(),
                c.links.to_string(),
                join(
                    c.entries.iter().map(|e| format!("{}{PART_SEP}{}{PART_SEP}{}{PART_SEP}{}", e.list, e.kid, clean(&e.id), e.count)),
                    LIST_SEP,
                ),
            ]),
            Down::Tags { query, kids } => f(vec!["tags".into(), clean(query), join(kids.iter().map(|k| k.to_string()), LIST_SEP)]),
            Down::Categories(o) => f(vec!["cats".into(), o.encode()]),
            Down::Close => "close".to_owned(),
        }
    }

    pub fn decode(text: &str) -> Option<Down> {
        let p: Vec<&str> = text.split(SEP).collect();
        match *p.first()? {
            "open" if p.len() >= 11 => {
                let n: usize = p[9].parse().ok()?;
                let mut names: Vec<String> = split(p[10], LIST_SEP).into_iter().map(str::to_owned).collect();
                if n == 0 {
                    names.clear();
                } else {
                    names.resize(n, String::new());
                }
                Some(Down::Open(Open {
                    ticker: parse_pos(p[1], p[2], p[3])?,
                    admin: flag(p[4])?,
                    locked: flag(p[5])?,
                    program: flag(p[6])?,
                    address: p[7].to_owned(),
                    hidden: split(p[8], LIST_SEP).into_iter().filter_map(|h| h.parse().ok()).collect(),
                    names,
                }))
            }
            "stock" if p.len() >= 5 => {
                let mut entries = Vec::new();
                for entry in split(p[4], LIST_SEP) {
                    let e: Vec<&str> = entry.split(PART_SEP).collect();
                    if e.len() != 4 {
                        return None;
                    }
                    entries.push(WireEntry { list: e[0].parse().ok()?, kid: e[1].parse().ok()?, id: e[2].to_owned(), count: e[3].parse().ok()? });
                }
                Some(Down::Stock(Chunk { index: p[1].parse().ok()?, last: flag(p[2])?, links: p[3].parse().ok()?, entries }))
            }
            "tags" if p.len() >= 3 => {
                Some(Down::Tags { query: p[1].to_owned(), kids: split(p[2], LIST_SEP).into_iter().filter_map(|k| k.parse().ok()).collect() })
            }
            "cats" if p.len() >= 2 => Some(Down::Categories(super::stock_categories::Open::decode(&p[1..].join(&SEP.to_string()))?)),
            "close" => Some(Down::Close),
            _ => None,
        }
    }
}

impl Up {
    pub fn encode(&self) -> String {
        let f = |parts: Vec<String>| parts.join(&SEP.to_string());
        match self {
            Up::Refresh => "refresh".to_owned(),
            Up::Order { program, address, items } => f(vec![
                "order".into(),
                bit(*program).into(),
                clean(address),
                join(items.iter().map(|(k, c)| format!("{k}{PART_SEP}{c}")), LIST_SEP),
            ]),
            Up::Lock(on) => f(vec!["lock".into(), bit(*on).into()]),
            Up::Leave { address, hidden } => f(vec!["leave".into(), clean(address), join(hidden.iter().map(|h| h.to_string()), LIST_SEP)]),
            Up::Tags(query) => f(vec!["tags".into(), clean(query)]),
            Up::Categories(edits) => f(vec!["cats".into(), join(edits.iter().map(|e| e.encode()), LIST_SEP)]),
        }
    }

    pub fn decode(text: &str) -> Option<Up> {
        let p: Vec<&str> = text.split(SEP).collect();
        match *p.first()? {
            "refresh" => Some(Up::Refresh),
            "order" if p.len() >= 4 => {
                let mut items = Vec::new();
                for entry in split(p[3], LIST_SEP) {
                    let (k, c) = entry.split_once(PART_SEP)?;
                    items.push((k.parse().ok()?, c.parse().ok()?));
                }
                Some(Up::Order { program: flag(p[1])?, address: p[2].to_owned(), items })
            }
            "lock" if p.len() >= 2 => Some(Up::Lock(flag(p[1])?)),
            "leave" if p.len() >= 3 => {
                Some(Up::Leave { address: p[1].to_owned(), hidden: split(p[2], LIST_SEP).into_iter().filter_map(|h| h.parse().ok()).collect() })
            }
            "tags" if p.len() >= 2 => Some(Up::Tags(p[1].to_owned())),
            "cats" if p.len() >= 2 => {
                let mut edits = Vec::new();
                for entry in split(p[1], LIST_SEP) {
                    edits.push(super::stock_categories::Edit::decode(entry)?);
                }
                Some(Up::Categories(edits))
            }
            _ => None,
        }
    }
}

// --- the window ---------------------------------------------------------------------------------------------------

pub const HEADER: Gui = art::STOCK_KEEPER_REQUEST_HEADER;
pub const BODY: Gui = art::STOCK_KEEPER_REQUEST_BODY;
pub const FOOTER: Gui = art::STOCK_KEEPER_REQUEST_FOOTER;
pub const WINDOW_WIDTH: i32 = 226;

/// `init`: the window's height for a screen `screen_h` GUI pixels tall (as many body slices as fit, at most seventeen).
pub fn window_height(screen_h: i32) -> i32 {
    let mut h = screen_h - 10;
    h -= (h - HEADER.h - FOOTER.h).rem_euclid(BODY.h);
    h.min(HEADER.h + FOOTER.h + BODY.h * 17)
}

/// A rectangle by corner and size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    pub fn has(&self, p: [f32; 2]) -> bool {
        p[0] >= self.x as f32 && p[0] < (self.x + self.w) as f32 && p[1] >= self.y as f32 && p[1] < (self.y + self.h) as f32
    }
}

/// Where the window and its parts are (`init`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub x: i32,
    pub y: i32,
    pub h: i32,
}

/// What the pointer is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hover {
    /// An entry of the order list.
    Order(usize),
    /// An item: the list and the place in it.
    Item(usize, usize),
}

impl Layout {
    pub fn new(screen: [i32; 2]) -> Layout {
        let h = window_height(screen[1]);
        Layout { x: (screen[0] - WINDOW_WIDTH) / 2, y: (screen[1] - h) / 2, h }
    }

    pub fn items_x(&self) -> i32 {
        self.x + (WINDOW_WIDTH - COLS * COL_WIDTH) / 2 + 1
    }
    pub fn items_y(&self) -> i32 {
        self.y + 33
    }
    pub fn order_y(&self) -> i32 {
        self.y + self.h - 72
    }
    pub fn lock_x(&self) -> i32 {
        self.x + 186
    }
    pub fn beside_search_y(&self) -> i32 {
        self.y + 18
    }
    pub fn search(&self) -> Area {
        Area { x: self.x + 71, y: self.y + 22, w: 100, h: 9 }
    }
    pub fn address(&self) -> Area {
        Area { x: self.x + 27, y: self.y + self.h - 36, w: 92, h: 10 }
    }
    /// `isConfirmHovered`.
    pub fn confirm(&self) -> Area {
        Area { x: self.x + 143, y: self.y + self.h - 39, w: 78, h: 18 }
    }
    /// Where the hover sprite of the Send button goes.
    pub fn send_hover_at(&self) -> (i32, i32) {
        (self.x + WINDOW_WIDTH - 81, self.y + self.h - 41)
    }
    pub fn bar_x(&self) -> i32 {
        self.items_x() + COLS * COL_WIDTH
    }
    pub fn bar_y(&self) -> i32 {
        self.y + 15
    }
    /// The scissor around the scrolling content: `[x, y, w, h]`.
    pub fn clip(&self) -> [f32; 4] {
        let (x0, y0) = (self.x + 21 - 5, self.y + 17);
        let (x1, y1) = (self.x + 21 + 184 + 10, self.y + self.h - 80);
        [x0 as f32, y0 as f32, (x1 - x0) as f32, (y1 - y0) as f32]
    }
    /// The window's body: header, as many body slices as fit, footer; each drawn from `x - 15`.
    pub fn background(&self) -> Vec<Blit> {
        let x = self.x - 15;
        let mut y = self.y;
        let mut out = vec![HEADER.render(x, y)];
        y += HEADER.h;
        for _ in 0..(self.h - HEADER.h - FOOTER.h) / BODY.h {
            out.push(BODY.render(x, y));
            y += BODY.h;
        }
        out.push(FOOTER.render(x, y));
        out
    }

    /// The strips behind the scrolling grid: `STOCK_KEEPER_REQUEST_BG` every 20 pixels from the top of the scrolling area, cut off at
    /// its ends (the art repeats vertically, so it needs no scrolling).
    pub fn grid_background(&self) -> Vec<Blit> {
        let bg = art::STOCK_KEEPER_REQUEST_BG;
        let clip = self.clip();
        let mut out = Vec::new();
        let mut y = self.y + 16;
        while (y as f32) < clip[1] + clip[3] {
            if let Some(b) = super::gui_textures::clip_blit(&bg.render(self.x + 22, y), clip) {
                out.push(b);
            }
            y += bg.h;
        }
        out
    }

    /// `getHoveredSlot`.
    pub fn hover(&self, browser: &Browser, mouse: [f32; 2]) -> Option<Hover> {
        let (mx, my) = (mouse[0] as i32, mouse[1] as i32);
        let x = mx + 1;
        if x < self.items_x() || x >= self.items_x() + COLS * COL_WIDTH {
            return None;
        }
        let order_y = self.order_y();
        if my >= order_y && my < order_y + ROW_HEIGHT {
            let col = (x - self.items_x()) / COL_WIDTH;
            if browser.order.items.len() as i32 <= col || col < 0 {
                return None;
            }
            return Some(Hover::Order(col as usize));
        }
        if my < self.y + 16 || my > self.y + self.h - 80 {
            return None;
        }
        if !browser.scroll.settled() {
            return None;
        }
        browser.grid.hover((x - self.items_x()) / COL_WIDTH, my - self.items_y(), browser.scroll.target).map(|(l, i)| Hover::Item(l, i))
    }
}

// --- the stock ---------------------------------------------------------------------------------------------------

/// One kind of stack in the stock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub kid: u32,
    pub id: String,
    pub count: u32,
}

/// `lastClientsideStockSnapshot`: the lists by category, the unsorted one last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stock {
    pub links: u32,
    pub lists: Vec<Vec<Entry>>,
}

impl Stock {
    /// `getLastClientsideStockSnapshotAsSummary().getCountOf`.
    pub fn count_of(&self, kid: u32) -> u32 {
        self.lists.iter().flatten().find(|e| e.kid == kid).map_or(0, |e| e.count)
    }

    pub fn entry(&self, list: usize, index: usize) -> Option<&Entry> {
        self.lists.get(list)?.get(index)
    }
}

/// What the search box asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Search {
    All,
    /// `@mod`: the namespace contains it.
    Mod(String),
    /// `#tag`: a tag of the item contains it.
    Tag(String),
    /// A name, or the id's path.
    Name(String),
}

impl Search {
    /// `refreshSearchResults`: blank is everything; a leading `@` or `#` picks the namespace or the tags; the rest is lower-cased.
    pub fn parse(text: &str) -> Search {
        if text.trim().is_empty() {
            return Search::All;
        }
        if let Some(rest) = text.strip_prefix('@') {
            return Search::Mod(rest.to_lowercase());
        }
        if let Some(rest) = text.strip_prefix('#') {
            return Search::Tag(rest.to_lowercase());
        }
        Search::Name(text.to_lowercase())
    }

    /// Whether an item passes; `tags` answers a `#` search.
    pub fn passes(&self, id: &str, tags: &dyn Fn() -> bool) -> bool {
        match self {
            Search::All => true,
            Search::Mod(value) => id.split(':').next().is_some_and(|ns| ns.contains(value.as_str())),
            Search::Tag(_) => tags(),
            Search::Name(value) => {
                display_name(id).to_lowercase().contains(value.as_str()) || id.rsplit(':').next().is_some_and(|path| path.contains(value.as_str()))
            }
        }
    }
}

/// What a click or key asks the glue to do besides redraw.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub cues: Vec<Cue>,
    pub up: Vec<Up>,
    /// The scroll bar's handle was taken: follow the pointer until the button goes up.
    pub drag: bool,
    /// Whether the screen took the input (a key it left alone goes to the game).
    pub handled: bool,
}

/// The state of the request screen.
#[derive(Clone, Debug)]
pub struct Browser {
    pub open: Open,
    pub window_h: i32,
    /// `currentItemSource`: none until the first answer.
    pub stock: Option<Stock>,
    assembling: Vec<Vec<Entry>>,
    assembling_links: u32,
    /// `displayedItems`: for each list the places in `stock` that pass the search.
    pub shown: Vec<Vec<usize>>,
    pub grid: Grid,
    pub hidden: BTreeSet<i32>,
    pub search: TextField,
    pub address: TextField,
    pub scroll: Scroll,
    pub order: OrderList<u32>,
    /// `forcedEntries`: a kind just ordered shows at most this many until the stock catches up.
    forced: BTreeMap<u32, u32>,
    pub locked: bool,
    refresh_next: bool,
    move_to_top: bool,
    ignore_text: bool,
    /// The kinds with a tag that matches a `#` query, as the server last said, and for which query.
    tags: Option<(String, BTreeSet<u32>)>,
    tags_asked: Option<(String, u32)>,
    stock_generation: u32,
    tags_generation: u32,
    pub empty_ticks: u32,
    pub success_ticks: u32,
    ticks_since_update: u32,
}

impl Browser {
    pub fn new(open: Open, screen_h: i32) -> Browser {
        let mut search = TextField::new(SEARCH_LENGTH);
        search.set("");
        let mut address = TextField::new(ADDRESS_LENGTH);
        address.set(&open.address);
        Browser {
            window_h: window_height(screen_h),
            stock: None,
            assembling: Vec::new(),
            assembling_links: 0,
            shown: Vec::new(),
            grid: Grid::new(Vec::new(), Vec::new()),
            hidden: open.hidden.iter().copied().collect(),
            search,
            address,
            scroll: Scroll::default(),
            order: OrderList::default(),
            forced: BTreeMap::new(),
            locked: open.locked,
            refresh_next: true,
            move_to_top: true,
            ignore_text: false,
            tags: None,
            tags_asked: None,
            stock_generation: 0,
            tags_generation: 0,
            empty_ticks: 0,
            success_ticks: 0,
            ticks_since_update: REFRESH_TICKS,
            open,
        }
    }

    /// The screen's height changed (a resize).
    pub fn resize(&mut self, screen_h: i32) {
        self.window_h = window_height(screen_h);
        self.scroll.clamp(self.max_scroll());
    }

    pub fn max_scroll(&self) -> i32 {
        self.grid.max_scroll(self.window_h)
    }

    pub fn bar(&self) -> Bar {
        Bar::new(self.window_h, self.max_scroll())
    }

    /// The name of list `list` as the header shows it (`gui.stock_keeper.unsorted_category` for the last).
    pub fn list_name(&self, list: usize) -> String {
        match self.open.names.get(list) {
            Some(name) => name.clone(),
            None => "Unsorted".to_owned(),
        }
    }

    /// The ticker's category a list stands for (`targetBECategory`; `-1` for the unsorted list).
    fn target_of(&self, list: usize) -> i32 {
        if list < self.open.names.len() { list as i32 } else { -1 }
    }

    pub fn is_hidden_list(&self, list: usize) -> bool {
        self.hidden.contains(&self.target_of(list))
    }

    pub fn entry(&self, list: usize, index: usize) -> Option<&Entry> {
        let stock = self.stock.as_ref()?;
        let at = *self.shown.get(list)?.get(index)?;
        stock.lists.get(list)?.get(at)
    }

    // --- the stock coming in --------------------------------------------------------------------------------

    /// `receiveStockPacket`: a part of an answer; the last makes the new stock.
    pub fn receive(&mut self, chunk: Chunk) {
        if chunk.index == 0 {
            self.assembling = vec![Vec::new(); self.open.names.len() + 1];
        }
        if self.assembling.is_empty() {
            return;
        }
        for e in chunk.entries {
            let list = (e.list as usize).min(self.assembling.len() - 1);
            self.assembling[list].push(Entry { kid: e.kid, id: e.id, count: e.count });
        }
        self.assembling_links = chunk.links;
        if !chunk.last {
            return;
        }
        let stock = Stock { links: self.assembling_links, lists: std::mem::take(&mut self.assembling) };
        self.stock = Some(stock);
        self.stock_generation += 1;
        self.refresh(false);
        self.revalidate();
    }

    /// The server's answer to a `#` search.
    pub fn receive_tags(&mut self, query: String, kids: Vec<u32>) {
        let generation = match &self.tags_asked {
            Some((asked, generation)) if *asked == query => {
                let generation = *generation;
                self.tags_asked = None;
                generation
            }
            _ => self.stock_generation,
        };
        self.tags = Some((query, kids.into_iter().collect()));
        self.tags_generation = generation;
        self.refresh(false);
    }

    /// The query to ask the server about when the search is a `#` one that no answer covers (once for each query and stock).
    pub fn tags_wanted(&mut self) -> Option<String> {
        let Search::Tag(query) = Search::parse(&self.search.value()) else { return None };
        if query.is_empty() || self.stock.is_none() {
            return None;
        }
        let covered = self.tags.as_ref().is_some_and(|(q, _)| *q == query) && self.tags_generation == self.stock_generation;
        let asked = self.tags_asked.as_ref().is_some_and(|(q, g)| *q == query && *g == self.stock_generation);
        if covered || asked {
            return None;
        }
        self.tags_asked = Some((query.clone(), self.stock_generation));
        Some(query)
    }

    /// `refreshSearchResults`: what passes the search, in lists, and where they sit.
    pub fn refresh(&mut self, scroll_up: bool) {
        if scroll_up {
            self.scroll.start_with(0.0);
        }
        let Some(stock) = &self.stock else {
            self.shown = Vec::new();
            self.grid = Grid::new(Vec::new(), Vec::new());
            self.scroll.clamp(0);
            return;
        };
        let search = Search::parse(&self.search.value());
        let tag_kids = self.tags.as_ref().filter(|(q, _)| matches!(&search, Search::Tag(s) if s == q)).map(|(_, k)| k);
        self.shown = stock
            .lists
            .iter()
            .map(|list| {
                list.iter()
                    .enumerate()
                    .filter(|(_, e)| search.passes(&e.id, &|| tag_kids.is_some_and(|k| k.contains(&e.kid))))
                    .map(|(i, _)| i)
                    .collect()
            })
            .collect();
        let hidden: Vec<bool> = (0..self.shown.len()).map(|l| self.is_hidden_list(l)).collect();
        self.grid = Grid::new(self.shown.iter().map(Vec::len).collect(), hidden);
        self.scroll.clamp(self.max_scroll());
    }

    /// `revalidateOrders`: no more of a kind than the stock holds, and none of what it holds none of.
    pub fn revalidate(&mut self) {
        let Some(stock) = &self.stock else {
            self.order.items.clear();
            return;
        };
        let mut summary = super::package::Summary::<u32>::default();
        for e in stock.lists.iter().flatten() {
            summary.add(&e.kid, i64::from(e.count));
        }
        self.order.revalidate(Some(&summary));
    }

    // --- what is shown ---------------------------------------------------------------------------------------

    /// What a cell shows for `entry`: the stock less what is ordered, held down while an order is on its way.
    pub fn shown_count(&self, entry: &Entry) -> u32 {
        let mut count = entry.count;
        if count < INF {
            if let Some(limit) = self.forced.get(&entry.kid) {
                count = count.min(*limit);
            }
            if let Some((_, ordered)) = self.order.items.iter().find(|(k, _)| *k == entry.kid) {
                count = count.saturating_sub((*ordered).max(0) as u32);
            }
        }
        count
    }

    /// The entry of an order list's place, with the id it shows.
    pub fn ordered(&self, index: usize) -> Option<(&str, i32)> {
        let (kid, count) = self.order.items.get(index)?;
        let id = self.stock.as_ref()?.lists.iter().flatten().find(|e| e.kid == *kid).map(|e| e.id.as_str())?;
        Some((id, *count))
    }

    /// What the empty grid says (`getTroubleshootingMessage`).
    pub fn trouble(&self) -> &'static str {
        match &self.stock {
            None => "Checking stocks...",
            Some(stock) if stock.links == 0 => "No Packagers Linked",
            Some(_) => "No matching items found",
        }
    }

    pub fn just_sent(&self) -> bool {
        self.order.items.is_empty() && self.success_ticks > 0
    }

    // --- time ---------------------------------------------------------------------------------------------------

    /// `containerTick`. What it asks of the server: a fresh stock when the last answer is old, a `#` search's tags.
    pub fn tick(&mut self) -> Vec<Up> {
        let mut up = Vec::new();
        if !self.forced.is_empty()
            && let Some(stock) = &self.stock
        {
            let forced: Vec<(u32, u32)> = self.forced.iter().map(|(k, v)| (*k, *v)).collect();
            for (kid, limit) in forced {
                if stock.count_of(kid) <= limit {
                    self.forced.remove(&kid);
                }
            }
        }
        if self.grid.is_empty() {
            self.empty_ticks += 1;
        } else {
            self.empty_ticks = 0;
        }
        if self.success_ticks > 0 && self.order.items.is_empty() {
            self.success_ticks += 1;
        } else {
            self.success_ticks = 0;
        }
        if self.refresh_next {
            self.refresh_next = false;
            let up_top = self.move_to_top;
            self.refresh(up_top);
        }
        self.scroll.tick();
        if self.ticks_since_update < 100 {
            self.ticks_since_update += 1;
        }
        if self.ticks_since_update > REFRESH_TICKS {
            self.ticks_since_update = 0;
            up.push(Up::Refresh);
        }
        if let Some(query) = self.tags_wanted() {
            up.push(Up::Tags(query));
        }
        up
    }

    // --- the pointer -----------------------------------------------------------------------------------------

    /// `mouseClicked`.
    #[allow(clippy::too_many_arguments)]
    pub fn click(&mut self, layout: &Layout, mouse: [f32; 2], button: i32, shift: bool, control: bool, max_stack: &dyn Fn(&str) -> u32) -> Outcome {
        let mut out = Outcome { handled: true, ..Outcome::default() };
        let (lmb, rmb) = (button == 0, button == 1);
        let (mx, my) = (mouse[0] as i32, mouse[1] as i32);
        let over_search = layout.search().has(mouse);
        let over_address = layout.address().has(mouse);

        if rmb && over_search {
            self.search.set("");
            self.refresh_next = true;
            self.move_to_top = true;
            self.search.focus(true);
            self.address.focus(false);
            return out;
        }
        if self.address.focused {
            if over_address {
                return out;
            }
            self.address.focus(false);
        }
        if self.search.focused {
            if over_search {
                return out;
            }
            self.search.focus(false);
        }

        // The scroll bar's handle.
        let bar_x = layout.bar_x() - 1;
        if self.max_scroll() > 0 && lmb && mx > bar_x && mx <= bar_x + 8 && my > layout.y + 15 && my < layout.y + self.window_h - 82 {
            out.drag = true;
            return out;
        }

        // The lock, beside the search box (only at the top).
        if self.scroll.target == 0.0 && lmb && my > layout.beside_search_y() && my <= layout.beside_search_y() + 15 && self.open.admin
            && mx > layout.lock_x()
            && mx <= layout.lock_x() + 15
        {
            self.locked = !self.locked;
            out.up.push(Up::Lock(self.locked));
            out.cues.push(Cue::Click);
            return out;
        }

        // Send.
        if lmb && layout.confirm().has(mouse) {
            if let Some(up) = self.send_it() {
                out.up.push(up);
            }
            out.cues.push(Cue::Click);
            return out;
        }

        // A category header folds its list.
        let local_y = my - layout.items_y();
        if self.scroll.settled()
            && lmb
            && self.grid.headers
            && mx >= layout.items_x()
            && mx < layout.items_x() + COLS * COL_WIDTH
            && my >= layout.y + 16
            && my <= layout.y + self.window_h - 80
            && let Some(list) = self.grid.header_at(local_y, self.scroll.target)
        {
            let target = self.target_of(list);
            if target < self.open.names.len() as i32 {
                if !self.hidden.contains(&target) {
                    self.hidden.insert(target);
                    out.cues.push(Cue::Fold(true));
                } else {
                    self.hidden.remove(&target);
                    out.cues.push(Cue::Fold(false));
                }
                self.refresh_next = true;
                self.move_to_top = false;
                return out;
            }
        }

        let hovered = layout.hover(self, mouse);
        let Some(hovered) = hovered.filter(|_| lmb || rmb) else {
            // `super.mouseClicked`: the boxes take the focus.
            let (s, a) = (over_search, over_address);
            self.search.focus(s);
            self.address.focus(a && !s);
            out.handled = s || a;
            return out;
        };

        // An item of the stock or of the order.
        let (kid, stock_count, from_order) = match hovered {
            Hover::Order(i) => match self.order.items.get(i) {
                Some((kid, _)) => (*kid, self.stock.as_ref().map_or(0, |s| s.count_of(*kid)), true),
                None => return out,
            },
            Hover::Item(list, i) => match self.entry(list, i) {
                Some(e) => (e.kid, e.count, false),
                None => return out,
            },
        };
        let id = self.id_of(kid).unwrap_or_default();
        let transfer = OrderList::<u32>::click_transfer(shift, control, max_stack(&id));
        match self.order.click(&kid, stock_count, rmb, from_order, transfer) {
            Change::Added => out.cues.push(Cue::Added),
            Change::Removed => out.cues.push(Cue::Removed),
            Change::Counted | Change::None => {}
        }
        out
    }

    fn id_of(&self, kid: u32) -> Option<String> {
        self.stock.as_ref()?.lists.iter().flatten().find(|e| e.kid == kid).map(|e| e.id.clone())
    }

    /// `mouseScrolled`.
    pub fn wheel(&mut self, layout: &Layout, mouse: [f32; 2], scroll_y: f64, shift: bool, control: bool) -> Outcome {
        let mut out = Outcome { handled: true, ..Outcome::default() };
        let hovered = layout.hover(self, mouse);
        let max = self.max_scroll();
        let scrolls_list = match hovered {
            None => true,
            Some(Hover::Item(..)) => !shift && max != 0,
            Some(Hover::Order(_)) => false,
        };
        if scrolls_list {
            self.scroll.wheel(scroll_y, max);
            return out;
        }
        let (kid, stock_count) = match hovered {
            Some(Hover::Order(i)) => match self.order.items.get(i) {
                Some((kid, _)) => (*kid, self.stock.as_ref().map_or(0, |s| s.count_of(*kid))),
                None => return out,
            },
            Some(Hover::Item(list, i)) => match self.entry(list, i) {
                Some(e) => (e.kid, self.stock.as_ref().map_or(0, |s| s.count_of(e.kid))),
                None => return out,
            },
            None => return out,
        };
        match self.order.scroll(&kid, stock_count, scroll_y, control) {
            Change::Added => out.cues.push(Cue::Added),
            Change::Removed => out.cues.push(Cue::Removed),
            Change::Counted => out.cues.push(Cue::Counted),
            Change::None => {}
        }
        out
    }

    /// `mouseDragged` on the handle: the scroll follows the pointer.
    pub fn drag(&mut self, layout: &Layout, mouse_y: f32) {
        let max = self.max_scroll();
        let bar = self.bar();
        if bar.size >= bar.window_h - 2 {
            return;
        }
        let target = bar.target_for(mouse_y - layout.y as f32, max);
        self.scroll.chase(target, 0.8);
    }

    // --- the keyboard ------------------------------------------------------------------------------------------

    /// `charTyped`.
    pub fn char_typed(&mut self, c: char) -> bool {
        if self.ignore_text {
            self.ignore_text = false;
            return false;
        }
        if self.address.focused {
            self.address.insert(c);
            return true;
        }
        if self.search.focused {
            let before = self.search.value();
            let took = self.search.insert(c);
            if self.search.value() != before {
                self.refresh_next = true;
                self.move_to_top = true;
            }
            let _ = took;
            return true;
        }
        false
    }

    /// `keyPressed`, by the key's vanilla name.
    pub fn key(&mut self, key: &str, shift: bool) -> Outcome {
        let mut out = Outcome::default();
        self.ignore_text = false;
        // The chat key puts the cursor in the search box (and the letter is not typed).
        if !self.address.focused && !self.search.focused && key == "key.keyboard.t" {
            self.ignore_text = true;
            self.search.focus(true);
            out.handled = true;
            return out;
        }
        let enter = key.ends_with("enter");
        if enter && self.search.focused {
            self.search.focus(false);
            out.handled = true;
            return out;
        }
        if enter && shift {
            if let Some(up) = self.send_it() {
                out.up.push(up);
            }
            out.handled = true;
            return out;
        }
        if key == "key.keyboard.escape" {
            return out;
        }
        if self.address.focused {
            self.address.key(key);
            out.handled = true;
            return out;
        }
        if self.search.focused {
            let before = self.search.value();
            self.search.key(key);
            if self.search.value() != before {
                self.refresh_next = true;
                self.move_to_top = true;
            }
            out.handled = true;
        }
        out
    }

    // --- sending -----------------------------------------------------------------------------------------------

    /// `sendIt`: the order goes to the server, and the stock shows less of it until the next answer.
    pub fn send_it(&mut self) -> Option<Up> {
        self.revalidate();
        if self.order.items.is_empty() {
            return None;
        }
        self.forced.clear();
        if let Some(stock) = &self.stock {
            for (kid, count) in &self.order.items {
                let have = stock.count_of(*kid);
                if have >= INF {
                    continue;
                }
                self.forced.insert(*kid, have.saturating_sub((*count).max(0) as u32));
            }
        }
        let items = self.order.items.iter().map(|(k, c)| (*k, (*c).max(0) as u32)).collect();
        self.order.items.clear();
        self.ticks_since_update = 10;
        self.success_ticks = 1;
        Some(Up::Order { program: self.open.program, address: self.address.value(), items })
    }

    /// `removed()`: the address is kept and the folded categories saved.
    pub fn leave(&self) -> Up {
        Up::Leave { address: self.address.value(), hidden: self.hidden.iter().copied().collect() }
    }
}

// --- the sheets' extra blits ------------------------------------------------------------------------------------------

/// The "Request Sent!" banner behind the message: the left cap, the middle stretched over `text_width + 14` and the right cap.
pub fn banner(msg_x: i32, msg_y: i32, text_width: i32) -> Vec<Blit> {
    let w = text_width + 14;
    vec![
        art::STOCK_KEEPER_REQUEST_BANNER_L.render(msg_x - 8, msg_y - 4),
        art::STOCK_KEEPER_REQUEST_BANNER_M.stretched(msg_x, msg_y - 4, w, 16),
        art::STOCK_KEEPER_REQUEST_BANNER_R.render(msg_x + text_width + 10, msg_y - 4),
    ]
}

/// The alpha the "Send" label and the banner fade with (`justSent`): `(ticks - from) / 5`, clamped.
pub fn fade(ticks: u32, from: f32) -> f32 {
    ((ticks as f32 - from) / 5.0).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> Open {
        Open {
            ticker: [1, 2, 3],
            admin: true,
            locked: false,
            program: false,
            address: "Mine".into(),
            hidden: vec![],
            names: vec!["Ores".into(), "Wood".into()],
        }
    }

    fn chunk(entries: &[(u32, u32, &str, u32)], index: u32, last: bool) -> Chunk {
        Chunk {
            index,
            last,
            links: 2,
            entries: entries.iter().map(|(list, kid, id, count)| WireEntry { list: *list, kid: *kid, id: (*id).into(), count: *count }).collect(),
        }
    }

    fn stocked() -> Browser {
        let mut b = Browser::new(open(), 300);
        b.receive(chunk(
            &[
                (0, 1, "minecraft:iron_ingot", 500),
                (1, 2, "minecraft:oak_planks", 64),
                (2, 3, "create:cogwheel", 7),
                (2, 4, "minecraft:stick", 1200),
            ],
            0,
            true,
        ));
        b
    }

    fn layout() -> Layout {
        Layout::new([480, 300])
    }

    fn max64(_: &str) -> u32 {
        64
    }

    #[test]
    fn the_window_is_as_tall_as_whole_slices_fit() {
        // 300 - 10 = 290; (290 - 116) % 20 = 14 -> 276; 36 + 80 + 17 * 20 = 456 caps it.
        assert_eq!(window_height(300), 276);
        assert_eq!(window_height(1000), 456);
        assert_eq!((window_height(300) - 116) % 20, 0);
        let l = layout();
        assert_eq!((l.x, l.y, l.h), (127, 12, 276));
        assert_eq!(l.items_x(), 127 + 24);
        assert_eq!(l.order_y(), 12 + 276 - 72);
        assert_eq!(l.confirm(), Area { x: 127 + 143, y: 12 + 276 - 39, w: 78, h: 18 });
    }

    #[test]
    fn messages_survive_the_wire() {
        let down = [
            Down::Open(open()),
            Down::Open(Open { names: vec![], hidden: vec![-1, 0], ..open() }),
            Down::Open(Open { names: vec![String::new()], ..open() }),
            Down::Stock(chunk(&[(0, 1, "minecraft:iron_ingot", 500), (1, 9, "create:cogwheel", 7)], 3, false)),
            Down::Stock(chunk(&[], 0, true)),
            Down::Tags { query: "logs".into(), kids: vec![1, 5] },
            Down::Tags { query: "x".into(), kids: vec![] },
            Down::Close,
        ];
        for message in down {
            assert_eq!(Down::decode(&message.encode()), Some(message.clone()), "{message:?}");
        }
        let up = [
            Up::Refresh,
            Up::Order { program: true, address: "Home Base".into(), items: vec![(1, 20), (7, 3)] },
            Up::Order { program: false, address: String::new(), items: vec![] },
            Up::Lock(true),
            Up::Leave { address: "x".into(), hidden: vec![-1, 2] },
            Up::Leave { address: String::new(), hidden: vec![] },
            Up::Tags("tools".into()),
        ];
        for message in up {
            assert_eq!(Up::decode(&message.encode()), Some(message.clone()), "{message:?}");
        }
        assert_eq!(Up::decode("order"), None);
        assert_eq!(Down::decode("stock\u{1f}x"), None);
    }

    #[test]
    fn a_snapshot_arrives_in_parts_and_replaces_the_stock_at_the_last() {
        let mut b = Browser::new(open(), 300);
        assert!(b.stock.is_none());
        b.receive(chunk(&[(0, 1, "minecraft:iron_ingot", 500)], 0, false));
        assert!(b.stock.is_none());
        b.receive(chunk(&[(2, 3, "create:cogwheel", 7)], 1, true));
        let stock = b.stock.as_ref().unwrap();
        assert_eq!(stock.lists.len(), 3);
        assert_eq!(stock.lists[0].len(), 1);
        assert_eq!(stock.lists[1].len(), 0);
        assert_eq!(stock.lists[2][0].id, "create:cogwheel");
        assert_eq!(stock.links, 2);
        // The next answer replaces it.
        b.receive(chunk(&[], 0, true));
        assert!(b.stock.as_ref().unwrap().lists.iter().all(Vec::is_empty));
    }

    #[test]
    fn the_search_filters_by_name_path_namespace_and_tag() {
        let mut b = stocked();
        assert_eq!(b.shown.iter().map(Vec::len).collect::<Vec<_>>(), vec![1, 1, 2]);
        b.search.set("PLANK");
        b.refresh(true);
        assert_eq!(b.shown.iter().map(Vec::len).collect::<Vec<_>>(), vec![0, 1, 0]);
        b.search.set("cog");
        b.refresh(true);
        assert_eq!(b.shown.iter().map(Vec::len).collect::<Vec<_>>(), vec![0, 0, 1]);
        b.search.set("@create");
        b.refresh(true);
        assert_eq!(b.shown.iter().map(Vec::len).collect::<Vec<_>>(), vec![0, 0, 1]);
        b.search.set("@mine");
        b.refresh(true);
        assert_eq!(b.shown.iter().map(Vec::len).collect::<Vec<_>>(), vec![1, 1, 1]);
        // A tag search shows nothing until the server answers, then the items it names.
        b.search.set("#planks");
        b.refresh(true);
        assert!(b.grid.is_empty());
        assert_eq!(b.tags_wanted(), Some("planks".to_owned()));
        assert_eq!(b.tags_wanted(), None);
        b.receive_tags("planks".into(), vec![2]);
        assert_eq!(b.shown.iter().map(Vec::len).collect::<Vec<_>>(), vec![0, 1, 0]);
        // A new stock asks again, and the old answer still shows meanwhile.
        b.receive(chunk(&[(1, 2, "minecraft:oak_planks", 60)], 0, true));
        assert_eq!(b.shown.iter().map(Vec::len).collect::<Vec<_>>(), vec![0, 1, 0]);
        assert_eq!(b.tags_wanted(), Some("planks".to_owned()));
    }

    #[test]
    fn the_search_text_is_typed_with_the_chat_key_and_ends_with_enter() {
        let mut b = stocked();
        assert!(!b.char_typed('x'));
        assert!(b.key("key.keyboard.t", false).handled);
        // The letter that goes with the key is swallowed.
        assert!(!b.char_typed('t'));
        assert!(b.char_typed('i'));
        assert!(b.char_typed('r'));
        assert_eq!(b.search.value(), "ir");
        b.tick();
        assert_eq!(b.shown.iter().map(Vec::len).collect::<Vec<_>>(), vec![1, 0, 0]);
        assert!(b.key("key.keyboard.enter", false).handled);
        assert!(!b.search.focused);
        // Escape is the game's.
        b.search.focus(true);
        assert!(!b.key("key.keyboard.escape", false).handled);
    }

    #[test]
    fn clicks_fill_the_order_and_never_past_the_stock() {
        let mut b = stocked();
        b.tick();
        let l = layout();
        b.scroll.start_with(0.0);
        // Headers show: Ores has items, so list 0's first cell is 20 down from the items' top.
        assert!(b.grid.headers);
        let at = |list: usize, index: usize| {
            let (cx, cy) = b.grid.cell(list, index);
            [(l.items_x() + cx + 4) as f32, (l.items_y() + cy + 4) as f32]
        };
        let iron = at(0, 0);
        assert_eq!(l.hover(&b, iron), Some(Hover::Item(0, 0)));
        let out = b.click(&l, iron, 0, false, false, &max64);
        assert_eq!(out.cues, vec![Cue::Added]);
        assert_eq!(b.order.items, vec![(1, 1)]);
        // Shift adds a stack, never past what is held (500).
        b.click(&l, iron, 0, true, false, &max64);
        assert_eq!(b.order.items, vec![(1, 65)]);
        // The shown count falls by what is ordered.
        let entry = b.entry(0, 0).unwrap().clone();
        assert_eq!(b.shown_count(&entry), 500 - 65);
        // Right takes one off (a stack with shift); control moves ten.
        b.click(&l, iron, 1, false, true, &max64);
        assert_eq!(b.order.items, vec![(1, 55)]);
        // A click on the order list takes off.
        let order_cell = [(l.items_x() + 4) as f32, (l.order_y() + 4) as f32];
        assert_eq!(l.hover(&b, order_cell), Some(Hover::Order(0)));
        b.click(&l, order_cell, 0, true, false, &max64);
        assert!(b.order.items.is_empty());
        // The sixth... the tenth different kind is refused.
        for kid in 10..19 {
            b.order.items.push((kid, 1));
        }
        let out = b.click(&l, iron, 0, false, false, &max64);
        assert!(out.cues.is_empty());
        assert_eq!(b.order.items.len(), super::super::stock_ticker::ORDER_ENTRIES);
    }

    #[test]
    fn the_wheel_scrolls_the_list_or_changes_the_order() {
        let mut b = Browser::new(open(), 300);
        let many: Vec<(u32, u32, String, u32)> = (0..60).map(|i| (2, i + 1, format!("minecraft:item_{i}"), 10)).collect();
        let refs: Vec<(u32, u32, &str, u32)> = many.iter().map(|(a, b, c, d)| (*a, *b, c.as_str(), *d)).collect();
        b.receive(chunk(&refs, 0, true));
        b.tick();
        let l = layout();
        assert!(b.max_scroll() > 0);
        // Over nothing: the list scrolls.
        let nowhere = [l.items_x() as f32 - 30.0, l.items_y() as f32];
        b.wheel(&l, nowhere, -1.0, false, false);
        assert_eq!(b.scroll.target, 1.0);
        for _ in 0..10 {
            b.tick();
        }
        // Over an item with Shift: the order changes by a step (control: ten).
        let (cx, cy) = b.grid.cell(2, 0);
        let cell = [(l.items_x() + cx + 4) as f32, (l.items_y() + cy + 4 - 20) as f32];
        let hovered = l.hover(&b, cell);
        assert!(matches!(hovered, Some(Hover::Item(2, _))), "{hovered:?}");
        let before = b.scroll.target;
        let out = b.wheel(&l, cell, 1.0, true, false);
        assert_eq!(b.scroll.target, before);
        assert_eq!(out.cues, vec![Cue::Added]);
        let out = b.wheel(&l, cell, 1.0, true, true);
        assert_eq!(out.cues, vec![Cue::Counted]);
        assert_eq!(b.order.items[0].1, 10);
    }

    #[test]
    fn a_header_folds_its_category_and_the_choice_is_kept() {
        let mut b = stocked();
        b.tick();
        let l = layout();
        let header = [(l.items_x() + 4) as f32, (l.items_y() + 4) as f32];
        let out = b.click(&l, header, 0, false, false, &max64);
        assert_eq!(out.cues, vec![Cue::Fold(true)]);
        assert!(b.hidden.contains(&0));
        b.tick();
        assert!(b.grid.is_hidden(0));
        // The unsorted list folds too, by `-1`.
        let (unsorted_y, _) = (b.grid.header_y(2), 0);
        let unsorted = [(l.items_x() + 4) as f32, (l.items_y() + unsorted_y + 4) as f32];
        let out = b.click(&l, unsorted, 0, false, false, &max64);
        assert_eq!(out.cues, vec![Cue::Fold(true)]);
        assert!(b.hidden.contains(&-1));
        assert_eq!(b.leave(), Up::Leave { address: "Mine".into(), hidden: vec![-1, 0] });
        // Clicked again it opens.
        let out = b.click(&l, header, 0, false, false, &max64);
        assert_eq!(out.cues, vec![Cue::Fold(false)]);
    }

    #[test]
    fn sending_hands_the_order_over_and_holds_the_counts_down() {
        let mut b = stocked();
        b.tick();
        b.order.items = vec![(1, 100), (3, 5)];
        let up = b.send_it();
        assert_eq!(up, Some(Up::Order { program: false, address: "Mine".into(), items: vec![(1, 100), (3, 5)] }));
        assert!(b.order.items.is_empty());
        assert!(b.just_sent());
        // 500 - 100 shown until the stock catches up.
        let iron = b.entry(0, 0).unwrap().clone();
        assert_eq!(b.shown_count(&iron), 400);
        b.tick();
        assert_eq!(b.shown_count(&iron), 400);
        b.receive(chunk(&[(0, 1, "minecraft:iron_ingot", 400), (2, 3, "create:cogwheel", 2)], 0, true));
        b.tick();
        let iron = b.entry(0, 0).unwrap().clone();
        assert_eq!(b.shown_count(&iron), 400);
        assert!(b.forced.is_empty());
        // An empty order sends nothing.
        assert_eq!(b.send_it(), None);
    }

    #[test]
    fn what_the_stock_no_longer_holds_leaves_the_order() {
        let mut b = stocked();
        b.order.items = vec![(1, 100), (3, 5), (99, 4)];
        b.receive(chunk(&[(0, 1, "minecraft:iron_ingot", 30)], 0, true));
        assert_eq!(b.order.items, vec![(1, 30)]);
    }

    #[test]
    fn the_screen_asks_for_the_stock_every_sixteen_ticks_and_after_sending() {
        let mut b = stocked();
        let asked: Vec<bool> = (0..40).map(|_| b.tick().contains(&Up::Refresh)).collect();
        let at: Vec<usize> = asked.iter().enumerate().filter(|(_, a)| **a).map(|(i, _)| i).collect();
        assert_eq!(at, vec![0, 16, 32]);
        b.order.items = vec![(1, 1)];
        b.send_it();
        let sooner: Vec<bool> = (0..8).map(|_| b.tick().contains(&Up::Refresh)).collect();
        assert!(sooner[5]);
        assert!(!sooner[..5].iter().any(|x| *x));
    }

    #[test]
    fn the_lock_toggles_for_an_admin_at_the_top_only() {
        let mut b = stocked();
        b.tick();
        let l = layout();
        let lock = [(l.lock_x() + 5) as f32, (l.beside_search_y() + 5) as f32];
        let out = b.click(&l, lock, 0, false, false, &max64);
        assert_eq!(out.up, vec![Up::Lock(true)]);
        assert!(b.locked);
        let out = b.click(&l, lock, 0, false, false, &max64);
        assert_eq!(out.up, vec![Up::Lock(false)]);
        b.scroll.start_with(1.0);
        assert!(b.click(&l, lock, 0, false, false, &max64).up.is_empty());
        let mut guest = Browser::new(Open { admin: false, ..open() }, 300);
        guest.tick();
        assert!(guest.click(&l, lock, 0, false, false, &max64).up.is_empty());
    }

    #[test]
    fn what_an_empty_grid_says_depends_on_what_is_known() {
        let mut b = Browser::new(open(), 300);
        assert_eq!(b.trouble(), "Checking stocks...");
        b.receive(Chunk { index: 0, last: true, links: 0, entries: vec![] });
        assert_eq!(b.trouble(), "No Packagers Linked");
        b.receive(Chunk { index: 0, last: true, links: 3, entries: vec![] });
        assert_eq!(b.trouble(), "No matching items found");
    }

    #[test]
    fn the_cues_make_the_sounds_create_does() {
        assert_eq!(Cue::Fold(true).sounds()[0].pitch, 1.5);
        assert_eq!(Cue::Fold(false).sounds()[0].pitch, 0.675);
        assert_eq!(Cue::Added.sounds().len(), 2);
        assert_eq!(Cue::Counted.sounds()[0].event, SCROLL_VALUE);
    }

    #[test]
    fn the_banner_has_both_caps_and_a_stretched_middle() {
        let b = banner(100, 50, 40);
        assert_eq!(b[0].dst, [92.0, 46.0, 8.0, 16.0]);
        assert_eq!(b[1].dst, [100.0, 46.0, 54.0, 16.0]);
        assert_eq!(b[2].dst, [150.0, 46.0, 8.0, 16.0]);
        assert_eq!(fade(5, 5.0), 0.0);
        assert_eq!(fade(10, 5.0), 1.0);
    }

    #[test]
    fn the_grid_background_covers_the_scrolling_area_and_no_more() {
        let l = layout();
        let strips = l.grid_background();
        assert!(!strips.is_empty());
        let clip = l.clip();
        for s in &strips {
            assert!(s.dst[1] >= clip[1] && s.dst[1] + s.dst[3] <= clip[1] + clip[3]);
        }
        assert_eq!(l.background().len(), 2 + ((276 - 116) / 20) as usize);
    }
}
