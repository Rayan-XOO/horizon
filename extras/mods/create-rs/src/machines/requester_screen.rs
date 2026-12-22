//! The Redstone Requester's screen (`RedstoneRequesterScreen`, `RedstoneRequesterMenu`, `RedstoneRequesterConfigurationPacket`) on a
//! kit screen (`screen_kit.rs`). An empty-handed right click on the block opens it (`redstone_requester.rs` asks `open`): the server sends
//! the order, the address, the switch and a picture of the player's inventory (`create:requester_open`), keeps the picture up to date
//! (`create:requester_inventory`), and gets everything back once, when the screen closes (`create:requester_edit`), as Create sends its
//! configuration packet from `removed()`. The server applies it through `redstone_requester::change_state` after Create's range rule
//! (`BlockEntityConfigurationPacket`: `rules::requester_screen::can_interact`). The layout, the clicks and the wire are
//! `create_kinetics::rules::requester_screen`; the commands `/requester ...` keep working.
//!
//! Drawn with Create's `requester.png`, `player_inventory.png`, `widgets.png` and `icons.png`; flat rectangles where a sheet is missing.
//! The rules' header lists what differs from Create.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use create_kinetics::rules::filter::display_name;
use create_kinetics::rules::gui_textures::PLAYER_INVENTORY;
use create_kinetics::rules::gui_textures_logistics::REDSTONE_REQUESTER;
use create_kinetics::rules::redstone_requester::Requester;
use create_kinetics::rules::requester_screen::{
    self as rules, Click, Edit, Screen, View, ADDRESS_BOX, ADDRESS_COLOR, BACKGROUND_AT, BLOCK_AT, BLOCK_ITEM, BLOCK_SCALE, EDIT_CHANNEL,
    INVENTORY_AT, INVENTORY_CHANNEL, OPEN_CHANNEL, TITLE_CENTRE, TITLE_COLOR,
};
use create_kinetics::Pos;
use crate::compat::{
    Hooks, Host, ItemStack, LevelTickPostEvent, NetFromClientEvent, NetFromServerEvent, PlayerTickEvent,
};

use super::redstone_requester as block;
use super::screen_kit::{self as kit, Ctx, ModScreen};
use crate::util;

/// How often (in ticks) an open screen's picture of the inventory is looked at again.
const INVENTORY_EVERY: i64 = 10;

struct Screens;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Screens)
}

// --- the server's half ----------------------------------------------------------------------------------------------------

/// A player's open screen.
struct Session {
    dimension: &'static str,
    pos: Pos,
    /// The last inventory picture sent.
    sent: String,
}

static SESSIONS: Mutex<Option<HashMap<u128, Session>>> = Mutex::new(None);
static INBOX: Mutex<Option<HashMap<u128, String>>> = Mutex::new(None);

fn sessions() -> std::sync::MutexGuard<'static, Option<HashMap<u128, Session>>> {
    SESSIONS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn inbox() -> std::sync::MutexGuard<'static, Option<HashMap<u128, String>>> {
    INBOX.lock().unwrap_or_else(PoisonError::into_inner)
}

fn id_of(stack: &ItemStack) -> String {
    (&*stack.item).to_owned()
}

fn one_of(stack: &ItemStack) -> ItemStack {
    let mut one = stack.clone();
    one.count = 1;
    one
}

/// The player's 36 slots as the screen draws them.
fn picture(inventory: &[Option<ItemStack>]) -> Vec<Option<(String, u32)>> {
    (0..rules_len()).map(|i| inventory.get(i).and_then(|s| s.as_ref()).map(|s| (id_of(s), s.count))).collect()
}

fn rules_len() -> usize {
    create_kinetics::rules::item_screen::INVENTORY_SLOTS
}

/// Opens the screen of the requester at `pos` (whose state is `state`) for `uuid`; false when it could not be sent.
pub(super) fn open(host: &mut dyn Host, uuid: u128, pos: Pos, state: &Requester<ItemStack>) -> bool {
    let inventory = picture(&host.player_stacks(uuid).unwrap_or_default());
    let view = View::of(pos, state, &id_of, inventory);
    if host.net_send_to_player(uuid, OPEN_CHANNEL, view.encode().as_bytes()).is_err() {
        return false;
    }
    let sent = rules::encode_inventory(&view.inventory);
    sessions().get_or_insert_with(HashMap::new).insert(uuid, Session { dimension: host.dimension(), pos, sent });
    inbox().get_or_insert_with(HashMap::new).remove(&uuid);
    true
}

