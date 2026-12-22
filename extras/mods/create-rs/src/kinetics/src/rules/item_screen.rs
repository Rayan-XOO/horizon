//! The screens of items with ghost slots: the List Filter, Attribute Filter, Package Filter and Linked Controller
//! (`FilterScreen`, `AttributeFilterScreen`, `PackageFilterScreen`, `LinkedControllerScreen`, their menus
//! `AbstractFilterMenu`, `GhostItemMenu`, and `FilterScreenPacket`). Everything the screens decide without the game: where
//! each widget sits, what a click on a ghost slot does, what the screen shows (`View`) and what it says back (`Edit`),
//! with the text codecs the two halves speak over `create:item_screen_*`.
//!
//! Known differences from Create, for the README:
//! - A mod screen cannot hold the player's real inventory, so the lower pane is a picture of it: the server sends the 36
//!   slots (item and count) and a click on one of them picks a COPY up on the cursor (nothing leaves the inventory). A click
//!   on a ghost slot with a copy on the cursor sets the slot to one of that item (components included: the server reads the
//!   real stack), a click with nothing on the cursor empties it; Shift-click on an inventory slot is `quickMoveStack`.
//!   Stacks are never moved, so the menu's drag, double-click and throw clicks have no meaning here.
//! - The selector of the Attribute Filter steps through the item's attributes with the wheel (clamped, as `ScrollInput`),
//!   the server lists them (it is the one that can ask the game about tags and recipes).
//! - The English texts are Create's own (`gui.filter.*`, `gui.attribute_filter.*`), written out here.

use super::filter::Mode;
use super::gui_textures::Gui;
use super::gui_textures_screens as art;
use super::trains::station_screen::Rect;

/// The unit separator between a message's fields; the record separator between a list's entries; the group separator inside one.
pub const SEP: char = '\u{1f}';
pub const LIST_SEP: char = '\u{1e}';
pub const PART_SEP: char = '\u{1d}';

/// The server opens the screen (kind, view), updates it, and closes it; the client's edits come back on the last.
pub const OPEN_CHANNEL: &str = "create:item_screen_open";
pub const VIEW_CHANNEL: &str = "create:item_screen_view";
pub const CLOSE_CHANNEL: &str = "create:item_screen_close";
pub const EDIT_CHANNEL: &str = "create:item_screen_edit";

/// `AddressEditBox.setMaxLength(25)`.
pub const ADDRESS_LENGTH: usize = 25;
/// A stack in the player's inventory pane.
pub const INVENTORY_SLOTS: usize = 36;

/// The items that have a screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    List,
    Attribute,
    Package,
    Controller,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::List, Kind::Attribute, Kind::Package, Kind::Controller];

    pub fn id(self) -> &'static str {
        match self {
            Kind::List => "list",
            Kind::Attribute => "attribute",
            Kind::Package => "package",
            Kind::Controller => "controller",
        }
    }

    pub fn from_id(id: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.id() == id)
    }

    pub fn for_item(item: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.item() == item)
    }

    pub fn item(self) -> &'static str {
        match self {
            Kind::List => "create:filter",
            Kind::Attribute => "create:attribute_filter",
            Kind::Package => "create:package_filter",
            Kind::Controller => "create:linked_controller",
        }
    }

    /// The menu's title (the item's name).
    pub fn title(self) -> &'static str {
        match self {
            Kind::List => "List Filter",
            Kind::Attribute => "Attribute Filter",
            Kind::Package => "Package Filter",
            Kind::Controller => "Linked Controller",
        }
    }

    /// `getTitleColor`.
    pub fn title_color(self) -> u32 {
        match self {
            Kind::List => 0x303030,
            Kind::Attribute | Kind::Controller => 0x592424,
            Kind::Package => 0x3D3C48,
        }
    }

    pub fn background(self) -> Gui {
        match self {
            Kind::List => art::FILTER,
            Kind::Attribute => art::ATTRIBUTE_FILTER,
            Kind::Package => art::PACKAGE_FILTER,
            Kind::Controller => art::LINKED_CONTROLLER,
        }
    }

    /// `setWindowSize` (the background and the player inventory under it).
    pub fn window(self) -> (i32, i32) {
        let bg = self.background();
        (bg.w.max(art::PLAYER_INVENTORY.w), bg.h + 4 + art::PLAYER_INVENTORY.h)
    }

    /// `setWindowOffset`.
    pub fn offset(self) -> (i32, i32) {
        match self {
            Kind::List => (-11, 5),
            Kind::Attribute | Kind::Package => (-11, 7),
            Kind::Controller => (1, 0),
        }
    }

    /// `addPlayerSlots(x, y)` of the menu: where the player inventory's first slot is, from the window's corner.
    pub fn inventory_slots_at(self) -> (i32, i32) {
        match self {
            Kind::List => (38, 121),
            Kind::Attribute => (51, 107),
            Kind::Package => (40, 101),
            Kind::Controller => (8, 131),
        }
    }

    /// The ghost slots (`addFilterSlots`, `LinkedControllerMenu.addSlots`).
    pub fn ghost_count(self) -> usize {
        match self {
            Kind::List => 18,
            Kind::Attribute => 2,
            Kind::Package => 0,
            Kind::Controller => 12,
        }
    }

    /// Where ghost slot `i` is, from the window's corner.
    pub fn ghost_at(self, i: usize) -> (i32, i32) {
        match self {
            Kind::List => (23 + (i % 9) as i32 * 18, 25 + (i / 9) as i32 * 18),
            Kind::Attribute => [(16, 27), (16, 62)][i.min(1)],
            Kind::Package => (0, 0),
            Kind::Controller => {
                let (column, row) = ((i / 2) as i32, (i % 2) as i32);
                (12 + column * 24 + if column > 3 { 11 } else { 0 }, 34 + row * 18)
            }
        }
    }

    /// `allowRepeats`: a Linked Controller may bind one item twice.
    pub fn allow_repeats(self) -> bool {
        self == Kind::Controller
    }

    /// The Attribute Filter's second slot is the "Selected Tags" name tag: nothing can be put in it.
    pub fn ghost_editable(self, i: usize) -> bool {
        i < self.ghost_count() && !(self == Kind::Attribute && i == 1)
    }
}

