//! The Toolbox's radial menu (`RadialToolboxMenu`, `ToolboxHandlerClient`, `ToolboxEquipPacket`, `ToolboxDisposeAllPacket`): which
//! toolboxes a player reaches, what state the menu opens in, where the eight compartments and the two side choices sit, which one
//! the pointer is over, what a click, the wheel, a number key and closing do, the hotbar markers of linked slots, and the text the
//! two halves speak. No game types: the glue reads the world, calls these and applies the answers.
//!
//! The wire (all text, one message per line of work):
//! - `create:toolbox_request` (client to server, empty): the toolbox key went down; the server answers with
//!   `create:toolbox_menu` (or with nothing when there is neither a toolbox in reach nor a linked slot), see [`Menu::encode`];
//! - `create:toolbox_equip` (client to server): [`Equip`], what `ToolboxEquipPacket` carries;
//! - `create:toolbox_dispose` (client to server): a block position, what `ToolboxDisposeAllPacket` carries;
//! - `create:toolbox_links` (server to client): [`encode_links`], the selected slot, which hotbar slots are linked and whether in range (Create sends
//!   the player's persistent data, `ToolboxHandler.syncData`, and the client works the range out itself).
//!
//! Known differences from Create, for the README:
//! - The server finds the toolboxes and builds the menu's contents (Create's client reads the loaded block entities itself); the
//!   toolboxes are listed nearest first (Create's client sorts them by a random per-box id, so the order was arbitrary).
//! - The wheel works when the pointer is near the middle. Create's `mouseScrolled` measures the horizontal distance with the
//!   pointer's Y, so the wheel only worked on a screen about as wide as it is tall.
//! - Item names are made from the item id (`iron_pickaxe` is "Iron Pickaxe"): a renamed or enchanted stack shows the plain name.

use super::gui_textures::Gui;
use super::gui_textures_logistics as art;
use super::toolbox::{within_range, COMPARTMENTS, RANGE};

pub const REQUEST_CHANNEL: &str = "create:toolbox_request";
pub const MENU_CHANNEL: &str = "create:toolbox_menu";
pub const EQUIP_CHANNEL: &str = "create:toolbox_equip";
pub const DISPOSE_CHANNEL: &str = "create:toolbox_dispose";
pub const LINKS_CHANNEL: &str = "create:toolbox_links";

/// `AllKeys.TOOLBELT`'s default (Left Alt), by the name `ClientHost::is_key_down` takes.
pub const KEY: &str = "key.keyboard.left.alt";
/// `ToolboxHandler.getNearest(.., 8)`.
pub const MAX_BOXES: usize = 8;
/// `ToolboxHandlerClient.COOLDOWN` after a click closes the menu.
pub const COOLDOWN: u8 = 2;
/// `RadialToolboxMenu.UNEQUIP` and `DEPOSIT`; no choice is `-1`.
pub const UNEQUIP: i32 = -5;
pub const DEPOSIT: i32 = -7;
pub const NONE: i32 = -1;
/// The hotbar.
pub const HOTBAR: usize = 9;

// --- the sheet pieces (`AllGuiTextures`, `AllIcons`), kept in `gui_textures_logistics` --------------------------------------
pub use art::{
    I_DISABLE, I_FLIP, I_REFRESH, I_TOOLBOX, TOOLBELT_EMPTY_SLOT, TOOLBELT_HOTBAR_OFF, TOOLBELT_HOTBAR_ON, TOOLBELT_INACTIVE_SLOT,
    TOOLBELT_SELECTED_OFF, TOOLBELT_SELECTED_ON, TOOLBELT_SLOT, TOOLBELT_SLOT_HIGHLIGHT,
};

// --- finding the toolboxes (`ToolboxHandler.getNearest`) --------------------------------------------------------------

/// Every block position that could hold a toolbox in reach of a player at `at`, by `ToolboxHandler.distance`.
pub fn reachable(at: [f64; 3]) -> Vec<[i32; 3]> {
    let reach = RANGE.ceil() as i32 + 1;
    let base = [at[0].floor() as i32, at[1].floor() as i32, at[2].floor() as i32];
    let mut out = Vec::new();
    for dx in -reach..=reach {
        for dy in -reach..=reach {
            for dz in -reach..=reach {
                let pos = [base[0] + dx, base[1] + dy, base[2] + dz];
                if within_range(at, pos) {
                    out.push(pos);
                }
            }
        }
    }
    out
}

/// The squared distance of `ToolboxHandler.distance`.
pub fn distance_sqr(at: [f64; 3], pos: [i32; 3]) -> f64 {
    let dx = at[0] - (f64::from(pos[0]) + 0.5);
    let dy = at[1] - f64::from(pos[1]);
    let dz = at[2] - (f64::from(pos[2]) + 0.5);
    dx * dx + dy * dy + dz * dz
}

/// Nearest first, at most [`MAX_BOXES`] (`getNearest`); ties by position so the order is stable.
pub fn nearest(at: [f64; 3], found: &[[i32; 3]]) -> Vec<[i32; 3]> {
    let mut found: Vec<[i32; 3]> = found.iter().copied().filter(|pos| within_range(at, *pos)).collect();
    found.sort_by(|a, b| distance_sqr(at, *a).total_cmp(&distance_sqr(at, *b)).then(a.cmp(b)));
    found.dedup();
    found.truncate(MAX_BOXES);
    found
}

/// `ToolboxEquipPacket.handle` and `ToolboxDisposeAllPacket.handle` refuse a box farther than the range (equal is fine).
pub fn packet_in_reach(at: [f64; 3], pos: [i32; 3]) -> bool {
    distance_sqr(at, pos) <= RANGE * RANGE
}