impl Hooks for Screens {
    /// The client: open the screen.
    fn net_from_server(&self, host: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel != OPEN_CHANNEL || !host.window() {
            return;
        }
        let Some(view) = std::str::from_utf8(event.data).ok().and_then(View::decode) else { return };
        kit::open(host, Box::new(RequesterScreen::new(view)));
    }

    /// The server: what the screen says is kept for the player's own tick (a message arrives with no player swapped in).
    fn net_from_client(&self, _: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        if event.channel != EDIT_CHANNEL || event.data.len() > 4_000 {
            return;
        }
        if !sessions().as_ref().is_some_and(|m| m.contains_key(&event.player)) {
            return;
        }
        if let Ok(text) = std::str::from_utf8(event.data) {
            inbox().get_or_insert_with(HashMap::new).insert(event.player, text.to_owned());
        }
    }

    /// `RedstoneRequesterConfigurationPacket.handle`: the edit of the screen the player had open, if they are within reach.
    fn player_tick(&self, host: &mut dyn Host, _: &mut PlayerTickEvent) {
        let Some(player) = host.acting_player() else { return };
        let Some(text) = inbox().as_mut().and_then(|m| m.remove(&player.uuid)) else { return };
        let Some(session) = sessions().as_mut().and_then(|m| m.remove(&player.uuid)) else { return };
        let Some(edit) = Edit::decode(&text) else { return };
        if session.dimension != host.dimension() || !rules::can_interact(player.game_mode, player.position, session.pos) {
            return;
        }
        let inventory = host.player_stacks(player.uuid).unwrap_or_default();
        let from_inventory = |slot: usize, id: &str| {
            inventory.get(slot).and_then(|s| s.as_ref()).filter(|s| &*s.item == id).map(one_of)
        };
        block::change_state(host, player.uuid, session.pos, |state| rules::apply_edit(state, &edit, &id_of, &from_inventory));
    }

    /// The server: an open screen's picture of the inventory is sent again when it changed; a screen of a block that is gone is forgotten.
    fn level_tick_post(&self, host: &mut dyn Host, _: &mut LevelTickPostEvent<'_>) {
        if host.window() || util::game_time(&*host) % INVENTORY_EVERY != 0 {
            return;
        }
        let dimension = host.dimension();
        let watching: Vec<(u128, Pos)> = sessions()
            .as_ref()
            .map(|m| m.iter().filter(|(_, s)| s.dimension == dimension).map(|(u, s)| (*u, s.pos)).collect())
            .unwrap_or_default();
        for (uuid, pos) in watching {
            if block::state_at(&*host, pos).is_none() {
                sessions().as_mut().map(|m| m.remove(&uuid));
                continue;
            }
            let Some(stacks) = host.player_stacks(uuid) else { continue };
            let text = rules::encode_inventory(&picture(&stacks));
            let changed = sessions().as_ref().and_then(|m| m.get(&uuid)).is_some_and(|s| s.sent != text);
            if !changed {
                continue;
            }
            if host.net_send_to_player(uuid, INVENTORY_CHANNEL, text.as_bytes()).is_err() {
                sessions().as_mut().map(|m| m.remove(&uuid));
                continue;
            }
            if let Some(s) = sessions().as_mut().and_then(|m| m.get_mut(&uuid)) {
                s.sent = text;
            }
        }
    }
}

// --- the client's screen ------------------------------------------------------------------------------------------------

const DIM: u32 = 0x60_101010;
const PANEL: u32 = 0xFF_D8CCB4;
const FRAME: u32 = 0xFF_8C7A5E;
const SLOT: u32 = 0xFF_8B8B8B;
const HIGHLIGHT: u32 = 0x80_FFFFFF;
const PICKED: u32 = 0x60_FFD060;
const SELECTION: u32 = 0xA0_4C7FFF;
/// `EditBox`'s cursor line.
const CURSOR: u32 = 0xFF_D0D0D0;