/// Where a screen sits and what is where (`init`, `setWindowSize`, `getLeftOfCentered`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub kind: Kind,
    pub left: i32,
    pub top: i32,
}

impl Layout {
    pub fn new(kind: Kind, screen: [i32; 2]) -> Layout {
        let (w, h) = kind.window();
        let (ox, oy) = kind.offset();
        Layout { kind, left: (screen[0] - w) / 2 + ox, top: (screen[1] - h) / 2 + oy }
    }

    pub fn corner(&self) -> (i32, i32) {
        (self.left, self.top)
    }

    /// `renderPlayerInventory(graphics, getLeftOfCentered(176), topPos + background.height + 4)`.
    pub fn inventory_texture(&self) -> (i32, i32) {
        let (w, _) = self.kind.window();
        let (ox, _) = self.kind.offset();
        (self.left - ox + (w - art::PLAYER_INVENTORY.w) / 2, self.top + self.kind.background().h + 4)
    }

    /// The slot of the player inventory pane at the window-relative `(x, y)`: hotbar 0 to 8, then the rows from 9.
    pub fn inventory_slot_origin(slot: usize, kind: Kind) -> (i32, i32) {
        let (x, y) = kind.inventory_slots_at();
        if slot < 9 {
            (x + slot as i32 * 18, y + 58)
        } else {
            let n = slot - 9;
            (x + (n % 9) as i32 * 18, y + (n / 9) as i32 * 18)
        }
    }

    pub fn inventory_slot_at(&self, mouse: [f32; 2]) -> Option<usize> {
        (0..INVENTORY_SLOTS).find(|slot| {
            let (x, y) = Layout::inventory_slot_origin(*slot, self.kind);
            Rect::new(x, y, 16, 16).contains(self.left, self.top, mouse)
        })
    }

    pub fn ghost_slot_at(&self, mouse: [f32; 2]) -> Option<usize> {
        (0..self.kind.ghost_count()).find(|i| {
            let (x, y) = self.kind.ghost_at(*i);
            Rect::new(x, y, 16, 16).contains(self.left, self.top, mouse)
        })
    }

    /// `resetButton` and `confirmButton` (`I_TRASH`, `I_CONFIRM`), 18 x 18.
    pub fn reset_button(&self) -> Rect {
        let bg = self.kind.background();
        Rect::new(bg.w - 62, bg.h - 24, 18, 18)
    }

    pub fn confirm_button(&self) -> Rect {
        let bg = self.kind.background();
        Rect::new(bg.w - 33, bg.h - 24, 18, 18)
    }

    /// The held item drawn big beside the window (`GuiGameElement.of(contentHolder).at(..).scale(..)`): where and how large.
    pub fn held_item(&self) -> ([i32; 2], f32) {
        let bg = self.kind.background();
        match self.kind {
            Kind::Controller => ([self.left + bg.w - 4, self.top + bg.h - 56], 80.0),
            _ => ([self.left + bg.w + 8, self.top + bg.h - 52], 64.0),
        }
    }
}

/// The mode buttons of a filter screen, in the order `getTooltipButtons` lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Blacklist,
    Whitelist,
    Respect,
    Ignore,
    WhitelistOr,
    WhitelistAnd,
    Add,
    AddInverted,
}