// --- the menu's contents --------------------------------------------------------------------------------------------

/// `RadialToolboxMenu.State`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    SelectBox,
    SelectItem,
    SelectItemUnequip,
    Detach,
}

impl State {
    fn letter(self) -> char {
        match self {
            State::SelectBox => 'B',
            State::SelectItem => 'I',
            State::SelectItemUnequip => 'U',
            State::Detach => 'D',
        }
    }
    fn from_letter(c: &str) -> Option<State> {
        Some(match c {
            "B" => State::SelectBox,
            "I" => State::SelectItem,
            "U" => State::SelectItemUnequip,
            "D" => State::Detach,
            _ => return None,
        })
    }
}

/// One compartment as the menu shows it: the item it is for (`filters`) and whether it holds any (`getStackInSlot(slot * 4)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compartment {
    pub item: Option<String>,
    pub filled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxView {
    pub pos: [i32; 3],
    pub colour: String,
    pub compartments: Vec<Compartment>,
}

impl BoxView {
    /// `ToolboxBlockEntity.getDisplayName`: the block's name.
    pub fn name(&self) -> String {
        format!("{} Toolbox", title_of(&format!("x:{}", self.colour)))
    }

    /// `AllBlocks.TOOLBOXES.get(colour)` as an item id.
    pub fn item(&self) -> String {
        format!("create:{}_toolbox", self.colour)
    }

    fn encode(&self) -> String {
        let mut out = format!("{},{},{},{}", self.pos[0], self.pos[1], self.pos[2], self.colour);
        for c in &self.compartments {
            out.push(',');
            match (&c.item, c.filled) {
                (None, _) => out.push('.'),
                (Some(id), true) => {
                    out.push('+');
                    out.push_str(id);
                }
                (Some(id), false) => {
                    out.push('-');
                    out.push_str(id);
                }
            }
        }
        out
    }

    fn decode(text: &str) -> Option<BoxView> {
        let mut parts = text.split(',');
        let pos = [parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?];
        let colour = parts.next()?.to_owned();
        if colour.is_empty() || !colour.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
            return None;
        }
        let mut compartments = Vec::new();
        for part in parts {
            let compartment = match part.chars().next()? {
                '.' if part.len() == 1 => Compartment { item: None, filled: false },
                '+' => Compartment { item: Some(part[1..].to_owned()), filled: true },
                '-' => Compartment { item: Some(part[1..].to_owned()), filled: false },
                _ => return None,
            };
            if compartment.item.as_deref().is_some_and(|id| id.is_empty() || id.contains(['|', ';', ','])) {
                return None;
            }
            compartments.push(compartment);
        }
        (compartments.len() == COMPARTMENTS).then_some(BoxView { pos, colour, compartments })
    }
}

/// What the server tells the client to open (`ToolboxHandlerClient.onKeyInput`'s choice, with the contents).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub state: State,
    /// The selected hotbar slot, which the choice will be for.
    pub hotbar: usize,
    /// `prevSlot`: the compartment the selected slot is linked to (the wheel starts there).
    pub previous: usize,
    pub selected: Option<BoxView>,
    pub boxes: Vec<BoxView>,
}

impl Menu {
    pub fn encode(&self) -> String {
        let selected = self.selected.as_ref().map_or_else(|| "-".to_owned(), BoxView::encode);
        let boxes: Vec<String> = self.boxes.iter().map(BoxView::encode).collect();
        format!("{}|{}|{}|{}|{}", self.state.letter(), self.hotbar, self.previous, selected, boxes.join(";"))
    }

    pub fn decode(text: &str) -> Option<Menu> {
        let mut parts = text.split('|');
        let state = State::from_letter(parts.next()?)?;
        let hotbar: usize = parts.next()?.parse().ok()?;
        let previous: usize = parts.next()?.parse().ok()?;
        let selected = match parts.next()? {
            "-" => None,
            other => Some(BoxView::decode(other)?),
        };
        let list = parts.next()?;
        if parts.next().is_some() || hotbar >= HOTBAR || previous >= COMPARTMENTS {
            return None;
        }
        let boxes = if list.is_empty() {
            Vec::new()
        } else {
            list.split(';').map(BoxView::decode).collect::<Option<Vec<_>>>()?
        };
        if boxes.len() > MAX_BOXES {
            return None;
        }
        // Each state needs what it draws.
        let ok = match state {
            State::SelectBox => !boxes.is_empty(),
            State::SelectItem | State::SelectItemUnequip => selected.is_some(),
            State::Detach => true,
        };
        ok.then_some(Menu { state, hotbar, previous, selected, boxes })
    }

    /// `ToolboxHandlerClient.onKeyInput`: the state to open in. `linked` is the selected slot's link, with whether its box is in
    /// reach and still there; `found` the boxes in reach, nearest first. None: nothing to show.
    pub fn choose(
        hotbar: usize,
        linked: Option<(usize, Option<BoxView>)>,
        found: Vec<BoxView>,
    ) -> Option<Menu> {
        if let Some((compartment, reachable)) = linked {
            return Some(match reachable {
                Some(selected) => Menu { state: State::SelectItemUnequip, hotbar, previous: compartment % COMPARTMENTS, selected: Some(selected), boxes: found },
                None => Menu { state: State::Detach, hotbar, previous: 0, selected: None, boxes: Vec::new() },
            });
        }
        match found.len() {
            0 => None,
            1 => Some(Menu { state: State::SelectItem, hotbar, previous: 0, selected: Some(found[0].clone()), boxes: found }),
            _ => Some(Menu { state: State::SelectBox, hotbar, previous: 0, selected: None, boxes: found }),
        }
    }
}

