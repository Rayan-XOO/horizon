//! The Redstone Requester's screen (`RedstoneRequesterScreen`, `RedstoneRequesterMenu`, `GhostItemMenu`,
//! `RedstoneRequesterConfigurationPacket`, `BlockEntityConfigurationPacket`): where each widget sits, what a click, the wheel and a
//! key do, what the server tells the screen (`View`) and what the screen says back when it closes (`Edit`), and how the server applies
//! it to the block entity's state. No game types: an item is its id in text on the client; the server keeps the real stacks.
//!
//! Known differences from Create, for the README:
//! - A mod screen cannot hold the player's real inventory (that belongs to a container menu), so the lower pane is a picture of the 36
//!   slots (the server sends item and count) and a click on one picks a COPY up on the cursor, as in `item_screen`. A ghost slot set
//!   from the cursor keeps the stack's components (the server reads them from the real stack when the edit arrives); nothing is ever
//!   taken from the inventory. Shift-click on an inventory slot is `quickMoveStack` (the first empty ghost slot; repeats allowed).
//! - Create sends the amounts by ghost-slot index but applies them by position in the saved list, so an order with a gap (slots 1 and 3
//!   filled, 2 empty) gives the third item the second slot's amount. Here the amounts follow their slots.
//! - The address box has no destination suggestions (`AddressEditBoxHelper`); the right button clears it, a click selects it all, Enter
//!   lets go, as in `AddressEditBox`. Text longer than the box scrolls to keep the cursor in view.
//! - The inventory key does not close the screen; Escape and the confirm button do. Only Shift multiplies the wheel step (as Create's
//!   `mouseScrolled`: 1, or 10 with Shift); Ctrl does nothing.
//! - Create's range rule (`BlockEntityConfigurationPacket`: `canInteractWithBlock(pos, 20)`) is [`can_interact`]: the block's box
//!   within 4.5 + 20 blocks of the eyes, and neither spectator nor adventure mode.

use super::gui_textures::Gui;
use super::gui_textures_logistics as art;
use super::item_screen::{ADDRESS_LENGTH, INVENTORY_SLOTS, LIST_SEP, PART_SEP, SEP};
use super::redstone_requester::{Requester, GHOST_SLOTS};
use super::trains::station_screen::{Rect, TextField};
use crate::Pos;

/// The server opens the screen, keeps the inventory picture up to date, and gets the edit when the screen closes.
pub const OPEN_CHANNEL: &str = "create:requester_open";
pub const INVENTORY_CHANNEL: &str = "create:requester_inventory";
pub const EDIT_CHANNEL: &str = "create:requester_edit";

/// The block shown beside the window.
pub const BLOCK_ITEM: &str = "create:redstone_requester";

/// `setWindowSize(bgWidth, bgHeight + PLAYER_INVENTORY.getHeight())`.
pub const WINDOW: (i32, i32) = (art::REDSTONE_REQUESTER.w, art::REDSTONE_REQUESTER.h + 108);
/// `REDSTONE_REQUESTER.render(graphics, x + 3, y)`.
pub const BACKGROUND_AT: (i32, i32) = (3, 0);
/// `renderPlayerInventory(graphics, x - 3, y + 124)`.
pub const INVENTORY_AT: (i32, i32) = (-3, 124);
/// `addPlayerSlots(5, 142)`: the first inventory slot.
pub const INVENTORY_SLOTS_AT: (i32, i32) = (5, 142);
/// `AddressEditBox(x + 55, y + 68, 110, 10)`.
pub const ADDRESS_BOX: Rect = Rect::new(55, 68, 110, 10);
/// `addressBox.setTextColor(0x555555)`.
pub const ADDRESS_COLOR: u32 = 0x555555;
/// The title's colour and where its centre is (`x + 117 - width / 2`, `y + 4`).
pub const TITLE_COLOR: u32 = 0x3D3C48;
pub const TITLE_CENTRE: (i32, i32) = (117, 4);
/// `GuiGameElement.of(stack).scale(3).render(graphics, x + 245, y + 80)`: where the block's corner is and its scale.
pub const BLOCK_AT: (i32, i32) = (245, 80);
pub const BLOCK_SCALE: i32 = 3;
/// `ScrollInput.HEADER_RGB`.
pub const HEADER_RGB: u32 = 0x5391E1;
/// The wheel's limits (`Mth.clamp(.., 1, 256)`).
pub const AMOUNT_MIN: i32 = 1;
pub const AMOUNT_MAX: i32 = 256;
/// `Player.canInteractWithBlock` adds the player's block reach (4.5) to `maxRange()`.
pub const MAX_RANGE: f64 = 20.0;
pub const BLOCK_REACH: f64 = 4.5;
pub const EYE_HEIGHT: f64 = 1.62;