impl Button {
    pub fn of(kind: Kind) -> &'static [Button] {
        match kind {
            Kind::List => &[Button::Blacklist, Button::Whitelist, Button::Respect, Button::Ignore],
            Kind::Attribute => &[Button::Blacklist, Button::WhitelistAnd, Button::WhitelistOr, Button::Add, Button::AddInverted],
            _ => &[],
        }
    }

    pub fn at(self, kind: Kind) -> Rect {
        let (x, y) = match (kind, self) {
            (Kind::List, Button::Blacklist) => (18, 75),
            (Kind::List, Button::Whitelist) => (36, 75),
            (Kind::List, Button::Respect) => (60, 75),
            (Kind::List, Button::Ignore) => (78, 75),
            (_, Button::WhitelistOr) => (38, 61),
            (_, Button::WhitelistAnd) => (56, 61),
            (_, Button::Blacklist) => (74, 61),
            (_, Button::Add) => (182, 26),
            (_, Button::AddInverted) => (200, 26),
            _ => (0, 0),
        };
        Rect::new(x, y, 18, 18)
    }

    pub fn icon(self) -> Gui {
        match self {
            Button::Blacklist => art::I_BLACKLIST,
            Button::Whitelist => art::I_WHITELIST,
            Button::Respect => art::I_RESPECT_NBT,
            Button::Ignore => art::I_IGNORE_NBT,
            Button::WhitelistOr => art::I_WHITELIST_OR,
            Button::WhitelistAnd => art::I_WHITELIST_AND,
            Button::Add => art::I_ADD,
            Button::AddInverted => art::I_ADD_INVERTED_ATTRIBUTE,
        }
    }

    /// The tooltip's title (`gui.filter.*`, `gui.attribute_filter.*`).
    pub fn name(self, kind: Kind) -> &'static str {
        match (kind, self) {
            (_, Button::Whitelist) => "Allow-List",
            (Kind::List, Button::Blacklist) => "Deny-List",
            (_, Button::Blacklist) => "Deny-List",
            (_, Button::Respect) => "Respect Data",
            (_, Button::Ignore) => "Ignore Data",
            (_, Button::WhitelistOr) => "Allow-List (Any)",
            (_, Button::WhitelistAnd) => "Allow-List (All)",
            (_, Button::Add) => "Add Attribute to List",
            (_, Button::AddInverted) => "Add opposite Attribute to List",
        }
    }

    /// The text shown while Shift is held (`*.description`); none for the add buttons.
    pub fn description(self, kind: Kind) -> Option<&'static str> {
        Some(match (kind, self) {
            (_, Button::Whitelist) => "Items pass if they match any of the above. An empty Allow-List rejects everything.",
            (Kind::List, Button::Blacklist) => "Items pass if they don't match any of the above. An empty Deny-List accepts everything.",
            (_, Button::Blacklist) => "Items pass if they have none of the selected attributes.",
            (_, Button::Respect) => "Items only match if their durability, enchantments and other attributes also match.",
            (_, Button::Ignore) => "Items match regardless of their durability, enchantments and other attributes.",
            (_, Button::WhitelistOr) => "Items pass if they have any of the selected attributes.",
            (_, Button::WhitelistAnd) => "Items pass if they have all of the selected attributes.",
            _ => return None,
        })
    }

    /// `isButtonEnabled` is false for the button of the current setting, which `handleIndicators` paints green.
    pub fn is_current(self, view: &View) -> bool {
        match self {
            Button::Blacklist if view.kind == Kind::List => view.blacklist,
            Button::Whitelist => !view.blacklist,
            Button::Respect => view.respect_nbt,
            Button::Ignore => !view.respect_nbt,
            Button::Blacklist => view.mode == Mode::Blacklist,
            Button::WhitelistOr => view.mode == Mode::WhitelistDisj,
            Button::WhitelistAnd => view.mode == Mode::WhitelistConj,
            Button::Add | Button::AddInverted => false,
        }
    }

    /// What clicking it says.
    pub fn edit(self, view: &View, selector: usize) -> Option<Edit> {
        Some(match self {
            Button::Blacklist if view.kind == Kind::List => Edit::Blacklist(true),
            Button::Whitelist => Edit::Blacklist(false),
            Button::Respect => Edit::Respect(true),
            Button::Ignore => Edit::Respect(false),
            Button::Blacklist => Edit::AttributeMode(Mode::Blacklist),
            Button::WhitelistOr => Edit::AttributeMode(Mode::WhitelistDisj),
            Button::WhitelistAnd => Edit::AttributeMode(Mode::WhitelistConj),
            Button::Add => view.can_add(selector).then_some(Edit::AddAttribute { index: selector as u16, inverted: false })?,
            Button::AddInverted => view.can_add(selector).then_some(Edit::AddAttribute { index: selector as u16, inverted: true })?,
        })
    }
}