struct RequesterScreen {
    screen: Screen,
    close: bool,
}

impl RequesterScreen {
    fn new(view: View) -> RequesterScreen {
        RequesterScreen { screen: Screen::new(view), close: false }
    }
}

/// A stack in a slot at `(x, y)`: its picture and its number (`renderItemDecorations`: right aligned, with a shadow).
fn stack(c: &mut Ctx<'_>, id: &str, number: Option<String>, x: i32, y: i32) {
    c.item(id, x, y);
    if let Some(text) = number {
        let w = c.text_width(&text) as i32;
        c.text(&text, x + 17 - w, y + 9, 0xFFFFFF, true);
    }
}

impl ModScreen for RequesterScreen {
    fn render(&mut self, c: &mut Ctx<'_>) {
        let [w, h] = c.size;
        c.fill(0, 0, w, h, DIM);
        let (left, top) = rules::corner(c.size);
        let s = &self.screen;

        // The window, the player inventory under it, the title and the block beside it.
        let (bx, by) = (left + BACKGROUND_AT.0, top + BACKGROUND_AT.1);
        let textured = c.gui(&REDSTONE_REQUESTER, bx, by);
        if !textured {
            c.fill(bx - 2, by - 2, REDSTONE_REQUESTER.w + 4, REDSTONE_REQUESTER.h + 4, FRAME);
            c.fill(bx, by, REDSTONE_REQUESTER.w, REDSTONE_REQUESTER.h, PANEL);
            for i in 0..create_kinetics::rules::redstone_requester::GHOST_SLOTS {
                let (sx, sy) = rules::ghost_at(i);
                c.fill(left + sx, top + sy, 16, 16, SLOT);
            }
        }
        let (ix, iy) = (left + INVENTORY_AT.0, top + INVENTORY_AT.1);
        if !c.gui(&PLAYER_INVENTORY, ix, iy) {
            c.fill(ix - 2, iy - 2, PLAYER_INVENTORY.w + 4, PLAYER_INVENTORY.h + 4, FRAME);
            c.fill(ix, iy, PLAYER_INVENTORY.w, PLAYER_INVENTORY.h, PANEL);
            for slot in 0..rules_len() {
                let (sx, sy) = rules::inventory_slot_origin(slot);
                c.fill(left + sx, top + sy, 16, 16, SLOT);
            }
        }
        c.text("Inventory", ix + 8, iy + 6, 0x404040, false);
        let title = "Redstone Requester";
        let tw = c.text_width(title) as i32;
        c.text(title, left + TITLE_CENTRE.0 - tw / 2, top + TITLE_CENTRE.1, TITLE_COLOR, false);
        // `GuiGameElement.scale(3)`: the item model, 48 pixels, its corner a little in (2 and 1 pixels per unit of scale).
        c.host.item(
            c.batch,
            BLOCK_ITEM,
            [(left + BLOCK_AT.0 + 2 * BLOCK_SCALE) as f32, (top + BLOCK_AT.1 + BLOCK_SCALE) as f32],
            (16 * BLOCK_SCALE) as f32,
        );

        // The buttons.
        let mut tip: Option<Vec<String>> = None;
        let partial = rules::partial_button();
        if c.icon_button(left + partial.x, top + partial.y, &rules::ICON_PARTIAL, true, s.allow_partial, "P") {
            tip = Some(vec!["Allow partial orders".to_owned()]);
        }
        let full = rules::full_button();
        if c.icon_button(left + full.x, top + full.y, &rules::ICON_FULL, true, !s.allow_partial, "A") {
            tip = Some(vec!["Must send all items".to_owned()]);
        }
        let confirm = rules::confirm_button();
        c.icon_button(left + confirm.x, top + confirm.y, &rules::ICON_CONFIRM, true, false, "OK");

        // The address box (`AddressEditBox`, no border, the text in grey).
        let (ax, ay) = (left + ADDRESS_BOX.x, top + ADDRESS_BOX.y);
        let chars: Vec<char> = s.address.value().chars().collect();
        let (start, end) = {
            let measure = |text: &str| c.text_width(text);
            rules::visible_text(&chars, s.address.cursor(), ADDRESS_BOX.w as f32, &measure)
        };
        let shown: String = chars[start..end].iter().collect();
        if s.address.is_selected() {
            c.fill(ax, ay - 1, c.text_width(&shown) as i32 + 1, 10, SELECTION);
        }
        c.text(&shown, ax, ay, ADDRESS_COLOR, false);
        if s.address.focused {
            let before: String = chars[start..s.address.cursor().max(start)].iter().collect();
            c.fill(ax + c.text_width(&before) as i32, ay - 1, 1, 10, CURSOR);
        }
        if ADDRESS_BOX.contains(left, top, c.mouse) && !s.address.focused {
            tip = Some(s.address_tooltip());
        }

        // The ghost slots: the item and, over it, the amount.
        for i in 0..create_kinetics::rules::redstone_requester::GHOST_SLOTS {
            let (sx, sy) = rules::ghost_at(i);
            let (x, y) = (left + sx, top + sy);
            if let Some(id) = s.ghost(i) {
                stack(c, id, Some(s.amounts[i].to_string()), x, y);
            }
            if c.inside(x, y, 16, 16) {
                c.fill(x, y, 16, 16, HIGHLIGHT);
                if s.carried.is_none() {
                    tip = s.ghost_tooltip(i, &display_name);
                }
            }
        }

        // The player's inventory.
        for slot in 0..rules_len() {
            let (sx, sy) = rules::inventory_slot_origin(slot);
            let (x, y) = (left + sx, top + sy);
            if let Some((id, count)) = &s.view.inventory[slot] {
                stack(c, id, (*count > 1).then(|| count.to_string()), x, y);
                if s.carried == Some(slot) {
                    c.fill(x, y, 16, 16, PICKED);
                }
            }
            if c.inside(x, y, 16, 16) {
                c.fill(x, y, 16, 16, HIGHLIGHT);
                if s.carried.is_none()
                    && let Some((id, _)) = &s.view.inventory[slot]
                {
                    tip = Some(vec![display_name(id)]);
                }
            }
        }

        // The copy on the cursor, or the tooltip.
        if let Some(id) = s.carried.and_then(|slot| s.view.inventory_item(slot)) {
            let (mx, my) = (c.mouse[0] as i32 - 8, c.mouse[1] as i32 - 8);
            c.item(id, mx, my);
        } else if let Some(lines) = tip {
            c.tooltip(lines);
        }
    }