/// A ghost slot: `new SorterProofSlot(ghostInventory, i, 27 + 20 * i, 28)`, 16 x 16.
pub fn ghost_at(i: usize) -> (i32, i32) {
    (27 + 20 * i as i32, 28)
}

pub fn ghost_rect(i: usize) -> Rect {
    let (x, y) = ghost_at(i);
    Rect::new(x, y, 16, 16)
}

/// The confirm button (`x + bgWidth - 30`, `y + bgHeight - 25`), the "allow partial" button (`x + 12`) and the "must send all" button
/// (`x + 12 + 18`), all 18 x 18.
pub fn confirm_button() -> Rect {
    Rect::new(art::REDSTONE_REQUESTER.w - 30, art::REDSTONE_REQUESTER.h - 25, 18, 18)
}

pub fn partial_button() -> Rect {
    Rect::new(12, art::REDSTONE_REQUESTER.h - 25, 18, 18)
}

pub fn full_button() -> Rect {
    Rect::new(12 + 18, art::REDSTONE_REQUESTER.h - 25, 18, 18)
}

/// `AllIcons.I_PARTIAL_REQUESTS`, `I_FULL_REQUESTS` and `I_CONFIRM`.
pub const ICON_PARTIAL: Gui = art::I_PARTIAL_REQUESTS;
pub const ICON_FULL: Gui = art::I_FULL_REQUESTS;
pub const ICON_CONFIRM: Gui = art::I_CONFIRM;

/// The window's corner on a screen of the given size (`leftPos`, `topPos`; no window offset).
pub fn corner(screen: [i32; 2]) -> (i32, i32) {
    ((screen[0] - WINDOW.0) / 2, (screen[1] - WINDOW.1) / 2)
}

/// Where inventory slot `slot` (hotbar 0 to 8, then the three rows) is, from the window's corner (`addPlayerSlots`).
pub fn inventory_slot_origin(slot: usize) -> (i32, i32) {
    let (x, y) = INVENTORY_SLOTS_AT;
    if slot < 9 {
        (x + slot as i32 * 18, y + 58)
    } else {
        let n = slot - 9;
        (x + (n % 9) as i32 * 18, y + (n / 9) as i32 * 18)
    }
}

pub fn inventory_slot_at(left: i32, top: i32, mouse: [f32; 2]) -> Option<usize> {
    (0..INVENTORY_SLOTS).find(|slot| {
        let (x, y) = inventory_slot_origin(*slot);
        Rect::new(x, y, 16, 16).contains(left, top, mouse)
    })
}

pub fn ghost_slot_at(left: i32, top: i32, mouse: [f32; 2]) -> Option<usize> {
    (0..GHOST_SLOTS).find(|i| ghost_rect(*i).contains(left, top, mouse))
}

/// `BlockEntityConfigurationPacket.handle`: not a spectator, not in adventure mode, and the block's box within `reach + 20` of the eyes
/// (`AABB.distanceToSqr(eye) < square(..)`). `game_mode`: 0 survival, 1 creative, 2 adventure, 3 spectator.
pub fn can_interact(game_mode: i32, feet: [f64; 3], pos: Pos) -> bool {
    if game_mode >= 2 {
        return false;
    }
    let eye = [feet[0], feet[1] + EYE_HEIGHT, feet[2]];
    let mut distance_sqr = 0.0;
    for axis in 0..3 {
        let low = f64::from(pos[axis]);
        let d = (low - eye[axis]).max(eye[axis] - (low + 1.0)).max(0.0);
        distance_sqr += d * d;
    }
    distance_sqr < (BLOCK_REACH + MAX_RANGE) * (BLOCK_REACH + MAX_RANGE)
}

/// What the wheel does over a ghost slot's item: `signum(scroll)` steps of 1, or 10 with Shift, clamped to 1 to 256.
pub fn scrolled_amount(amount: i32, scroll: f64, shift: bool) -> i32 {
    let step = if scroll > 0.0 {
        1
    } else if scroll < 0.0 {
        -1
    } else {
        0
    };
    (amount + step * if shift { 10 } else { 1 }).clamp(AMOUNT_MIN, AMOUNT_MAX)
}

/// The part of the text the box shows: from where it starts to where it ends, in characters, so the cursor stays in view and the line
/// fits `width` (`EditBox.displayPos`). `measure` is the width of a piece of text.
pub fn visible_text(text: &[char], cursor: usize, width: f32, measure: &dyn Fn(&str) -> f32) -> (usize, usize) {
    let cursor = cursor.min(text.len());
    let piece = |a: usize, b: usize| -> String { text[a..b].iter().collect() };
    let mut start = 0;
    while start < cursor && measure(&piece(start, cursor)) > width {
        start += 1;
    }
    let mut end = text.len();
    while end > cursor && measure(&piece(start, end)) > width {
        end -= 1;
    }
    (start, end)
}