/// The Attribute Filter's selector (`SelectionScrollInput(x + 39, y + 26, 137, 18)`) and its label.
pub const SELECTOR: Rect = Rect::new(39, 26, 137, 18);
pub const SELECTOR_LABEL: (i32, i32) = (43, 31);
pub const SELECTOR_LABEL_WIDTH: i32 = 112;
/// The Package Filter's address box and the package drawn beside it.
pub const ADDRESS_BOX: Rect = Rect::new(44, 28, 129, 9);
pub const PACKAGE_AT: (i32, i32) = (16, 23);

/// What the Attribute Filter shows for its second slot: the "Selected Tags" name tag.
pub const SELECTED_ITEM: &str = "minecraft:name_tag";

/// An attribute in the filter: its text as listed (with "not" if inverted), the text without it, and whether inverted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selected {
    pub label: String,
    pub base: String,
    pub inverted: bool,
}

/// What the screen shows: the item's saved settings, the ghost slots and the player's inventory.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub kind: Kind,
    /// The held item (drawn large beside the window).
    pub held: String,
    /// The ghost slots' items (the Attribute Filter's reference item is slot 0; its slot 1 isn't kept here).
    pub ghosts: Vec<Option<String>>,
    pub blacklist: bool,
    pub respect_nbt: bool,
    pub mode: Mode,
    pub selected: Vec<Selected>,
    /// The attributes of the reference item, in text, in the order the selector steps through.
    pub options: Vec<String>,
    pub address: String,
    pub inventory: Vec<Option<(String, u32)>>,
}

impl View {
    pub fn new(kind: Kind) -> View {
        View {
            kind,
            held: kind.item().to_owned(),
            ghosts: vec![None; kind.ghost_count()],
            blacklist: false,
            respect_nbt: false,
            mode: Mode::WhitelistDisj,
            selected: Vec::new(),
            options: Vec::new(),
            address: String::new(),
            inventory: vec![None; INVENTORY_SLOTS],
        }
    }

    /// Whether an attribute option can be added (`add.active`): there is one at `index` and it isn't selected yet.
    pub fn can_add(&self, index: usize) -> bool {
        self.options.get(index).is_some_and(|label| !self.selected.iter().any(|s| &s.base == label))
    }

    /// The item shown in ghost slot `i`: for the Attribute Filter's second slot, the name tag.
    pub fn shown(&self, i: usize) -> Option<&str> {
        if self.kind == Kind::Attribute && i == 1 {
            return Some(SELECTED_ITEM);
        }
        self.ghosts.get(i).and_then(|g| g.as_deref())
    }

    /// The count on the "Selected Tags" name tag.
    pub fn selected_count(&self) -> usize {
        self.selected.len()
    }

    /// The item of inventory slot `slot`, for picking it up.
    pub fn inventory_item(&self, slot: usize) -> Option<&str> {
        self.inventory.get(slot).and_then(|s| s.as_ref()).map(|(id, _)| id.as_str())
    }

    /// An edit as the screen shows it at once; the server's answer replaces the view when it differs.
    pub fn apply(&mut self, edit: &Edit) {
        match edit {
            Edit::SetGhost { slot, from } => {
                let item = from.as_ref().map(|(_, id)| id.as_str());
                if set_ghost(self.kind, &mut self.ghosts, *slot as usize, item) && self.kind == Kind::Attribute {
                    // The server lists the new item's attributes.
                    self.options.clear();
                }
            }
            Edit::Blacklist(on) => self.blacklist = *on,
            Edit::Respect(on) => self.respect_nbt = *on,
            Edit::AttributeMode(mode) => self.mode = *mode,
            Edit::Clear => match self.kind {
                Kind::List | Kind::Controller => self.ghosts.iter_mut().for_each(|g| *g = None),
                Kind::Attribute => self.selected.clear(),
                Kind::Package => self.address.clear(),
            },
            Edit::AddAttribute { index, inverted } => {
                if let Some(label) = self.options.get(*index as usize).cloned().filter(|_| self.can_add(*index as usize)) {
                    let text = if *inverted { format!("Not {label}") } else { label.clone() };
                    self.selected.push(Selected { label: text, base: label, inverted: *inverted });
                }
            }
            Edit::Address(text) => self.address = text.chars().take(ADDRESS_LENGTH).collect(),
            Edit::Close => {}
        }
    }