/// `Capitalised Words` from an id: `minecraft:iron_pickaxe` is "Iron Pickaxe".
pub fn title_of(id: &str) -> String {
    let path = id.rsplit(':').next().unwrap_or(id);
    path.rsplit('/')
        .next()
        .unwrap_or(path)
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

// --- the messages the menu sends -------------------------------------------------------------------------------------------

/// `ToolboxEquipPacket(toolboxPos, slot, hotbarSlot)`: no position unequips the hotbar slot; a negative slot is "unequip".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Equip {
    pub pos: Option<[i32; 3]>,
    pub slot: i32,
    pub hotbar: usize,
}

impl Equip {
    pub fn encode(&self) -> String {
        let pos = self.pos.map_or_else(|| "-".to_owned(), |p| format!("{},{},{}", p[0], p[1], p[2]));
        format!("{pos}|{}|{}", self.slot, self.hotbar)
    }

    pub fn decode(text: &str) -> Option<Equip> {
        let mut parts = text.split('|');
        let pos = match parts.next()? {
            "-" => None,
            other => Some(decode_pos(other)?),
        };
        let slot: i32 = parts.next()?.parse().ok()?;
        let hotbar: usize = parts.next()?.parse().ok()?;
        (parts.next().is_none() && hotbar < HOTBAR).then_some(Equip { pos, slot, hotbar })
    }
}

pub fn encode_pos(pos: [i32; 3]) -> String {
    format!("{},{},{}", pos[0], pos[1], pos[2])
}

pub fn decode_pos(text: &str) -> Option<[i32; 3]> {
    let mut parts = text.split(',');
    let pos = [parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?];
    parts.next().is_none().then_some(pos)
}

/// What closing or clicking asks of the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    Equip(Equip),
    Dispose([i32; 3]),
}

impl Message {
    pub fn channel(&self) -> &'static str {
        match self {
            Message::Equip(_) => EQUIP_CHANNEL,
            Message::Dispose(_) => DISPOSE_CHANNEL,
        }
    }
    pub fn text(&self) -> String {
        match self {
            Message::Equip(equip) => equip.encode(),
            Message::Dispose(pos) => encode_pos(*pos),
        }
    }
}

// --- the hotbar markers (`ToolboxHandlerClient.renderOverlay`) ------------------------------------------------------------

/// The selected hotbar slot, then `slot:in_range` for each linked slot: `3;0:1,3:0`.
pub fn encode_links(selected: usize, links: &[(usize, bool)]) -> String {
    let list = links.iter().map(|(slot, near)| format!("{slot}:{}", u8::from(*near))).collect::<Vec<_>>().join(",");
    format!("{selected};{list}")
}

pub fn decode_links(text: &str) -> Option<(usize, Vec<(usize, bool)>)> {
    let (selected, list) = text.split_once(';')?;
    let selected: usize = selected.parse().ok()?;
    if selected >= HOTBAR {
        return None;
    }
    if list.is_empty() {
        return Some((selected, Vec::new()));
    }
    let mut out = Vec::new();
    for part in list.split(',') {
        let (slot, near) = part.split_once(':')?;
        let slot: usize = slot.parse().ok()?;
        if slot >= HOTBAR {
            return None;
        }
        out.push((slot, match near {
            "1" => true,
            "0" => false,
            _ => return None,
        }));
    }
    Some((selected, out))
}

/// The marker piece of a linked slot and where it goes (`x = width / 2 - 90`, `y = height - 23`).
pub fn marker(slot: usize, selected: bool, in_range: bool, screen: [i32; 2]) -> (Gui, i32, i32) {
    let piece = match (in_range, selected) {
        (true, true) => TOOLBELT_SELECTED_ON,
        (true, false) => TOOLBELT_HOTBAR_ON,
        (false, true) => TOOLBELT_SELECTED_OFF,
        (false, false) => TOOLBELT_HOTBAR_OFF,
    };
    let offset = i32::from(selected);
    (piece, screen[0] / 2 - 90 + 20 * slot as i32 - offset, screen[1] - 23 + offset)
}

// --- the menu's geometry --------------------------------------------------------------------------------------------------

/// `Mth.clamp((ticksOpen + partial) / 10, 1 / 512, 1)`.
pub fn fade(ticks_open: f32) -> f32 {
    (ticks_open / 10.0).clamp(1.0 / 512.0, 1.0)
}

/// The backdrop's alpha (`BACKGROUND_COLOR` is `0x50101010`, its alpha scaled by `min(1, ticks / 20)`), as `0xAA101010`.
pub fn backdrop(ticks_open: f32) -> u32 {
    let alpha = (f32::from(0x50u8) * (ticks_open / 20.0).min(1.0)).round() as u32;
    (alpha << 24) | 0x10_1010
}

/// The top-left of ring slot `slot` from the screen's centre: `rotateZ(slot * 45 - 45)`, `translate(0, -40 + 10 (1 - fade)^2)`,
/// the rotation undone, then `translate(-12, -12)`.
pub fn ring_corner(slot: usize, fade: f32) -> [f32; 2] {
    let radius = 40.0 - 10.0 * (1.0 - fade) * (1.0 - fade);
    let angle = (slot as f32 * 45.0 - 45.0).to_radians();
    [radius * angle.sin() - 12.0, -radius * angle.cos() - 12.0]
}

/// The deposit slot's top-left: `translate(80 - 5 (1 - fade)^2, 0)`, then `(-12, -12)`.
pub fn deposit_corner(fade: f32) -> [f32; 2] {
    [80.0 - 5.0 * (1.0 - fade) * (1.0 - fade) - 12.0, -12.0]
}