    fn click(&mut self, host: &dyn Host, size: [i32; 2], mouse: [f32; 2], button: i32, modifiers: u32) {
        let (left, top) = rules::corner(size);
        let shift = modifiers & kit::SHIFT != 0 || host.has_shift_down();
        if self.screen.click(left, top, mouse, button, shift) == Click::Close {
            self.close = true;
        }
    }

    fn scroll(&mut self, _host: &dyn Host, size: [i32; 2], mouse: [f32; 2], dy: f64, modifiers: u32) {
        let (left, top) = rules::corner(size);
        self.screen.scroll(left, top, mouse, dy, modifiers & kit::SHIFT != 0);
    }

    fn char_typed(&mut self, _host: &dyn Host, c: char) {
        if self.screen.address.focused {
            self.screen.address.insert(c);
        }
    }

    fn key(&mut self, _host: &dyn Host, key: &str, _modifiers: u32) -> bool {
        let address = &mut self.screen.address;
        if !address.focused || key == "key.keyboard.escape" {
            return false;
        }
        // `AddressEditBox.keyPressed`: Enter lets go of the box.
        if key.ends_with("enter") {
            address.focus(false);
            return true;
        }
        address.key(key);
        true
    }

    fn net(&mut self, channel: &str, text: &str) {
        if channel == INVENTORY_CHANNEL {
            self.screen.set_inventory(rules::decode_inventory(text));
        }
    }

    fn tick(&mut self, _host: &dyn Host) {
        self.screen.tick();
    }

    /// `removed()`: the order, the address and the switch go to the server.
    fn closing(&mut self) {
        kit::send(EDIT_CHANNEL, self.screen.edit().encode());
    }

    fn wants_close(&self) -> bool {
        self.close
    }
}