    pub fn encode(&self) -> String {
        let join = |items: Vec<String>| items.join(&LIST_SEP.to_string());
        let ghosts = join(self.ghosts.iter().map(|g| g.clone().unwrap_or_default()).collect());
        let selected = join(
            self.selected
                .iter()
                .map(|s| format!("{}{PART_SEP}{}{PART_SEP}{}", s.label, s.base, u8::from(s.inverted)))
                .collect(),
        );
        let inventory = join(
            self.inventory
                .iter()
                .map(|s| s.as_ref().map(|(id, n)| format!("{id}*{n}")).unwrap_or_default())
                .collect(),
        );
        let flags = format!("{}{}", u8::from(self.blacklist), u8::from(self.respect_nbt));
        [
            self.kind.id().to_owned(),
            self.held.clone(),
            ghosts,
            flags,
            self.mode.name().to_owned(),
            selected,
            join(self.options.clone()),
            inventory,
            self.address.clone(),
        ]
        .join(&SEP.to_string())
    }

    pub fn decode(text: &str) -> Option<View> {
        let mut parts = text.splitn(9, SEP);
        let kind = Kind::from_id(parts.next()?)?;
        let held = parts.next()?.to_owned();
        let list = |s: &str| -> Vec<String> { if s.is_empty() { Vec::new() } else { s.split(LIST_SEP).map(str::to_owned).collect() } };
        let mut ghosts: Vec<Option<String>> =
            parts.next()?.split(LIST_SEP).map(|g| (!g.is_empty()).then(|| g.to_owned())).collect();
        ghosts.resize(kind.ghost_count(), None);
        let flags = parts.next()?;
        let mode = Mode::from_name(parts.next()?)?;
        let selected = list(parts.next()?)
            .into_iter()
            .filter_map(|entry| {
                let mut p = entry.split(PART_SEP);
                Some(Selected { label: p.next()?.to_owned(), base: p.next()?.to_owned(), inverted: p.next()? == "1" })
            })
            .collect();
        let options = list(parts.next()?);
        let mut inventory: Vec<Option<(String, u32)>> = parts
            .next()?
            .split(LIST_SEP)
            .map(|s| {
                let (id, n) = s.split_once('*')?;
                Some((id.to_owned(), n.parse().ok()?))
            })
            .collect();
        inventory.resize(INVENTORY_SLOTS, None);
        Some(View {
            kind,
            held,
            ghosts,
            blacklist: flags.starts_with('1'),
            respect_nbt: flags.ends_with('1'),
            mode,
            selected,
            options,
            address: parts.next()?.to_owned(),
            inventory,
        })
    }
}

/// `GhostItemMenu.clicked` on a ghost slot: with an item on the cursor the slot becomes one of it, without it empties.
/// False when nothing changed or the slot can't be edited.
pub fn set_ghost(kind: Kind, ghosts: &mut [Option<String>], slot: usize, item: Option<&str>) -> bool {
    if !kind.ghost_editable(slot) || slot >= ghosts.len() {
        return false;
    }
    let new = item.map(str::to_owned);
    if ghosts[slot] == new {
        return false;
    }
    ghosts[slot] = new;
    true
}

/// `quickMoveStack` of an inventory slot holding `item`: the ghost slot it goes to. A list stops at the first slot that
/// already holds the item unless repeats are allowed (`allowRepeats`); the Attribute Filter always sets its reference slot.
pub fn quick_move(kind: Kind, ghosts: &[Option<String>], item: &str) -> Option<usize> {
    match kind {
        Kind::Attribute => Some(0),
        Kind::Package => None,
        Kind::List | Kind::Controller => {
            for (i, ghost) in ghosts.iter().enumerate() {
                if !kind.allow_repeats() && ghost.as_deref() == Some(item) {
                    return None;
                }
                if ghost.is_none() {
                    return Some(i);
                }
            }
            None
        }
    }
}

/// What a click on the screen's slots does, given what is on the cursor (`carried`: an inventory slot) and Shift.
/// Returns the edit to send (if any) and the new cursor.
pub fn click_slots(
    view: &View,
    layout: &Layout,
    mouse: [f32; 2],
    carried: Option<usize>,
    shift: bool,
) -> (Option<Edit>, Option<usize>) {
    if let Some(slot) = layout.inventory_slot_at(mouse) {
        let Some(item) = view.inventory_item(slot) else {
            return (None, None);
        };
        if shift {
            let target = quick_move(view.kind, &view.ghosts, item);
            let edit = target.map(|t| Edit::SetGhost { slot: t as u8, from: Some((slot as u8, item.to_owned())) });
            return (edit, carried);
        }
        // Picking the same one up again puts it down.
        return (None, if carried == Some(slot) { None } else { Some(slot) });
    }
    if let Some(slot) = layout.ghost_slot_at(mouse) {
        if !view.kind.ghost_editable(slot) {
            return (None, carried);
        }
        let from = carried.and_then(|c| view.inventory_item(c).map(|id| (c as u8, id.to_owned())));
        let edit = match (&from, &view.ghosts[slot]) {
            (Some((_, id)), Some(have)) if id == have => None,
            (None, None) => None,
            _ => Some(Edit::SetGhost { slot: slot as u8, from }),
        };
        return (edit, carried);
    }
    (None, carried)
}