/// The detach state's out-of-range slot: `translate(0, -40 + 10 (1 - fade)^2)`, then `(-12, -12)`.
pub fn detach_corner(fade: f32) -> [f32; 2] {
    [-12.0, -40.0 + 10.0 * (1.0 - fade) * (1.0 - fade) - 12.0]
}

/// Where the tip is centred: `(width / 2, height - 68)`, drawn at y - 4.
pub fn tip_at(screen: [i32; 2]) -> [i32; 2] {
    [screen[0] / 2, screen[1] - 68 - 4]
}

/// A tip shows once its alpha (`fade * 255`) is above 8.
pub fn tip_visible(fade: f32) -> bool {
    ((fade * 255.0) as i32).min(255) > 8
}

pub const GOLD: u32 = 0xFF_AA00;
pub const WHITE: u32 = 0xFF_FFFF;

/// What a ring slot draws.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    /// `TOOLBELT_EMPTY_SLOT`.
    Empty,
    /// A compartment: its item on `TOOLBELT_SLOT`, or `TOOLBELT_INACTIVE_SLOT` when it holds none.
    Item { id: String, inactive: bool, highlight: bool },
    /// A toolbox to pick.
    Box { item: String, highlight: bool },
}

/// A tip line: its text and whether it is gold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tip {
    pub text: String,
    pub gold: bool,
}

/// What a click or a key did to the menu.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub consumed: bool,
    /// The menu is closing (`onClose`), and the server is to hear these (`removed()`).
    pub close: bool,
    pub messages: Vec<Message>,
}

impl Outcome {
    fn ignored() -> Outcome {
        Outcome::default()
    }
    fn taken() -> Outcome {
        Outcome { consumed: true, ..Outcome::default() }
    }
}

/// `RadialToolboxMenu`'s own state.
#[derive(Clone, Debug)]
pub struct Radial {
    pub state: State,
    pub boxes: Vec<BoxView>,
    pub selected_box: Option<BoxView>,
    pub hotbar: usize,
    pub hovered: i32,
    pub scroll_mode: bool,
    pub scroll_slot: usize,
    done: bool,
}

impl Radial {
    pub fn new(menu: Menu) -> Radial {
        Radial {
            state: menu.state,
            boxes: menu.boxes,
            selected_box: menu.selected,
            hotbar: menu.hotbar,
            hovered: NONE,
            scroll_mode: false,
            scroll_slot: menu.previous,
            done: false,
        }
    }

    /// `renderCenterSlot`.
    pub fn centre_slot(&self) -> bool {
        self.state == State::SelectItemUnequip
    }

    /// The start of `renderWindow`: what the pointer, `(dx, dy)` from the screen's centre, is over.
    pub fn update_hover(&mut self, dx: f32, dy: f32) {
        self.hovered = NONE;
        let distance = dx * dx + dy * dy;
        if distance > 25.0 && distance < 10000.0 {
            let degrees = dy.atan2(dx).to_degrees();
            let turn = (degrees + 360.0 + 180.0 - 22.5).floor() as i32;
            self.hovered = (turn % 360) / 45;
        }
        if self.scroll_mode && distance > 150.0 {
            self.scroll_mode = false;
        }
        if self.centre_slot() && distance <= 150.0 {
            self.hovered = UNEQUIP;
        }
        if self.state == State::Detach {
            if dx > -20.0 && dx < 20.0 && dy > -80.0 && dy < -20.0 {
                self.hovered = UNEQUIP;
            }
        } else if dx > 60.0 && dx < 100.0 && dy > -20.0 && dy < 20.0 {
            self.hovered = DEPOSIT;
        }
    }

    /// The choice in force: the wheel's or the pointer's.
    pub fn current(&self) -> i32 {
        if self.scroll_mode { self.scroll_slot as i32 } else { self.hovered }
    }

    /// Whether a compartment can be chosen: it has an item and holds some (`!stackInSlot.isEmpty() && !getStackInSlot(slot * 4).isEmpty()`).
    fn usable(&self, slot: usize) -> bool {
        match self.state {
            State::SelectItem | State::SelectItemUnequip => self
                .selected_box
                .as_ref()
                .and_then(|b| b.compartments.get(slot))
                .is_some_and(|c| c.item.is_some() && c.filled),
            State::SelectBox => slot < self.boxes.len(),
            State::Detach => true,
        }
    }

    /// What ring slot `slot` draws (`renderWindow`'s loop); None in the detach state.
    pub fn cell(&self, slot: usize) -> Option<Cell> {
        let current = self.current();
        match self.state {
            State::SelectItem | State::SelectItemUnequip => {
                let compartment = self.selected_box.as_ref().and_then(|b| b.compartments.get(slot))?;
                match &compartment.item {
                    None => Some(Cell::Empty),
                    Some(id) => Some(Cell::Item {
                        id: id.clone(),
                        inactive: !compartment.filled,
                        highlight: current == slot as i32 && compartment.filled,
                    }),
                }
            }
            State::SelectBox => Some(match self.boxes.get(slot) {
                Some(b) => Cell::Box { item: b.item(), highlight: current == slot as i32 },
                None => Cell::Empty,
            }),
            State::Detach => None,
        }
    }