// --- what the server tells the screen --------------------------------------------------------------------------------

/// What the screen opens with and what the server keeps it up to date with.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub pos: Pos,
    /// `encodedTargetAdress`.
    pub address: String,
    /// `allowPartialRequests`.
    pub allow_partial: bool,
    /// The nine ghost slots' items (`createGhostInventory`).
    pub ghosts: Vec<Option<String>>,
    /// The amounts of the order's stacks, by slot (`Math.max(1, stacks.get(i).count)`; 1 where there is none).
    pub amounts: Vec<i32>,
    /// The player's 36 slots, item and count.
    pub inventory: Vec<Option<(String, u32)>>,
}

impl View {
    pub fn new(pos: Pos) -> View {
        View {
            pos,
            address: String::new(),
            allow_partial: false,
            ghosts: vec![None; GHOST_SLOTS],
            amounts: vec![1; GHOST_SLOTS],
            inventory: vec![None; INVENTORY_SLOTS],
        }
    }

    /// The screen's view of a requester's state: the stacks fill the slots in order (`createGhostInventory`).
    pub fn of<K>(pos: Pos, state: &Requester<K>, id_of: &dyn Fn(&K) -> String, inventory: Vec<Option<(String, u32)>>) -> View {
        let mut view = View::new(pos);
        view.address = state.encoded_target_address.clone();
        view.allow_partial = state.allow_partial_requests;
        for (i, (key, count)) in state.encoded_request.stacks.iter().enumerate().take(GHOST_SLOTS) {
            view.ghosts[i] = Some(id_of(key));
            view.amounts[i] = (*count).clamp(1, i32::MAX as u32) as i32;
        }
        view.set_inventory(inventory);
        view
    }

    pub fn set_inventory(&mut self, mut inventory: Vec<Option<(String, u32)>>) {
        inventory.resize(INVENTORY_SLOTS, None);
        self.inventory = inventory;
    }

    pub fn inventory_item(&self, slot: usize) -> Option<&str> {
        self.inventory.get(slot).and_then(|s| s.as_ref()).map(|(id, _)| id.as_str())
    }

    pub fn encode(&self) -> String {
        let join = |items: Vec<String>| items.join(&LIST_SEP.to_string());
        [
            format!("{},{},{}", self.pos[0], self.pos[1], self.pos[2]),
            self.address.clone(),
            u8::from(self.allow_partial).to_string(),
            join(self.ghosts.iter().map(|g| g.clone().unwrap_or_default()).collect()),
            join(self.amounts.iter().map(i32::to_string).collect()),
            encode_inventory(&self.inventory),
        ]
        .join(&SEP.to_string())
    }

    pub fn decode(text: &str) -> Option<View> {
        let mut parts = text.splitn(6, SEP);
        let pos = decode_pos(parts.next()?)?;
        let address: String = parts.next()?.chars().filter(|c| !c.is_control()).take(ADDRESS_LENGTH).collect();
        let allow_partial = parts.next()? == "1";
        let mut ghosts: Vec<Option<String>> = parts.next()?.split(LIST_SEP).map(|g| (!g.is_empty()).then(|| g.to_owned())).collect();
        ghosts.resize(GHOST_SLOTS, None);
        let mut amounts: Vec<i32> = parts.next()?.split(LIST_SEP).map(|a| a.parse().unwrap_or(1).max(1)).collect();
        amounts.resize(GHOST_SLOTS, 1);
        let mut view = View::new(pos);
        view.address = address;
        view.allow_partial = allow_partial;
        view.ghosts = ghosts;
        view.amounts = amounts;
        view.set_inventory(decode_inventory(parts.next()?));
        Some(view)
    }
}

fn decode_pos(text: &str) -> Option<Pos> {
    let mut n = text.split(',').map(|c| c.parse::<i32>().ok());
    Some([n.next()??, n.next()??, n.next()??])
}

pub fn encode_inventory(inventory: &[Option<(String, u32)>]) -> String {
    inventory
        .iter()
        .map(|s| s.as_ref().map(|(id, n)| format!("{id}*{n}")).unwrap_or_default())
        .collect::<Vec<_>>()
        .join(&LIST_SEP.to_string())
}