/// What the screen says (`FilterScreenPacket`, `ClearPacket`, the menu's clicks).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Ghost slot `slot` becomes a copy of the stack in inventory slot `from.0` (which must be the item `from.1`), or empties.
    SetGhost { slot: u8, from: Option<(u8, String)> },
    Blacklist(bool),
    Respect(bool),
    AttributeMode(Mode),
    Clear,
    AddAttribute { index: u16, inverted: bool },
    Address(String),
    Close,
}

impl Edit {
    pub fn encode(&self) -> String {
        let fields: Vec<String> = match self {
            Edit::SetGhost { slot, from: Some((inv, id)) } => vec!["g".into(), slot.to_string(), inv.to_string(), id.clone()],
            Edit::SetGhost { slot, from: None } => vec!["g".into(), slot.to_string()],
            Edit::Blacklist(on) => vec!["b".into(), u8::from(*on).to_string()],
            Edit::Respect(on) => vec!["r".into(), u8::from(*on).to_string()],
            Edit::AttributeMode(mode) => vec!["m".into(), mode.name().into()],
            Edit::Clear => vec!["c".into()],
            Edit::AddAttribute { index, inverted } => vec!["a".into(), index.to_string(), u8::from(*inverted).to_string()],
            Edit::Address(text) => vec!["t".into(), text.clone()],
            Edit::Close => vec!["x".into()],
        };
        fields.join(&SEP.to_string())
    }

    pub fn decode(text: &str) -> Option<Edit> {
        let mut parts = text.splitn(4, SEP);
        let tag = parts.next()?;
        let flag = |p: Option<&str>| p.map(|s| s == "1");
        Some(match tag {
            "g" => {
                let slot = parts.next()?.parse().ok()?;
                let from = match (parts.next(), parts.next()) {
                    (Some(inv), Some(id)) if !id.is_empty() => Some((inv.parse().ok()?, id.to_owned())),
                    _ => None,
                };
                Edit::SetGhost { slot, from }
            }
            "b" => Edit::Blacklist(flag(parts.next())?),
            "r" => Edit::Respect(flag(parts.next())?),
            "m" => Edit::AttributeMode(Mode::from_name(parts.next()?)?),
            "c" => Edit::Clear,
            "a" => {
                let index = parts.next()?.parse().ok()?;
                Edit::AddAttribute { index, inverted: flag(parts.next())? }
            }
            "t" => Edit::Address(parts.next().unwrap_or("").chars().filter(|c| !c.is_control()).take(ADDRESS_LENGTH).collect()),
            "x" => Edit::Close,
            _ => return None,
        })
    }
}

/// `SelectionScrollInput`'s wheel: one option on, clamped to the list.
pub fn scroll_selector(current: usize, count: usize, forward: bool) -> usize {
    if count == 0 {
        return 0;
    }
    let next = if forward { current + 1 } else { current.saturating_sub(1) };
    next.min(count - 1)
}

