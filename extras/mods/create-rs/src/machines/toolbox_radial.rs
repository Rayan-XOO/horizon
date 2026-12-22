//! The Toolbox's radial menu (`RadialToolboxMenu`, `ToolboxHandlerClient`, `ToolboxEquipPacket`, `ToolboxDisposeAllPacket`, and
//! `ToolboxHandler`'s range and unequip rules). Every decision, number and message is `create_kinetics::rules::toolbox_radial`;
//! this is the glue:
//!
//! - **Client**: the toolbox key (Left Alt) going down asks the server for the menu (`create:toolbox_request`); the answer opens a
//!   [`screen_kit`] screen (a mod screen frees the mouse, as Create's screen does) that is drawn with Create's `widgets` and
//!   `icons` pieces, picks by the pointer's direction, and closes when the key is let go, telling the server what was chosen. The
//!   hotbar markers of linked slots are drawn by `hud` from the server's `create:toolbox_links`.
//! - **Server**: finds the toolboxes in reach (`ToolboxHandler.getNearest`), builds the menu, and does `ToolboxEquipPacket` and
//!   `ToolboxDisposeAllPacket` on the level tick (a player's own hook can't change their slots). The links themselves are
//!   `toolbox.rs`'s; its tick keeps a linked slot at half a stack.
//!
//! Known differences from Create, for the README:
//! - The key is Left Alt, read with `Host::is_key_down`: it reads the person's physical keys (an agent's key presses never reach
//!   it) and it is not rebindable here. The 1 to 8 keys are the digit keys.
//! - The toolbox list and contents come from the server; see the rules' header for the order, the wheel and the names.
//! - Items are drawn flat (`Host::item`), not as Create's 3D model elements; the half-pixel nudges of the icons are left out.
//! - Nothing is saved in the player's data: a world reload unlinks every slot (see `toolbox.rs`).
//! - Create's `cleanItemNBT` on a returned stack is not applied.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use create_kinetics::rules::gui_textures::Gui;
use create_kinetics::rules::toolbox::{self as boxes, can_share, is_toolbox, colour_of, within_range, Stack};
use create_kinetics::rules::toolbox_radial::{
    self as rules, BoxView, Cell, Compartment, Equip, Menu, Radial, Tip, DEPOSIT, UNEQUIP,
};
use crate::clock::Instant;
use crate::compat::{
    ClientTickPostEvent, EquipmentSlot, Hooks, Host, HudEvent, ItemStack, KeyCode, LevelTickPostEvent, NativeInventoryKind,
    NativeServerPlayer, NetFromClientEvent, NetFromServerEvent,
};

use super::gui_draw::blit;
use super::screen_kit::{self as kit, Ctx, ModScreen};
use super::toolbox as toolbox_state;
use crate::util;

/// GLFW's `KEY_LEFT_ALT`.
const TOOLBELT_KEY: KeyCode = KeyCode(0x156);

struct Radials;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Radials)
}