pub fn decode_inventory(text: &str) -> Vec<Option<(String, u32)>> {
    let mut inventory: Vec<Option<(String, u32)>> = text
        .split(LIST_SEP)
        .map(|s| {
            let (id, n) = s.split_once('*')?;
            Some((id.to_owned(), n.parse().ok()?))
        })
        .collect();
    inventory.resize(INVENTORY_SLOTS, None);
    inventory.truncate(INVENTORY_SLOTS);
    inventory
}

// --- what the screen says back ---------------------------------------------------------------------------------------

/// Where a ghost slot's item comes from when the screen closes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    Empty,
    /// The stack the order already holds at this position (the screen did not touch the slot); the id is checked.
    Keep(usize, String),
    /// A copy of the stack in this inventory slot (an item picked up on the cursor); the id is checked.
    Inventory(usize, String),
}

impl Slot {
    fn encode(&self) -> String {
        match self {
            Slot::Empty => String::new(),
            Slot::Keep(index, id) => format!("k{PART_SEP}{index}{PART_SEP}{id}"),
            Slot::Inventory(index, id) => format!("i{PART_SEP}{index}{PART_SEP}{id}"),
        }
    }

    fn decode(text: &str) -> Slot {
        let mut p = text.splitn(3, PART_SEP);
        let (Some(tag), Some(index), Some(id)) = (p.next(), p.next().and_then(|i| i.parse().ok()), p.next()) else {
            return Slot::Empty;
        };
        match tag {
            "k" => Slot::Keep(index, id.to_owned()),
            "i" => Slot::Inventory(index, id.to_owned()),
            _ => Slot::Empty,
        }
    }
}

/// `RedstoneRequesterConfigurationPacket(pos, address, allowPartial, amounts)` and the menu's ghost slots, in one message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub address: String,
    pub allow_partial: bool,
    pub slots: Vec<Slot>,
    pub amounts: Vec<i32>,
}

impl Edit {
    pub fn encode(&self) -> String {
        let join = |items: Vec<String>| items.join(&LIST_SEP.to_string());
        [
            self.address.clone(),
            u8::from(self.allow_partial).to_string(),
            join(self.slots.iter().map(Slot::encode).collect()),
            join(self.amounts.iter().map(i32::to_string).collect()),
        ]
        .join(&SEP.to_string())
    }

    pub fn decode(text: &str) -> Option<Edit> {
        let mut parts = text.splitn(4, SEP);
        let address = parts.next()?.chars().filter(|c| !c.is_control()).take(ADDRESS_LENGTH).collect();
        let allow_partial = parts.next()? == "1";
        let mut slots: Vec<Slot> = parts.next()?.split(LIST_SEP).map(Slot::decode).collect();
        slots.resize(GHOST_SLOTS, Slot::Empty);
        let mut amounts: Vec<i32> = parts.next()?.split(LIST_SEP).map(|a| a.parse().unwrap_or(1).max(AMOUNT_MIN)).collect();
        amounts.resize(GHOST_SLOTS, 1);
        Some(Edit { address, allow_partial, slots, amounts })
    }
}

/// `RedstoneRequesterMenu.saveData` and `RedstoneRequesterConfigurationPacket.applySettings` for an edit: the ghost slots become the
/// order's stacks (a kept stack keeps its components, an inventory copy takes the stack's, a slot whose item is not there any more is
/// left out), each with the amount its slot had, then the address and the switch are set and recipes that no longer match are dropped.
/// `id_of` is a key's item id; `from_inventory(slot, id)` is a one-item copy of what the inventory holds there, if it is that item.
pub fn apply_edit<K: Clone + PartialEq>(
    state: &mut Requester<K>,
    edit: &Edit,
    id_of: &dyn Fn(&K) -> String,
    from_inventory: &dyn Fn(usize, &str) -> Option<K>,
) {
    let current = state.encoded_request.stacks.clone();
    let mut ghost: Vec<Option<K>> = vec![None; GHOST_SLOTS];
    let mut amounts = Vec::new();
    for (i, slot) in edit.slots.iter().enumerate().take(GHOST_SLOTS) {
        let key = match slot {
            Slot::Empty => None,
            Slot::Keep(index, id) => current.get(*index).map(|(key, _)| key).filter(|key| id_of(key) == *id).cloned(),
            Slot::Inventory(index, id) => from_inventory(*index, id),
        };
        if key.is_some() {
            amounts.push(edit.amounts.get(i).copied().unwrap_or(1).max(AMOUNT_MIN));
        }
        ghost[i] = key;
    }
    state.save_ghost_slots(&ghost);
    state.apply_configuration(&edit.address, edit.allow_partial, &amounts);
}

// --- the open screen ------------------------------------------------------------------------------------------------

/// What a click did beyond changing the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    Nothing,
    /// The confirm button: close (`player.closeContainer()`), which sends the edit.
    Close,
}