    /// The line under the ring, in the order `renderWindow` sets it (later ones win). `held` is the main hand's item name.
    pub fn tip(&self, held: &str) -> Option<Tip> {
        let mut tip = None;
        if self.state == State::Detach {
            tip = Some(Tip { text: "Toolbox of held item not in Range".to_owned(), gold: false });
            if !self.scroll_mode && self.hovered == UNEQUIP {
                tip = Some(Tip { text: "Stop tracking and keep item".to_owned(), gold: true });
            }
            return tip;
        }
        if !self.scroll_mode && self.hovered == DEPOSIT {
            let text = if self.state == State::SelectBox { "Return items to nearby Toolboxes" } else { "Return items to Toolbox" };
            tip = Some(Tip { text: text.to_owned(), gold: true });
        }
        let current = self.current();
        for slot in 0..COMPARTMENTS {
            if current != slot as i32 {
                continue;
            }
            match self.cell(slot) {
                Some(Cell::Item { id, highlight: true, .. }) => tip = Some(Tip { text: title_of(&id), gold: false }),
                Some(Cell::Box { highlight: true, .. }) => {
                    if let Some(b) = self.boxes.get(slot) {
                        tip = Some(Tip { text: b.name(), gold: false });
                    }
                }
                _ => {}
            }
        }
        if self.centre_slot() && !self.scroll_mode && self.hovered == UNEQUIP {
            tip = Some(Tip { text: format!("Unequip: {held}"), gold: true });
        }
        tip
    }

    /// `mouseScrolled`: only near the middle (`distance` is the pointer's squared distance from the centre). True when taken.
    pub fn scroll(&mut self, wheel: f64, distance: f32) -> bool {
        if distance > 150.0 {
            return false;
        }
        self.scroll_mode = true;
        self.scroll_slot = (((self.scroll_slot as f64 - wheel) as i32 + 8).rem_euclid(8)) as usize;
        let step = if wheel > 0.0 { 1 } else if wheel < 0.0 { -1 } else { 0 };
        for _ in 0..10 {
            if matches!(self.state, State::SelectItem | State::SelectItemUnequip) && self.usable(self.scroll_slot) {
                break;
            }
            if self.state == State::SelectBox && self.scroll_slot < self.boxes.len() {
                break;
            }
            if self.state == State::Detach {
                break;
            }
            self.scroll_slot = ((self.scroll_slot as i32 - step + 8).rem_euclid(8)) as usize;
        }
        true
    }

    /// `mouseClicked` (`button` 0 left, 1 right).
    pub fn click(&mut self, button: i32) -> Outcome {
        let selected = self.current();
        if button == 0 {
            if selected == DEPOSIT {
                return self.close();
            }
            if self.state == State::SelectBox && selected >= 0 && (selected as usize) < self.boxes.len() {
                self.state = State::SelectItem;
                self.selected_box = Some(self.boxes[selected as usize].clone());
                return Outcome::taken();
            }
            if matches!(self.state, State::Detach | State::SelectItem | State::SelectItemUnequip) && (selected == UNEQUIP || selected >= 0) {
                return self.close();
            }
        }
        if button == 1 {
            if self.state == State::SelectItem && self.boxes.len() > 1 {
                self.state = State::SelectBox;
                return Outcome::taken();
            }
            if self.state == State::SelectItemUnequip && selected == UNEQUIP {
                if self.boxes.len() > 1 {
                    let mut out = Outcome::taken();
                    if let Some(b) = &self.selected_box {
                        out.messages.push(Message::Equip(Equip { pos: Some(b.pos), slot: selected, hotbar: self.hotbar }));
                    }
                    self.state = State::SelectBox;
                    return out;
                }
                return self.close();
            }
        }
        Outcome::ignored()
    }

    /// `keyPressed` for the hotbar keys 1 to 8 (`index` 0 to 7).
    pub fn hotbar_key(&mut self, index: usize) -> Outcome {
        if index >= 8 {
            return Outcome::ignored();
        }
        match self.state {
            State::SelectItem | State::SelectItemUnequip => {
                if !self.usable(index) {
                    return Outcome::ignored();
                }
            }
            State::SelectBox => {
                if index >= self.boxes.len() {
                    return Outcome::ignored();
                }
            }
            State::Detach => {}
        }
        self.scroll_mode = true;
        self.scroll_slot = index;
        let mut out = self.click(0);
        out.consumed = true;
        out
    }

    fn close(&mut self) -> Outcome {
        Outcome { consumed: true, close: true, messages: self.finish() }
    }