fn lock<T>(m: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

// --- the server ----------------------------------------------------------------------------------------------------

enum Request {
    Open,
    Equip(Equip),
    Dispose([i32; 3]),
}

/// What the clients said, kept for the level tick (a message arrives with no player swapped in).
static INBOX: Mutex<BTreeMap<u128, Vec<Request>>> = Mutex::new(BTreeMap::new());
/// The last links text each player was sent.
static SENT: Mutex<BTreeMap<u128, String>> = Mutex::new(BTreeMap::new());

fn is_box(host: &dyn Host, pos: [i32; 3]) -> bool {
    is_toolbox(&host.block(pos)) && host.mod_block_entity(pos).is_some()
}

/// The menu's picture of the box at `pos`: its colour, each compartment's item and whether it holds any.
fn view(host: &dyn Host, pos: [i32; 3]) -> Option<BoxView> {
    let colour = colour_of(&host.block(pos))?;
    let (toolbox, _) = toolbox_state::read_box(host, pos)?;
    let compartments = (0..boxes::COMPARTMENTS)
        .map(|c| Compartment {
            item: toolbox.filters[c].as_ref().map(|item| item.id.clone()),
            filled: toolbox.slots[c * boxes::STACKS_PER_COMPARTMENT].is_some(),
        })
        .collect();
    Some(BoxView { pos, colour: colour.to_owned(), compartments })
}

/// `ToolboxHandlerClient.onKeyInput`'s decision, with the contents.
fn menu_for(host: &dyn Host, player: &NativeServerPlayer) -> Option<Menu> {
    let hotbar = usize::from(player.selected_slot).min(rules::HOTBAR - 1);
    let dimension = host.dimension();
    let found: Vec<[i32; 3]> = rules::reachable(player.position).into_iter().filter(|pos| is_box(host, *pos)).collect();
    let found: Vec<BoxView> = rules::nearest(player.position, &found).into_iter().filter_map(|pos| view(host, pos)).collect();
    let link = toolbox_state::state()
        .links
        .get(&player.uuid)
        .and_then(|links| links.get(&hotbar))
        .filter(|link| link.dimension == dimension)
        .map(|link| (link.pos, link.compartment));
    let linked = link.map(|(pos, compartment)| {
        // `canReachToolbox` and the block entity there.
        let reachable = within_range(player.position, pos).then(|| view(host, pos)).flatten();
        (compartment, reachable)
    });
    Menu::choose(hotbar, linked, found)
}

fn set_slot(host: &mut dyn Host, stacks: &mut [Option<ItemStack>], uuid: u128, slot: usize, new: Option<ItemStack>) -> bool {
    let wrote = host.set_inventory_slot_typed(uuid, NativeInventoryKind::Player, slot, stacks[slot].as_ref(), new.clone());
    if wrote.is_ok() {
        stacks[slot] = new;
    }
    wrote.is_ok()
}

fn same_item(a: &ItemStack, b: &ItemStack) -> bool {
    a.item == b.item && a.damage == b.damage && a.extra == b.extra
}

/// `ItemHandlerHelper.insertItemStacked` over `ItemReturnInvWrapper`: the main inventory, never the hotbar. What did not fit.
fn return_to_main(host: &mut dyn Host, stacks: &mut [Option<ItemStack>], uuid: u128, mut rest: ItemStack) -> Option<ItemStack> {
    let max = host.max_stack_size(&rest.item).unwrap_or(64).max(1);
    for slot in 9..36 {
        if rest.count == 0 {
            break;
        }
        let Some(have) = stacks[slot].clone() else { continue };
        if !same_item(&have, &rest) || have.count >= max {
            continue;
        }
        let moved = (max - have.count).min(rest.count);
        let mut grown = have;
        grown.count += moved;
        if set_slot(host, stacks, uuid, slot, Some(grown)) {
            rest.count -= moved;
        }
    }
    for slot in 9..36 {
        if rest.count == 0 {
            break;
        }
        if stacks[slot].is_some() {
            continue;
        }
        let mut put = rest.clone();
        put.count = rest.count.min(max);
        let moved = put.count;
        if set_slot(host, stacks, uuid, slot, Some(put)) {
            rest.count -= moved;
        }
    }
    (rest.count > 0).then_some(rest)
}

/// `ToolboxHandler.unequip`: the slot's link ends; unless `keep`, or the box is out of reach, its stack goes back into the
/// compartment (`ToolboxBlockEntity.unequip`).
fn unequip(host: &mut dyn Host, uuid: u128, position: [f64; 3], stacks: &mut [Option<ItemStack>], hotbar: usize, keep: bool) {
    let Some(link) = toolbox_state::state().links.get_mut(&uuid).and_then(|links| links.remove(&hotbar)) else { return };
    if keep || link.dimension != host.dimension() || !within_range(position, link.pos) || !is_box(&*host, link.pos) {
        return;
    }
    let Some(stack) = stacks[hotbar].clone() else { return };
    let Some((mut toolbox, mut palette)) = toolbox_state::read_box(&*host, link.pos) else { return };
    let put = toolbox_state::to_rules(&*host, &mut palette, &stack);
    let rest = toolbox.distribute_to_compartment(put, link.compartment, false, false);
    let rest_count = rest.map_or(0, |r| r.count);
    if rest_count == stack.count {
        return;
    }
    let mut left = stack;
    left.count = rest_count;
    if set_slot(host, stacks, uuid, hotbar, (rest_count > 0).then_some(left)) {
        toolbox_state::write_box(host, link.pos, &toolbox, &palette);
    }
}

/// `ToolboxEquipPacket.handle`.
fn equip(host: &mut dyn Host, player: &NativeServerPlayer, e: &Equip) {
    let uuid = player.uuid;
    let hotbar = e.hotbar;
    let Some(mut stacks) = host.player_stacks(uuid) else { return };
    let Some(pos) = e.pos else {
        unequip(host, uuid, player.position, &mut stacks, hotbar, false);
        return;
    };
    if !rules::packet_in_reach(player.position, pos) || !is_box(&*host, pos) {
        return;
    }
    unequip(host, uuid, player.position, &mut stacks, hotbar, false);
    if !(0..boxes::COMPARTMENTS as i32).contains(&e.slot) {
        return;
    }
    let compartment = e.slot as usize;
    let Some((mut toolbox, mut palette)) = toolbox_state::read_box(&*host, pos) else { return };
    let Some(filter) = toolbox.filters[compartment].clone() else { return };
    // What the slot holds and does not belong in the compartment goes into the box (in limited mode), the rest to the inventory.
    if let Some(stack) = stacks[hotbar].clone() {
        let held = toolbox_state::to_rules(&*host, &mut palette, &stack);
        if !can_share(&held.item, &filter) {
            let rest = toolbox.insert_stacked(held, true);
            let mut leftover: Option<ItemStack> = rest.and_then(|r: Stack| toolbox_state::to_real(&palette, &r));
            if let Some(rest) = leftover.take() {
                leftover = return_to_main(host, &mut stacks, uuid, rest);
            }
            let left_count = leftover.as_ref().map_or(0, |s| s.count);
            if left_count != stack.count {
                if set_slot(host, &mut stacks, uuid, hotbar, leftover) {
                    toolbox_state::write_box(host, pos, &toolbox, &palette);
                }
            }
        }
    }
    let dimension = host.dimension();
    let tick = util::game_time(&*host);
    let mut state = toolbox_state::state();
    let links = state.links.entry(uuid).or_default();
    // `ToolboxBlockEntity.connectPlayer`: the same compartment of the same box follows one slot of a player.
    let previous: Vec<usize> = links
        .iter()
        .filter(|(slot, link)| **slot != hotbar && link.pos == pos && link.dimension == dimension && link.compartment == compartment)
        .map(|(slot, _)| *slot)
        .collect();
    links.insert(hotbar, toolbox_state::Link { dimension, pos, compartment });
    state.seen.insert(uuid, toolbox_state::Seen { dimension, position: player.position, tick });
    drop(state);
    for slot in previous {
        unequip(host, uuid, player.position, &mut stacks, slot, false);
    }
}

/// `ToolboxDisposeAllPacket.handle`: every linked slot to this box lets go, and the whole inventory goes into it (limited mode).
fn dispose(host: &mut dyn Host, player: &NativeServerPlayer, pos: [i32; 3]) {
    let uuid = player.uuid;
    if !rules::packet_in_reach(player.position, pos) || !is_box(&*host, pos) {
        return;
    }
    let Some(mut stacks) = host.player_stacks(uuid) else { return };
    let dimension = host.dimension();
    let Some((mut toolbox, mut palette)) = toolbox_state::read_box(&*host, pos) else { return };
    for slot in 0..36 {
        if slot < rules::HOTBAR {
            let linked_here = toolbox_state::state()
                .links
                .get(&uuid)
                .and_then(|links| links.get(&slot))
                .is_some_and(|link| link.pos == pos && link.dimension == dimension);
            if linked_here {
                unequip(host, uuid, player.position, &mut stacks, slot, true);
            }
        }
        let Some(stack) = stacks[slot].clone() else { continue };
        let put = toolbox_state::to_rules(&*host, &mut palette, &stack);
        let rest = toolbox.insert_stacked(put, true);
        let rest_count = rest.map_or(0, |r| r.count);
        if rest_count != stack.count {
            let mut left = stack;
            left.count = rest_count;
            set_slot(host, &mut stacks, uuid, slot, (rest_count > 0).then_some(left));
        }
    }
    toolbox_state::write_box(host, pos, &toolbox, &palette);
}

/// What a player's hotbar markers say now.
fn links_text(host: &dyn Host, player: &NativeServerPlayer) -> Option<String> {
    let dimension = host.dimension();
    let state = toolbox_state::state();
    let links = state.links.get(&player.uuid)?;
    let list: Vec<(usize, bool)> = links
        .iter()
        .filter(|(_, link)| link.dimension == dimension)
        .map(|(slot, link)| (*slot, within_range(player.position, link.pos)))
        .collect();
    Some(rules::encode_links(usize::from(player.selected_slot).min(rules::HOTBAR - 1), &list))
}

fn sync_links(host: &mut dyn Host, player: &NativeServerPlayer) {
    let text = links_text(&*host, player).filter(|t| !t.ends_with(';'));
    let last = lock(&SENT).get(&player.uuid).cloned();
    let text = match text {
        Some(text) => text,
        // No links: one canonical line, said once after the last of them went.
        None => {
            let empty = rules::encode_links(0, &[]);
            if last.as_ref().is_none_or(|l| *l == empty) {
                return;
            }
            empty
        }
    };
    if last.as_ref() != Some(&text) && host.net_send_to_player(player.uuid, rules::LINKS_CHANNEL, text.as_bytes()).is_ok() {
        lock(&SENT).insert(player.uuid, text);
    }
}

// --- the client ----------------------------------------------------------------------------------------------------

#[derive(Default)]
struct Client {
    was_down: bool,
    cooldown: u8,
    selected: usize,
    links: Vec<(usize, bool)>,
}

static CLIENT: Mutex<Client> = Mutex::new(Client { was_down: false, cooldown: 0, selected: 0, links: Vec::new() });

/// The screen: `RadialToolboxMenu`.
struct Menus {
    radial: Radial,
    opened: Instant,
    close: bool,
}

impl Menus {
    fn ticks(&self, now: Instant) -> f32 {
        now.duration_since(self.opened).as_secs_f32() * 20.0
    }

    fn centre(size: [i32; 2]) -> [f32; 2] {
        [(size[0] / 2) as f32, (size[1] / 2) as f32]
    }

    /// Sends what an outcome says and closes if it asks.
    fn apply(&mut self, out: rules::Outcome) -> bool {
        for message in &out.messages {
            kit::send(message.channel(), message.text());
        }
        if out.close {
            self.close = true;
            lock(&CLIENT).cooldown = rules::COOLDOWN;
        }
        out.consumed
    }
}

fn piece(c: &mut Ctx<'_>, g: &Gui, x: f32, y: f32, flat: u32) {
    let (x, y) = (x.round() as i32, y.round() as i32);
    if !blit(c.host, c.batch, &g.render(x, y)) {
        c.fill(x, y, g.w, g.h, flat);
    }
}

fn centred(c: &mut Ctx<'_>, tip: &Tip, at: [i32; 2]) {
    let width = c.text_width(&tip.text) as i32;
    c.text(&tip.text, at[0] - width / 2, at[1], if tip.gold { rules::GOLD } else { rules::WHITE }, false);
}

impl ModScreen for Menus {
    fn render(&mut self, c: &mut Ctx<'_>) {
        let ticks = self.ticks(Instant::now(c.host));
        let fade = rules::fade(ticks);
        let [w, h] = c.size;
        c.fill(0, 0, w, h, rules::backdrop(ticks));
        let [cx, cy] = Self::centre(c.size);
        self.radial.update_hover(c.mouse[0] - cx, c.mouse[1] - cy);
        let scroll = self.radial.scroll_mode;
        let hovered = self.radial.hovered;

        if self.radial.state == rules::State::Detach {
            let inactive = [cx - 12.0, cy - 12.0];
            piece(c, &rules::TOOLBELT_INACTIVE_SLOT, inactive[0], inactive[1], 0xFF_6E6E6E);
            c.item("create:brown_toolbox", (cx - 9.0) as i32, (cy - 9.0) as i32);
            let at = rules::detach_corner(fade);
            let (x, y) = (cx + at[0], cy + at[1]);
            piece(c, &rules::TOOLBELT_SLOT, x, y, 0xFF_8B8B8B);
            piece(c, &rules::I_DISABLE, x + 3.0, y + 3.0, 0xFF_C04040);
            if !scroll && hovered == UNEQUIP {
                piece(c, &rules::TOOLBELT_SLOT_HIGHLIGHT, x - 1.0, y - 1.0, 0xFF_FFAA00);
            }
        } else {
            let at = rules::deposit_corner(fade);
            let (x, y) = (cx + at[0], cy + at[1]);
            piece(c, &rules::TOOLBELT_SLOT, x, y, 0xFF_8B8B8B);
            piece(c, &rules::I_TOOLBOX, x + 3.0, y + 3.0, 0xFF_B08040);
            if !scroll && hovered == DEPOSIT {
                piece(c, &rules::TOOLBELT_SLOT_HIGHLIGHT, x - 1.0, y - 1.0, 0xFF_FFAA00);
            }
            for slot in 0..boxes::COMPARTMENTS {
                let Some(cell) = self.radial.cell(slot) else { continue };
                let at = rules::ring_corner(slot, fade);
                let (x, y) = (cx + at[0], cy + at[1]);
                match cell {
                    Cell::Empty => piece(c, &rules::TOOLBELT_EMPTY_SLOT, x, y, 0xFF_555555),
                    Cell::Item { id, inactive, highlight } => {
                        let back = if inactive { &rules::TOOLBELT_INACTIVE_SLOT } else { &rules::TOOLBELT_SLOT };
                        piece(c, back, x, y, if inactive { 0xFF_6E6E6E } else { 0xFF_8B8B8B });
                        c.item(&id, (x + 3.0).round() as i32, (y + 3.0).round() as i32);
                        if highlight {
                            piece(c, &rules::TOOLBELT_SLOT_HIGHLIGHT, x - 1.0, y - 1.0, 0xFF_FFAA00);
                        }
                    }
                    Cell::Box { item, highlight } => {
                        piece(c, &rules::TOOLBELT_SLOT, x, y, 0xFF_8B8B8B);
                        c.item(&item, (x + 3.0).round() as i32, (y + 3.0).round() as i32);
                        if highlight {
                            piece(c, &rules::TOOLBELT_SLOT_HIGHLIGHT, x - 1.0, y - 1.0, 0xFF_FFAA00);
                        }
                    }
                }
            }
            if self.radial.centre_slot() {
                piece(c, &rules::TOOLBELT_SLOT, cx - 12.0, cy - 12.0, 0xFF_8B8B8B);
                let icon = if scroll { &rules::I_REFRESH } else { &rules::I_FLIP };
                piece(c, icon, cx - 9.0, cy - 9.0, 0xFF_B0B0B0);
                if !scroll && hovered == UNEQUIP {
                    piece(c, &rules::TOOLBELT_SLOT_HIGHLIGHT, cx - 13.0, cy - 13.0, 0xFF_FFAA00);
                }
            }
        }

        if rules::tip_visible(fade) {
            let held = c
                .host
                .equipment(EquipmentSlot::MainHand)
                .map(|stack| rules::title_of(&stack.item))
                .unwrap_or_default();
            if let Some(tip) = self.radial.tip(&held) {
                centred(c, &tip, rules::tip_at(c.size));
            }
        }
    }

    fn click(&mut self, _: &dyn Host, size: [i32; 2], mouse: [f32; 2], button: i32, _: u32) {
        let [cx, cy] = Self::centre(size);
        self.radial.update_hover(mouse[0] - cx, mouse[1] - cy);
        let out = self.radial.click(button);
        self.apply(out);
    }

    fn scroll(&mut self, _: &dyn Host, size: [i32; 2], mouse: [f32; 2], dy: f64, _: u32) {
        let [cx, cy] = Self::centre(size);
        let (dx, dy_pos) = (mouse[0] - cx, mouse[1] - cy);
        self.radial.scroll(dy, dx * dx + dy_pos * dy_pos);
    }

    fn key(&mut self, _: &dyn Host, key: &str, _: u32) -> bool {
        let Some(digit) = key.strip_prefix("key.keyboard.").and_then(|d| d.parse::<usize>().ok()) else { return false };
        if !(1..=8).contains(&digit) {
            return false;
        }
        let out = self.radial.hotbar_key(digit - 1);
        self.apply(out)
    }

    /// `keyReleased`: letting go of the key closes the menu.
    fn tick(&mut self, host: &dyn Host) {
        if !host.is_key_down(TOOLBELT_KEY) {
            self.close = true;
        }
    }

    /// `removed()`.
    fn closing(&mut self) {
        for message in self.radial.finish() {
            kit::send(message.channel(), message.text());
        }
    }

    fn wants_close(&self) -> bool {
        self.close
    }
}

impl Hooks for Radials {
    // ---- the server -------------------------------------------------------------------------------

    fn net_from_client(&self, _: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        let request = match event.channel {
            rules::REQUEST_CHANNEL => Request::Open,
            rules::EQUIP_CHANNEL => {
                let Some(e) = std::str::from_utf8(event.data).ok().and_then(Equip::decode) else { return };
                Request::Equip(e)
            }
            rules::DISPOSE_CHANNEL => {
                let Some(pos) = std::str::from_utf8(event.data).ok().and_then(rules::decode_pos) else { return };
                Request::Dispose(pos)
            }
            _ => return,
        };
        let mut inbox = lock(&INBOX);
        let queue = inbox.entry(event.player).or_default();
        if queue.len() < 32 {
            queue.push(request);
        }
    }

    fn level_tick_post(&self, host: &mut dyn Host, _: &mut LevelTickPostEvent<'_>) {
        if host.window() {
            return;
        }
        let dimension = host.dimension();
        let players: Vec<NativeServerPlayer> = host.server_players().into_iter().filter(|p| p.dimension == dimension).collect();
        for player in &players {
            let requests = lock(&INBOX).remove(&player.uuid).unwrap_or_default();
            for request in requests {
                if player.game_mode == util::SPECTATOR {
                    continue;
                }
                match request {
                    Request::Open => {
                        if let Some(menu) = menu_for(&*host, player) {
                            let _ = host.net_send_to_player(player.uuid, rules::MENU_CHANNEL, menu.encode().as_bytes());
                        }
                    }
                    Request::Equip(e) => {
                        equip(host, player, &e);
                    }
                    Request::Dispose(pos) => {
                        dispose(host, player, pos);
                    }
                }
            }
            // The markers follow the links and the selected slot; a change goes out at once.
            sync_links(host, player);
        }
    }

    // ---- the client -------------------------------------------------------------------------------

    fn client_tick_post(&self, host: &mut dyn Host, _: &mut ClientTickPostEvent) {
        if !host.window() {
            return;
        }
        let down = host.is_key_down(TOOLBELT_KEY);
        let edge = {
            let mut client = lock(&CLIENT);
            let edge = down && !client.was_down;
            client.was_down = down;
            // `ToolboxHandlerClient.clientTick`.
            if client.cooldown > 0 && !down {
                client.cooldown -= 1;
            }
            edge && client.cooldown == 0
        };
        if edge && !kit::is_open() && host.playing() {
            let _ = host.net_send_to_server(rules::REQUEST_CHANNEL, b"");
        }
    }

    fn net_from_server(&self, host: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        let Ok(text) = std::str::from_utf8(event.data) else { return };
        match event.channel {
            rules::MENU_CHANNEL => {
                let Some(menu) = Menu::decode(text) else { return };
                // The key was let go while the answer came: nothing opens.
                if !host.is_key_down(TOOLBELT_KEY) || kit::is_open() || !host.playing() {
                    return;
                }
                let screen = Menus { radial: Radial::new(menu), opened: Instant::now(&*host), close: false };
                kit::open(host, Box::new(screen));
            }
            rules::LINKS_CHANNEL => {
                if let Some((selected, links)) = rules::decode_links(text) {
                    let mut client = lock(&CLIENT);
                    client.selected = selected;
                    client.links = links;
                }
            }
            _ => {}
        }
    }

    /// `ToolboxHandlerClient.renderOverlay`: the markers under the linked hotbar slots.
    fn hud(&self, host: &mut dyn Host, event: &mut HudEvent<'_>) {
        let (selected, links) = {
            let client = lock(&CLIENT);
            if client.links.is_empty() {
                return;
            }
            (client.selected, client.links.clone())
        };
        let Some(state) = host.client_state() else { return };
        if state.gui_hidden {
            return;
        }
        let size = [event.batch.width as i32, event.batch.height as i32];
        for (slot, near) in links {
            let (g, x, y) = rules::marker(slot, slot == selected, near, size);
            blit(&*host, event.batch, &g.render(x, y));
        }
    }
}