/// The screen's own state (`amounts`, `addressBox`, `allowPartial` / `dontAllowPartial`, the menu's ghost inventory and cursor).
pub struct Screen {
    pub view: View,
    pub slots: Vec<Slot>,
    pub amounts: Vec<i32>,
    pub address: TextField,
    pub allow_partial: bool,
    /// The inventory slot whose item is on the cursor.
    pub carried: Option<usize>,
}

impl Screen {
    pub fn new(view: View) -> Screen {
        let mut address = TextField::new(ADDRESS_LENGTH);
        address.set(&view.address);
        let slots = view
            .ghosts
            .iter()
            .enumerate()
            .map(|(i, ghost)| ghost.as_ref().map_or(Slot::Empty, |id| Slot::Keep(i, id.clone())))
            .collect();
        Screen {
            amounts: view.amounts.iter().map(|a| (*a).max(AMOUNT_MIN)).collect(),
            slots,
            address,
            allow_partial: view.allow_partial,
            carried: None,
            view,
        }
    }

    /// The item shown in ghost slot `i`.
    pub fn ghost(&self, i: usize) -> Option<&str> {
        self.view.ghosts.get(i).and_then(|g| g.as_deref())
    }

    /// `containerTick`: an empty slot's amount goes back to 1.
    pub fn tick(&mut self) {
        for i in 0..GHOST_SLOTS {
            if self.ghost(i).is_none() {
                self.amounts[i] = 1;
            }
        }
    }

    /// The server's picture of the inventory (it changes while the screen is open); an item carried that is gone is put down.
    pub fn set_inventory(&mut self, inventory: Vec<Option<(String, u32)>>) {
        self.view.set_inventory(inventory);
        if let Some(c) = self.carried
            && self.view.inventory_item(c).is_none()
        {
            self.carried = None;
        }
    }

    fn set_ghost(&mut self, i: usize, from: Option<(usize, String)>) {
        match from {
            Some((index, id)) => {
                self.view.ghosts[i] = Some(id.clone());
                self.slots[i] = Slot::Inventory(index, id);
            }
            None => {
                self.view.ghosts[i] = None;
                self.slots[i] = Slot::Empty;
            }
        }
    }

    /// `GhostItemMenu.clicked` on a ghost slot: with an item on the cursor the slot becomes one of it, without it empties.
    fn click_ghost(&mut self, i: usize) {
        let from = self.carried.and_then(|c| self.view.inventory_item(c).map(|id| (c, id.to_owned())));
        self.set_ghost(i, from);
    }

    /// `quickMoveStack` of an inventory slot: the first empty ghost slot takes a copy (repeats are allowed).
    fn quick_move(&mut self, slot: usize) {
        let Some(id) = self.view.inventory_item(slot).map(str::to_owned) else { return };
        if let Some(i) = (0..GHOST_SLOTS).find(|i| self.ghost(*i).is_none()) {
            self.set_ghost(i, Some((slot, id)));
        }
    }

    /// A click at `mouse` with the window's corner at `(left, top)`; `button` 0 left, 1 right.
    pub fn click(&mut self, left: i32, top: i32, mouse: [f32; 2], button: i32, shift: bool) -> Click {
        let hit = |r: Rect| r.contains(left, top, mouse);
        // `AddressEditBox.mouseClicked`: the right button clears the box; the first click selects everything; a click outside lets go.
        if hit(ADDRESS_BOX) {
            if button == 1 {
                self.address.set("");
            } else if !self.address.focused {
                self.address.focus(true);
                self.address.select_all();
            }
            return Click::Nothing;
        }
        self.address.focus(false);
        if button == 0 {
            if hit(confirm_button()) {
                return Click::Close;
            }
            if hit(partial_button()) {
                self.allow_partial = true;
                return Click::Nothing;
            }
            if hit(full_button()) {
                self.allow_partial = false;
                return Click::Nothing;
            }
        }
        if let Some(slot) = inventory_slot_at(left, top, mouse) {
            if button != 0 {
                self.carried = None;
            } else if shift {
                self.quick_move(slot);
            } else if self.view.inventory_item(slot).is_some() {
                // Picking the same one up again puts it down.
                self.carried = if self.carried == Some(slot) { None } else { Some(slot) };
            } else {
                self.carried = None;
            }
        } else if let Some(i) = ghost_slot_at(left, top, mouse) {
            self.click_ghost(i);
        } else if button != 0 {
            self.carried = None;
        }
        Click::Nothing
    }