/// The linked controller's tooltip line for a frequency slot (`linked_controller.frequency_slot_1/2`).
pub fn frequency_line(slot: usize) -> String {
    let key = super::linked_controller::KEY_LABELS.get(slot / 2).copied().unwrap_or("?");
    format!("Frequency #{} for [{}]", slot % 2 + 1, key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view_with(kind: Kind) -> View {
        let mut view = View::new(kind);
        view.inventory[0] = Some(("minecraft:iron_ingot".into(), 12));
        view.inventory[9] = Some(("minecraft:apple".into(), 1));
        view
    }

    #[test]
    fn the_windows_are_placed_as_create_places_them() {
        // The List Filter: 214 x 211, offset (-11, 5), on a 640 x 360 screen.
        let layout = Layout::new(Kind::List, [640, 360]);
        assert_eq!(layout.corner(), ((640 - 214) / 2 - 11, (360 - 211) / 2 + 5));
        // `getLeftOfCentered(176)`: the player inventory sits 19 to the right of the window's own left, 103 down.
        assert_eq!(layout.inventory_texture(), (layout.left + 11 + 19, layout.top + 103));
        // Its slot 0 is the texture's own 8 and 18 further: the menu's (38, 121).
        let (x, y) = layout.inventory_texture();
        assert_eq!(Kind::List.inventory_slots_at(), (x + 8 - layout.left, y + 18 - layout.top));
    }

    #[test]
    fn every_kind_puts_its_slots_on_the_inventory_texture() {
        for kind in Kind::ALL {
            let layout = Layout::new(kind, [800, 450]);
            let (x, y) = layout.inventory_texture();
            let (sx, sy) = kind.inventory_slots_at();
            assert_eq!((layout.left + sx, layout.top + sy), (x + 8, y + 18), "{kind:?}");
        }
    }

    #[test]
    fn inventory_slots_are_three_rows_and_a_hotbar() {
        let layout = Layout::new(Kind::Package, [640, 360]);
        let (x, y) = Kind::Package.inventory_slots_at();
        assert_eq!(Layout::inventory_slot_origin(9, Kind::Package), (x, y));
        assert_eq!(Layout::inventory_slot_origin(35, Kind::Package), (x + 8 * 18, y + 36));
        assert_eq!(Layout::inventory_slot_origin(0, Kind::Package), (x, y + 58));
        let at = [(layout.left + x + 3) as f32, (layout.top + y + 58 + 3) as f32];
        assert_eq!(layout.inventory_slot_at(at), Some(0));
        assert_eq!(layout.inventory_slot_at([0.0, 0.0]), None);
    }

    #[test]
    fn the_list_filter_has_two_rows_of_nine() {
        assert_eq!(Kind::List.ghost_at(0), (23, 25));
        assert_eq!(Kind::List.ghost_at(8), (23 + 8 * 18, 25));
        assert_eq!(Kind::List.ghost_at(17), (23 + 8 * 18, 43));
    }

    #[test]
    fn the_controller_pairs_its_slots_by_key_with_a_gap_after_the_fourth() {
        // Column 0: slots 0 and 1; the fifth key (column 4) is 11 further out.
        assert_eq!(Kind::Controller.ghost_at(0), (12, 34));
        assert_eq!(Kind::Controller.ghost_at(1), (12, 52));
        assert_eq!(Kind::Controller.ghost_at(6), (12 + 3 * 24, 34));
        assert_eq!(Kind::Controller.ghost_at(8), (12 + 4 * 24 + 11, 34));
        assert_eq!(Kind::Controller.ghost_at(11), (12 + 5 * 24 + 11, 52));
        assert_eq!(frequency_line(3), "Frequency #2 for [S]");
    }

    #[test]
    fn a_click_sets_a_copy_and_an_empty_cursor_clears() {
        let mut view = view_with(Kind::List);
        let layout = Layout::new(Kind::List, [640, 360]);
        let inv = |slot: usize| {
            let (x, y) = Layout::inventory_slot_origin(slot, Kind::List);
            [(layout.left + x + 1) as f32, (layout.top + y + 1) as f32]
        };
        let ghost = |i: usize| {
            let (x, y) = Kind::List.ghost_at(i);
            [(layout.left + x + 1) as f32, (layout.top + y + 1) as f32]
        };
        let (edit, carried) = click_slots(&view, &layout, inv(0), None, false);
        assert_eq!((edit, carried), (None, Some(0)));
        let (edit, carried) = click_slots(&view, &layout, ghost(2), carried, false);
        let edit = edit.unwrap();
        assert_eq!(edit, Edit::SetGhost { slot: 2, from: Some((0, "minecraft:iron_ingot".into())) });
        assert_eq!(carried, Some(0));
        view.apply(&edit);
        assert_eq!(view.ghosts[2].as_deref(), Some("minecraft:iron_ingot"));
        // The same item again changes nothing; an empty cursor on it empties it.
        assert_eq!(click_slots(&view, &layout, ghost(2), carried, false).0, None);
        let (edit, _) = click_slots(&view, &layout, ghost(2), None, false);
        assert_eq!(edit, Some(Edit::SetGhost { slot: 2, from: None }));
        view.apply(&edit.unwrap());
        assert_eq!(view.ghosts[2], None);
        // Clicking the picked slot again puts it down.
        assert_eq!(click_slots(&view, &layout, inv(0), Some(0), false).1, None);
    }

    #[test]
    fn shift_click_takes_the_first_free_slot_and_stops_at_a_repeat() {
        let mut ghosts: Vec<Option<String>> = vec![None; 18];
        assert_eq!(quick_move(Kind::List, &ghosts, "a"), Some(0));
        ghosts[0] = Some("a".into());
        ghosts[1] = Some("b".into());
        assert_eq!(quick_move(Kind::List, &ghosts, "a"), None);
        assert_eq!(quick_move(Kind::List, &ghosts, "c"), Some(2));
        // A repeat after the first free slot isn't looked at: the first free slot is taken.
        ghosts[2] = None;
        ghosts[3] = Some("c".into());
        assert_eq!(quick_move(Kind::List, &ghosts, "c"), Some(2));
        // The controller may bind one item twice.
        let mut bound = vec![None; 12];
        bound[0] = Some("a".into());
        assert_eq!(quick_move(Kind::Controller, &bound, "a"), Some(1));
        assert_eq!(quick_move(Kind::Attribute, &[None, None], "a"), Some(0));
        assert_eq!(quick_move(Kind::Package, &[], "a"), None);
        let full: Vec<Option<String>> = (0..18).map(|i| Some(format!("i{i}"))).collect();
        assert_eq!(quick_move(Kind::List, &full, "z"), None);
    }

    #[test]
    fn the_name_tag_slot_cannot_be_edited_and_shows_the_count() {
        let mut view = View::new(Kind::Attribute);
        assert!(Kind::Attribute.ghost_editable(0));
        assert!(!Kind::Attribute.ghost_editable(1));
        assert!(!set_ghost(Kind::Attribute, &mut view.ghosts, 1, Some("a")));
        assert_eq!(view.shown(1), Some(SELECTED_ITEM));
        view.options = vec!["Placeable".into(), "Edible".into()];
        view.apply(&Edit::AddAttribute { index: 0, inverted: true });
        assert_eq!(view.selected[0].label, "Not Placeable");
        assert_eq!(view.selected_count(), 1);
        // The same attribute can't be added twice, inverted or not; another can.
        assert!(!view.can_add(0));
        assert!(view.can_add(1));
        assert_eq!(Button::Add.edit(&view, 0), None);
        assert_eq!(Button::Add.edit(&view, 1), Some(Edit::AddAttribute { index: 1, inverted: false }));
        // A new reference item empties the option list until the server answers.
        view.apply(&Edit::SetGhost { slot: 0, from: Some((3, "x".into())) });
        assert!(view.options.is_empty());
        view.apply(&Edit::Clear);
        assert!(view.selected.is_empty());
    }

    #[test]
    fn mode_buttons_paint_the_current_setting() {
        let mut view = View::new(Kind::List);
        assert!(Button::Whitelist.is_current(&view));
        assert!(!Button::Blacklist.is_current(&view));
        view.apply(&Edit::Blacklist(true));
        view.apply(&Edit::Respect(true));
        assert!(Button::Blacklist.is_current(&view) && Button::Respect.is_current(&view));
        let mut attribute = View::new(Kind::Attribute);
        attribute.apply(&Edit::AttributeMode(Mode::Blacklist));
        assert!(Button::Blacklist.is_current(&attribute));
        assert!(!Button::WhitelistOr.is_current(&attribute));
        assert_eq!(Button::Blacklist.edit(&attribute, 0), Some(Edit::AttributeMode(Mode::Blacklist)));
        assert_eq!(Button::Blacklist.edit(&view, 0), Some(Edit::Blacklist(true)));
        assert_eq!(Button::Blacklist.at(Kind::List).x, 18);
        assert_eq!(Button::WhitelistOr.at(Kind::Attribute).x, 38);
    }

    #[test]
    fn the_package_address_is_cut_to_twenty_five() {
        let mut view = View::new(Kind::Package);
        view.apply(&Edit::Address("x".repeat(40)));
        assert_eq!(view.address.len(), ADDRESS_LENGTH);
        view.apply(&Edit::Clear);
        assert_eq!(view.address, "");
    }

    #[test]
    fn messages_round_trip() {
        let edits = [
            Edit::SetGhost { slot: 3, from: Some((7, "create:shaft".into())) },
            Edit::SetGhost { slot: 17, from: None },
            Edit::Blacklist(true),
            Edit::Respect(false),
            Edit::AttributeMode(Mode::WhitelistConj),
            Edit::Clear,
            Edit::AddAttribute { index: 12, inverted: true },
            Edit::Address("Farm 2".into()),
            Edit::Close,
        ];
        for edit in edits {
            assert_eq!(Edit::decode(&edit.encode()), Some(edit.clone()), "{edit:?}");
        }
        assert_eq!(Edit::decode("zzz"), None);
        assert_eq!(Edit::decode("g\u{1f}x"), None);
        let mut view = view_with(Kind::Attribute);
        view.ghosts[0] = Some("minecraft:apple".into());
        view.mode = Mode::Blacklist;
        view.options = vec!["Edible".into(), "Added by Minecraft".into()];
        view.selected = vec![Selected { label: "Not Edible".into(), base: "Edible".into(), inverted: true }];
        view.address = "a b".into();
        assert_eq!(View::decode(&view.encode()), Some(view));
        let list = view_with(Kind::List);
        assert_eq!(View::decode(&list.encode()), Some(list));
        let controller = View::new(Kind::Controller);
        assert_eq!(View::decode(&controller.encode()).unwrap().ghosts.len(), 12);
        assert_eq!(View::decode("nonsense"), None);
    }

    #[test]
    fn the_selector_clamps() {
        assert_eq!(scroll_selector(0, 3, false), 0);
        assert_eq!(scroll_selector(1, 3, true), 2);
        assert_eq!(scroll_selector(2, 3, true), 2);
        assert_eq!(scroll_selector(5, 0, true), 0);
    }
}