    /// `removed()`: what the server is told when the menu goes away. Only the first call says anything.
    pub fn finish(&mut self) -> Vec<Message> {
        if self.done {
            return Vec::new();
        }
        self.done = true;
        let selected = self.current();
        let mut out = Vec::new();
        if selected == DEPOSIT {
            match self.state {
                State::Detach => {}
                State::SelectBox => out.extend(self.boxes.iter().map(|b| Message::Dispose(b.pos))),
                _ => out.extend(self.selected_box.iter().map(|b| Message::Dispose(b.pos))),
            }
            return out;
        }
        if self.state == State::SelectBox {
            return out;
        }
        if self.state == State::Detach {
            if selected == UNEQUIP {
                out.push(Message::Equip(Equip { pos: None, slot: selected, hotbar: self.hotbar }));
            }
            return out;
        }
        let Some(b) = &self.selected_box else { return out };
        if selected == UNEQUIP {
            out.push(Message::Equip(Equip { pos: Some(b.pos), slot: selected, hotbar: self.hotbar }));
        }
        if selected < 0 {
            return out;
        }
        if !self.usable(selected as usize) {
            return out;
        }
        out.push(Message::Equip(Equip { pos: Some(b.pos), slot: selected, hotbar: self.hotbar }));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comps(items: &[(&str, bool)]) -> Vec<Compartment> {
        let mut out: Vec<Compartment> =
            items.iter().map(|(id, filled)| Compartment { item: Some((*id).to_owned()), filled: *filled }).collect();
        out.resize(COMPARTMENTS, Compartment { item: None, filled: false });
        out
    }

    fn view(pos: [i32; 3], colour: &str, items: &[(&str, bool)]) -> BoxView {
        BoxView { pos, colour: colour.to_owned(), compartments: comps(items) }
    }

    fn one() -> Radial {
        let b = view([1, 2, 3], "red", &[("minecraft:iron_pickaxe", true), ("minecraft:torch", false), ("create:wrench", true)]);
        Radial::new(Menu::choose(4, None, vec![b]).unwrap())
    }

    #[test]
    fn nearest_is_sorted_limited_and_in_reach() {
        let at = [0.5, 64.0, 0.5];
        let found = [[5, 64, 0], [1, 64, 0], [30, 64, 0], [0, 64, 3], [-2, 64, 0]];
        assert_eq!(nearest(at, &found), vec![[1, 64, 0], [-2, 64, 0], [0, 64, 3], [5, 64, 0]]);
        let many: Vec<[i32; 3]> = (0..12).map(|i| [i, 64, 0]).collect();
        assert_eq!(nearest(at, &many).len(), MAX_BOXES);
        assert_eq!(nearest(at, &many)[0], [0, 64, 0]);
    }

    #[test]
    fn reachable_is_the_sphere_around_the_player() {
        let at = [0.5, 64.0, 0.5];
        let cells = reachable(at);
        assert!(cells.contains(&[0, 64, 0]));
        assert!(cells.contains(&[9, 64, 0]));
        assert!(!cells.contains(&[10, 64, 0]));
        assert!(!cells.contains(&[7, 71, 7]));
        assert!(cells.iter().all(|p| within_range(at, *p)));
    }

    #[test]
    fn packets_allow_exactly_the_range() {
        assert!(packet_in_reach([10.5, 64.0, 0.5], [0, 64, 0]));
        assert!(!packet_in_reach([10.6, 64.0, 0.5], [0, 64, 0]));
    }

    #[test]
    fn the_state_to_open_in() {
        let b = view([0, 0, 0], "blue", &[]);
        let c = view([5, 0, 0], "red", &[]);
        assert_eq!(Menu::choose(0, None, vec![]), None);
        assert_eq!(Menu::choose(0, None, vec![b.clone()]).unwrap().state, State::SelectItem);
        let many = Menu::choose(0, None, vec![b.clone(), c.clone()]).unwrap();
        assert_eq!((many.state, many.selected), (State::SelectBox, None));
        let linked = Menu::choose(3, Some((6, Some(c.clone()))), vec![b.clone()]).unwrap();
        assert_eq!((linked.state, linked.previous, linked.selected), (State::SelectItemUnequip, 6, Some(c)));
        assert_eq!(linked.boxes, vec![b]);
        let gone = Menu::choose(3, Some((6, None)), vec![]).unwrap();
        assert_eq!((gone.state, gone.boxes.len()), (State::Detach, 0));
    }

    #[test]
    fn menus_round_trip() {
        let b = view([-1, 70, 12], "light_blue", &[("minecraft:iron_pickaxe", true), ("create:wrench", false)]);
        let menu = Menu { state: State::SelectItemUnequip, hotbar: 8, previous: 5, selected: Some(b.clone()), boxes: vec![b.clone(), view([3, 3, 3], "red", &[])] };
        assert_eq!(Menu::decode(&menu.encode()), Some(menu));
        let detach = Menu { state: State::Detach, hotbar: 0, previous: 0, selected: None, boxes: vec![] };
        assert_eq!(Menu::decode(&detach.encode()), Some(detach));
        for bad in ["", "X|0|0|-|", "I|9|0|-|", "I|0|0|-|", "B|0|0|-|", "D|0|8|-|", "D|0|0|-|1,2,3,red", "D|0|0|-||extra"] {
            assert_eq!(Menu::decode(bad), None, "{bad}");
        }
    }

    #[test]
    fn messages_round_trip() {
        for e in [
            Equip { pos: Some([1, -2, 3]), slot: 4, hotbar: 2 },
            Equip { pos: Some([1, -2, 3]), slot: UNEQUIP, hotbar: 8 },
            Equip { pos: None, slot: UNEQUIP, hotbar: 0 },
        ] {
            assert_eq!(Equip::decode(&e.encode()), Some(e));
        }
        assert_eq!(Equip::decode("-|1|9"), None);
        assert_eq!(Equip::decode("1,2|1|1"), None);
        assert_eq!(decode_pos(&encode_pos([-5, 0, 9])), Some([-5, 0, 9]));
        assert_eq!(decode_links(&encode_links(3, &[(0, true), (7, false)])), Some((3, vec![(0, true), (7, false)])));
        assert_eq!(decode_links("2;"), Some((2, vec![])));
        assert_eq!(decode_links(""), None);
        assert_eq!(decode_links("0;9:1"), None);
        assert_eq!(decode_links("0;1:2"), None);
        assert_eq!(decode_links("9;"), None);
    }

    #[test]
    fn markers_follow_the_hotbar() {
        let (piece, x, y) = marker(2, false, true, [400, 300]);
        assert_eq!((piece, x, y), (TOOLBELT_HOTBAR_ON, 150, 277));
        let (piece, x, y) = marker(2, true, false, [400, 300]);
        assert_eq!((piece, x, y), (TOOLBELT_SELECTED_OFF, 149, 278));
    }

    #[test]
    fn hover_maps_angle_to_slot_clockwise_from_top_left() {
        let mut r = one();
        for (dx, dy, slot) in [(-30.0, -30.0, 0), (0.0, -50.0, 1), (30.0, -30.0, 2), (50.0, 0.0, 3), (30.0, 30.0, 4), (0.0, 50.0, 5), (-30.0, 30.0, 6), (-50.0, 0.0, 7)] {
            r.update_hover(dx, dy);
            assert_eq!(r.hovered, slot, "{dx},{dy}");
        }
        r.update_hover(2.0, 2.0);
        assert_eq!(r.hovered, NONE);
        r.update_hover(0.0, 120.0);
        assert_eq!(r.hovered, NONE);
    }

    #[test]
    fn deposit_zone_beats_the_slot_under_it() {
        let mut r = one();
        r.update_hover(80.0, 0.0);
        assert_eq!(r.hovered, DEPOSIT);
        r.update_hover(59.0, 0.0);
        assert_eq!(r.hovered, 3);
    }

    #[test]
    fn centre_and_detach_zones() {
        let b = view([0, 0, 0], "red", &[("minecraft:torch", true)]);
        let mut r = Radial::new(Menu::choose(0, Some((0, Some(b))), vec![]).unwrap());
        r.update_hover(5.0, 5.0);
        assert_eq!(r.hovered, UNEQUIP);
        let mut d = Radial::new(Menu::choose(0, Some((0, None)), vec![]).unwrap());
        d.update_hover(0.0, -50.0);
        assert_eq!(d.hovered, UNEQUIP);
        d.update_hover(0.0, 50.0);
        assert_ne!(d.hovered, UNEQUIP);
    }

    #[test]
    fn ring_slots_sit_on_a_circle_of_forty() {
        for slot in 0..8 {
            let [x, y] = ring_corner(slot, 1.0);
            let (cx, cy) = (x + 12.0, y + 12.0);
            assert!((cx * cx + cy * cy - 1600.0).abs() < 0.01, "{slot}");
        }
        let top = ring_corner(1, 1.0);
        assert!((top[0] + 12.0).abs() < 0.01 && (top[1] + 52.0).abs() < 0.01);
        let first = ring_corner(0, 1.0);
        assert!(first[0] < -12.0 && first[1] < -12.0);
        // Opening, the ring starts closer in.
        assert!(ring_corner(1, 0.0)[1] > ring_corner(1, 1.0)[1]);
        assert_eq!(deposit_corner(1.0), [68.0, -12.0]);
        assert_eq!(detach_corner(1.0), [-12.0, -52.0]);
    }

    #[test]
    fn fade_and_backdrop_ramp() {
        assert!((fade(0.0) - 1.0 / 512.0).abs() < 1e-6);
        assert_eq!(fade(5.0), 0.5);
        assert_eq!(fade(40.0), 1.0);
        assert_eq!(backdrop(0.0) >> 24, 0);
        assert_eq!(backdrop(10.0) >> 24, 0x28);
        assert_eq!(backdrop(30.0), 0x50_10_10_10);
        assert!(!tip_visible(0.02));
        assert!(tip_visible(0.5));
    }

    #[test]
    fn cells_show_compartments_and_highlight_filled_ones() {
        let mut r = one();
        r.update_hover(0.0, -50.0);
        assert_eq!(r.hovered, 1);
        // Slot 1 is "torch", with nothing in it: inactive, no highlight.
        assert_eq!(r.cell(1), Some(Cell::Item { id: "minecraft:torch".into(), inactive: true, highlight: false }));
        r.update_hover(-30.0, -30.0);
        assert_eq!(r.cell(0), Some(Cell::Item { id: "minecraft:iron_pickaxe".into(), inactive: false, highlight: true }));
        assert_eq!(r.cell(5), Some(Cell::Empty));
        assert_eq!(r.tip("x"), Some(Tip { text: "Iron Pickaxe".into(), gold: false }));
    }

    #[test]
    fn a_click_on_a_compartment_equips_it_on_close() {
        let mut r = one();
        r.update_hover(-30.0, -30.0);
        let out = r.click(0);
        assert!(out.close && out.consumed);
        assert_eq!(out.messages, vec![Message::Equip(Equip { pos: Some([1, 2, 3]), slot: 0, hotbar: 4 })]);
        // `removed()` after the click says nothing more.
        assert!(r.finish().is_empty());
    }

    #[test]
    fn closing_over_an_empty_compartment_sends_nothing() {
        let mut r = one();
        r.update_hover(0.0, -50.0);
        assert!(r.finish().is_empty());
        let mut r = one();
        r.update_hover(-50.0, 0.0);
        assert!(r.finish().is_empty());
    }

    #[test]
    fn closing_over_the_middle_unequips() {
        let b = view([1, 2, 3], "red", &[("minecraft:torch", true)]);
        let mut r = Radial::new(Menu::choose(6, Some((0, Some(b))), vec![]).unwrap());
        r.update_hover(0.0, 0.0);
        assert_eq!(r.finish(), vec![Message::Equip(Equip { pos: Some([1, 2, 3]), slot: UNEQUIP, hotbar: 6 })]);
        let mut d = Radial::new(Menu::choose(2, Some((0, None)), vec![]).unwrap());
        d.update_hover(0.0, -50.0);
        assert_eq!(d.finish(), vec![Message::Equip(Equip { pos: None, slot: UNEQUIP, hotbar: 2 })]);
    }

    #[test]
    fn deposit_sends_every_box_when_choosing_a_box_and_one_otherwise() {
        let a = view([0, 0, 0], "red", &[]);
        let b = view([4, 0, 0], "blue", &[]);
        let mut r = Radial::new(Menu::choose(0, None, vec![a.clone(), b.clone()]).unwrap());
        r.update_hover(80.0, 0.0);
        let out = r.click(0);
        assert_eq!(out.messages, vec![Message::Dispose([0, 0, 0]), Message::Dispose([4, 0, 0])]);
        let mut single = Radial::new(Menu::choose(0, None, vec![a]).unwrap());
        single.update_hover(80.0, 0.0);
        assert_eq!(single.finish(), vec![Message::Dispose([0, 0, 0])]);
        assert_eq!(single.tip("x"), Some(Tip { text: "Return items to Toolbox".into(), gold: true }));
    }

    #[test]
    fn choosing_a_box_then_going_back_with_the_right_button() {
        let a = view([0, 0, 0], "red", &[("minecraft:torch", true)]);
        let b = view([4, 0, 0], "blue", &[]);
        let mut r = Radial::new(Menu::choose(0, None, vec![a, b]).unwrap());
        // Slot 1 is the second box (the top).
        r.update_hover(0.0, -50.0);
        let out = r.click(0);
        assert!(out.consumed && !out.close && out.messages.is_empty());
        assert_eq!(r.state, State::SelectItem);
        assert_eq!(r.selected_box.as_ref().unwrap().pos, [4, 0, 0]);
        assert!(r.click(1).consumed);
        assert_eq!(r.state, State::SelectBox);
        // An empty slot of the box list does nothing.
        r.update_hover(-50.0, 0.0);
        assert!(!r.click(0).consumed);
        // Closing over a box sends nothing.
        r.update_hover(-30.0, -30.0);
        assert!(r.finish().is_empty());
    }

    #[test]
    fn right_click_on_the_middle_unequips_and_goes_to_the_boxes() {
        let a = view([0, 0, 0], "red", &[("minecraft:torch", true)]);
        let b = view([4, 0, 0], "blue", &[]);
        let mut r = Radial::new(Menu::choose(3, Some((0, Some(a.clone()))), vec![a.clone(), b]).unwrap());
        r.update_hover(0.0, 0.0);
        let out = r.click(1);
        assert!(out.consumed && !out.close);
        assert_eq!(out.messages, vec![Message::Equip(Equip { pos: Some([0, 0, 0]), slot: UNEQUIP, hotbar: 3 })]);
        assert_eq!(r.state, State::SelectBox);
        // With one box it closes instead.
        let mut one_box = Radial::new(Menu::choose(3, Some((0, Some(a.clone()))), vec![a]).unwrap());
        one_box.update_hover(0.0, 0.0);
        let out = one_box.click(1);
        assert!(out.close);
        assert_eq!(out.messages.len(), 1);
    }

    #[test]
    fn the_wheel_skips_compartments_that_cannot_be_chosen() {
        let mut r = one();
        // Usable: 0 (pickaxe) and 2 (wrench); 1 is empty.
        assert!(r.scroll(-1.0, 0.0));
        assert!(r.scroll_mode);
        assert_eq!(r.scroll_slot, 2);
        assert!(r.scroll(1.0, 0.0));
        assert_eq!(r.scroll_slot, 0);
        // Wrapping round the ring.
        assert!(r.scroll(1.0, 0.0));
        assert_eq!(r.scroll_slot, 2);
        // Away from the middle the wheel is not taken.
        assert!(!r.scroll(1.0, 400.0));
        // The wheel's choice wins over the pointer's.
        r.update_hover(0.0, 0.0);
        assert_eq!(r.current(), 2);
        let out = r.click(0);
        assert_eq!(out.messages, vec![Message::Equip(Equip { pos: Some([1, 2, 3]), slot: 2, hotbar: 4 })]);
    }
}

#[cfg(test)]
mod key_tests {
    use super::*;