    /// `mouseScrolled`: over a ghost slot the amount changes (an empty one just takes the wheel). True when the wheel was taken.
    pub fn scroll(&mut self, left: i32, top: i32, mouse: [f32; 2], scroll: f64, shift: bool) -> bool {
        let Some(i) = ghost_slot_at(left, top, mouse) else { return false };
        if self.ghost(i).is_some() {
            self.amounts[i] = scrolled_amount(self.amounts[i], scroll, shift);
        }
        true
    }

    /// The tooltip over a ghost slot's item (`getTooltipFromContainerItem`).
    pub fn ghost_tooltip(&self, i: usize, name_of: &dyn Fn(&str) -> String) -> Option<Vec<String>> {
        let id = self.ghost(i)?;
        Some(vec![
            format!("Send {} x{}", name_of(id), self.amounts[i]),
            "Scroll to change amount".to_owned(),
            "Shift to Scroll Faster".to_owned(),
        ])
    }

    /// The tooltip over the address box while it is not focused.
    pub fn address_tooltip(&self) -> Vec<String> {
        let value = self.address.value();
        if value.trim().is_empty() {
            vec![
                "Send order to...".to_owned(),
                "Enter the address this".to_owned(),
                "order should be send to.".to_owned(),
                "Left-Click to Edit".to_owned(),
            ]
        } else {
            vec!["Sending order to".to_owned(), format!("'{value}'")]
        }
    }

    /// What the screen says when it closes (`removed()`).
    pub fn edit(&self) -> Edit {
        Edit { address: self.address.value(), allow_partial: self.allow_partial, slots: self.slots.clone(), amounts: self.amounts.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::package::{Context, Craft};

    fn requester(stacks: &[(&'static str, u32)]) -> Requester<&'static str> {
        Requester {
            encoded_request: Context { stacks: stacks.to_vec(), crafts: Vec::new() },
            encoded_target_address: "Base".to_owned(),
            ..Requester::default()
        }
    }

    fn view(stacks: &[(&'static str, u32)]) -> View {
        let mut inventory = vec![None; INVENTORY_SLOTS];
        inventory[0] = Some(("minecraft:iron_ingot".to_owned(), 12));
        inventory[9] = Some(("minecraft:apple".to_owned(), 3));
        View::of([1, 2, 3], &requester(stacks), &|k| (*k).to_owned(), inventory)
    }

    /// A pointer at the middle of a window-relative rectangle, with the window at (10, 20).
    fn at(r: Rect) -> [f32; 2] {
        [(10 + r.x + r.w / 2) as f32, (20 + r.y + r.h / 2) as f32]
    }

    #[test]
    fn the_window_sits_where_create_puts_it() {
        assert_eq!(WINDOW, (232, 228));
        assert_eq!(corner([640, 360]), (204, 66));
        assert_eq!(ghost_at(0), (27, 28));
        assert_eq!(ghost_at(8), (187, 28));
        assert_eq!((confirm_button().x, confirm_button().y), (202, 95));
        assert_eq!((partial_button().x, partial_button().y), (12, 95));
        assert_eq!((full_button().x, full_button().y), (30, 95));
        // The menu's first inventory slot is the texture's own (8, 18) in: (-3 + 8, 124 + 18).
        assert_eq!(INVENTORY_SLOTS_AT, (INVENTORY_AT.0 + 8, INVENTORY_AT.1 + 18));
        assert_eq!(inventory_slot_origin(0), (5, 200));
        assert_eq!(inventory_slot_origin(9), (5, 142));
        assert_eq!(inventory_slot_origin(35), (5 + 8 * 18, 142 + 2 * 18));
    }

    #[test]
    fn the_icons_are_the_partial_and_full_request_cells() {
        assert_eq!((ICON_PARTIAL.u, ICON_PARTIAL.v), (32, 192));
        assert_eq!((ICON_FULL.u, ICON_FULL.v), (48, 192));
    }

    #[test]
    fn the_wheel_steps_by_one_or_ten_within_one_to_256() {
        assert_eq!(scrolled_amount(1, 1.0, false), 2);
        assert_eq!(scrolled_amount(1, 1.0, true), 11);
        assert_eq!(scrolled_amount(5, -1.0, true), 1);
        assert_eq!(scrolled_amount(1, -1.0, false), 1);
        assert_eq!(scrolled_amount(250, 3.0, true), 256);
        assert_eq!(scrolled_amount(7, 0.0, true), 7);
        // A fast wheel counts as one step: `Math.signum`.
        assert_eq!(scrolled_amount(10, -2.5, false), 9);
    }

    #[test]
    fn reach_is_the_block_box_within_24_and_a_half_of_the_eyes() {
        let pos = [0, 64, 0];
        assert!(can_interact(0, [0.5, 64.0, 0.5], pos));
        assert!(can_interact(1, [0.5, 64.0, 24.4 + 1.0], pos));
        assert!(!can_interact(1, [0.5, 64.0, 26.0], pos));
        assert!(!can_interact(1, [100.0, 64.0, 0.5], pos));
        assert!(!can_interact(2, [0.5, 64.0, 0.5], pos), "adventure");
        assert!(!can_interact(3, [0.5, 64.0, 0.5], pos), "spectator");
    }

    #[test]
    fn the_view_and_the_edit_survive_the_wire() {
        let v = view(&[("minecraft:gold_ingot", 12), ("minecraft:coal", 300)]);
        assert_eq!(v.ghosts[..3], [Some("minecraft:gold_ingot".to_owned()), Some("minecraft:coal".to_owned()), None]);
        assert_eq!(v.amounts[..3], [12, 300, 1]);
        assert_eq!(View::decode(&v.encode()), Some(v.clone()));
        let mut s = Screen::new(v);
        s.address.set("Shop 1");
        s.allow_partial = true;
        s.slots[2] = Slot::Inventory(9, "minecraft:apple".to_owned());
        let edit = s.edit();
        assert_eq!(Edit::decode(&edit.encode()), Some(edit));
        assert_eq!(Edit::decode("nonsense"), None);
    }

    #[test]
    fn a_click_with_an_item_on_the_cursor_sets_a_ghost_slot_and_without_one_clears_it() {
        let mut s = Screen::new(view(&[("minecraft:gold_ingot", 12)]));
        // Pick up the iron, put it in slot 3: the amount stays what it was.
        let (ix, iy) = inventory_slot_origin(0);
        assert_eq!(s.click(10, 20, at(Rect::new(ix, iy, 16, 16)), 0, false), Click::Nothing);
        assert_eq!(s.carried, Some(0));
        s.click(10, 20, at(ghost_rect(3)), 0, false);
        assert_eq!(s.ghost(3), Some("minecraft:iron_ingot"));
        assert_eq!(s.slots[3], Slot::Inventory(0, "minecraft:iron_ingot".to_owned()));
        // Repeats are allowed: the same item in another slot, with the right button too.
        s.click(10, 20, at(ghost_rect(4)), 1, false);
        assert_eq!(s.ghost(4), Some("minecraft:iron_ingot"));
        // The cursor goes with a click on the same inventory slot; then a ghost click clears.
        s.click(10, 20, at(Rect::new(ix, iy, 16, 16)), 0, false);
        assert_eq!(s.carried, None);
        s.amounts[3] = 40;
        s.click(10, 20, at(ghost_rect(3)), 0, false);
        assert_eq!(s.ghost(3), None);
        assert_eq!(s.slots[3], Slot::Empty);
        s.tick();
        assert_eq!(s.amounts[3], 1, "an emptied slot goes back to one");
        assert_eq!(s.amounts[0], 12);
    }

    #[test]
    fn shift_click_fills_the_first_empty_slot_even_with_repeats() {
        let mut s = Screen::new(view(&[("minecraft:gold_ingot", 2), ("minecraft:iron_ingot", 5)]));
        let (ix, iy) = inventory_slot_origin(0);
        s.click(10, 20, at(Rect::new(ix, iy, 16, 16)), 0, true);
        assert_eq!(s.ghost(2), Some("minecraft:iron_ingot"));
        s.click(10, 20, at(Rect::new(ix, iy, 16, 16)), 0, true);
        assert_eq!(s.ghost(3), Some("minecraft:iron_ingot"));
        assert_eq!(s.carried, None, "shift-click carries nothing");
        // An empty inventory slot does nothing.
        let (ex, ey) = inventory_slot_origin(20);
        s.click(10, 20, at(Rect::new(ex, ey, 16, 16)), 0, true);
        assert_eq!(s.ghost(4), None);
    }

    #[test]
    fn the_wheel_changes_the_amount_under_the_pointer_only_for_filled_slots() {
        let mut s = Screen::new(view(&[("minecraft:gold_ingot", 12)]));
        assert!(s.scroll(10, 20, at(ghost_rect(0)), 1.0, true));
        assert_eq!(s.amounts[0], 22);
        assert!(s.scroll(10, 20, at(ghost_rect(5)), 1.0, false), "an empty slot still takes the wheel");
        assert_eq!(s.amounts[5], 1);
        assert!(!s.scroll(10, 20, [0.0, 0.0], 1.0, false));
        assert_eq!(
            s.ghost_tooltip(0, &|id| id.to_owned()).unwrap(),
            vec!["Send minecraft:gold_ingot x22", "Scroll to change amount", "Shift to Scroll Faster"]
        );
        assert!(s.ghost_tooltip(1, &|id| id.to_owned()).is_none());
    }

    #[test]
    fn the_buttons_switch_the_partial_setting_and_confirm_closes() {
        let mut s = Screen::new(view(&[]));
        assert!(!s.allow_partial);
        s.click(10, 20, at(partial_button()), 0, false);
        assert!(s.allow_partial);
        s.click(10, 20, at(full_button()), 0, false);
        assert!(!s.allow_partial);
        // A right click does nothing to a button.
        s.click(10, 20, at(partial_button()), 1, false);
        assert!(!s.allow_partial);
        assert_eq!(s.click(10, 20, at(confirm_button()), 0, false), Click::Close);
    }

    #[test]
    fn the_address_box_selects_on_the_first_click_clears_on_the_right_and_lets_go_outside() {
        let mut s = Screen::new(view(&[]));
        assert_eq!(s.address.value(), "Base");
        s.click(10, 20, at(ADDRESS_BOX), 0, false);
        assert!(s.address.focused && s.address.is_selected());
        s.click(10, 20, at(ADDRESS_BOX), 1, false);
        assert_eq!(s.address.value(), "");
        s.click(10, 20, [0.0, 0.0], 0, false);
        assert!(!s.address.focused);
        assert_eq!(s.address_tooltip()[0], "Send order to...");
        s.address.set("Mine");
        assert_eq!(s.address_tooltip(), vec!["Sending order to", "'Mine'"]);
    }

    #[test]
    fn long_text_scrolls_to_keep_the_cursor_in_view() {
        let text: Vec<char> = "abcdefghij".chars().collect();
        let width = &|s: &str| s.chars().count() as f32 * 6.0;
        assert_eq!(visible_text(&text, 10, 36.0, width), (4, 10));
        assert_eq!(visible_text(&text, 2, 36.0, width), (0, 6));
        assert_eq!(visible_text(&text, 10, 600.0, width), (0, 10));
    }

    #[test]
    fn closing_applies_the_ghost_slots_and_the_amounts_to_the_order() {
        let inventory = |slot: usize, id: &str| (slot == 0 && id == "iron").then_some("iron");
        let id = |k: &&'static str| (*k).to_owned();
        // Slot 1 emptied, a new item in slot 2, amounts follow their slots.
        let mut state = requester(&[("gold", 4), ("coal", 8)]);
        let edit = Edit {
            address: "Shop".to_owned(),
            allow_partial: true,
            slots: vec![
                Slot::Keep(0, "gold".to_owned()),
                Slot::Empty,
                Slot::Inventory(0, "iron".to_owned()),
                Slot::Empty,
                Slot::Empty,
                Slot::Empty,
                Slot::Empty,
                Slot::Empty,
                Slot::Empty,
            ],
            amounts: vec![6, 1, 32, 1, 1, 1, 1, 1, 1],
        };
        apply_edit(&mut state, &edit, &id, &inventory);
        assert_eq!(state.encoded_request.stacks, vec![("gold", 6), ("iron", 32)]);
        assert_eq!(state.encoded_target_address, "Shop");
        assert!(state.allow_partial_requests);
        // An item that is no longer where the screen saw it is left out; so is a kept stack that changed.
        let mut state = requester(&[("gold", 4)]);
        let edit = Edit {
            slots: vec![Slot::Keep(0, "coal".to_owned()), Slot::Inventory(3, "iron".to_owned())],
            amounts: vec![9, 9],
            ..edit
        };
        apply_edit(&mut state, &edit, &id, &inventory);
        assert!(state.encoded_request.stacks.is_empty());
    }

    #[test]
    fn recipes_survive_only_while_they_use_up_what_is_ordered() {
        let id = |k: &&'static str| (*k).to_owned();
        let nothing = |_: usize, _: &str| None;
        let mut state = requester(&[("planks", 4), ("stick", 2)]);
        state.encoded_request.crafts = vec![Craft { pattern: vec![("planks", 2), ("stick", 1)], count: 2 }];
        let mut edit = Edit {
            address: "Base".to_owned(),
            allow_partial: false,
            slots: vec![Slot::Keep(0, "planks".to_owned()), Slot::Keep(1, "stick".to_owned())],
            amounts: vec![4, 2],
        };
        apply_edit(&mut state, &edit, &id, &nothing);
        assert_eq!(state.encoded_request.crafts.len(), 1);
        edit.amounts = vec![8, 2];
        apply_edit(&mut state, &edit, &id, &nothing);
        assert_eq!(state.encoded_request.stacks, vec![("planks", 8), ("stick", 2)]);
        assert!(state.encoded_request.crafts.is_empty());
    }
}