    #[test]
    fn number_keys_pick_a_compartment_at_once() {
        let b = view_one();
        let mut r = Radial::new(Menu::choose(1, None, vec![b]).unwrap());
        // The empty compartment, and one past the ring's contents, refuse.
        assert!(!r.hotbar_key(1).consumed);
        assert!(!r.hotbar_key(5).consumed);
        assert!(!r.hotbar_key(8).consumed);
        let out = r.hotbar_key(2);
        assert!(out.consumed && out.close);
        assert_eq!(out.messages, vec![Message::Equip(Equip { pos: Some([1, 2, 3]), slot: 2, hotbar: 1 })]);
    }

    #[test]
    fn number_keys_pick_a_box_while_choosing_one() {
        let a = BoxView { pos: [0, 0, 0], colour: "red".into(), compartments: vec![Compartment { item: None, filled: false }; COMPARTMENTS] };
        let b = BoxView { pos: [4, 0, 0], colour: "blue".into(), ..a.clone() };
        let mut r = Radial::new(Menu::choose(0, None, vec![a, b]).unwrap());
        assert!(!r.hotbar_key(2).consumed);
        assert!(r.hotbar_key(1).consumed);
        assert_eq!(r.state, State::SelectItem);
        assert_eq!(r.selected_box.as_ref().unwrap().colour, "blue");
    }

    #[test]
    fn names() {
        assert_eq!(title_of("minecraft:iron_pickaxe"), "Iron Pickaxe");
        assert_eq!(title_of("create:wrench"), "Wrench");
        assert_eq!(BoxView { pos: [0; 3], colour: "light_blue".into(), compartments: vec![] }.name(), "Light Blue Toolbox");
        assert_eq!(BoxView { pos: [0; 3], colour: "brown".into(), compartments: vec![] }.item(), "create:brown_toolbox");
    }

    fn view_one() -> BoxView {
        let mut compartments = vec![Compartment { item: None, filled: false }; COMPARTMENTS];
        compartments[0] = Compartment { item: Some("minecraft:iron_pickaxe".into()), filled: true };
        compartments[1] = Compartment { item: Some("minecraft:torch".into()), filled: false };
        compartments[2] = Compartment { item: Some("create:wrench".into()), filled: true };
        BoxView { pos: [1, 2, 3], colour: "red".into(), compartments }
    }
}
