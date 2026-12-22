//! The server's half of the screens of the List, Attribute and Package Filters and the Linked Controller (`FilterMenu`,
//! `AttributeFilterMenu`, `PackageFilterMenu`, `LinkedControllerMenu`, `FilterScreenPacket`). The client half is
//! `item_screen_client.rs`; what the screens show and say, and the codecs, are `create_kinetics::rules::item_screen`.
//!
//! A screen is a session: the held item is the truth. Each tick the session reads the player's inventory and the held item,
//! applies what the screen said (`Edit`s, kept for the tick because a message arrives with no player swapped in), writes the
//! edited item back into the hotbar slot it was opened from, and sends the view when it changed. The session ends when the
//! held item is not that item any more (`containerTick`: `ItemStack.matches(mainHand, contentHolder)`), or the screen closes.
//!
//! Opening: a List, Attribute or Package Filter is opened by a click without sneaking (`FilterItem.use`; a reference item in
//! the other hand still edits by clicks as before, `filter.rs`), a Linked Controller by a click while sneaking
//! (`LinkedControllerItem.use`).
//!
//! Known differences from Create, for the README (the rest are in the rules' header):
//! - The screen shows the player's inventory as a picture and picks copies from it (nothing is taken from it).
//! - The edited item is written into the hotbar slot the screen was opened from, a tick after each message.
//! - The Attribute Filter's reference item is kept by the session only, as Create's ghost slot is not saved in the item.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use create_kinetics::rules::filter::{self as rules, Attribute};
use create_kinetics::rules::item_screen::{
    Edit, Kind, Selected, View, CLOSE_CHANNEL, EDIT_CHANNEL, INVENTORY_SLOTS, OPEN_CHANNEL, VIEW_CHANNEL,
};
use create_kinetics::rules::linked_controller as controller;
use crate::compat::{
    Flow, Hooks, Host, ItemStack, LevelTickPostEvent, NativeInventoryKind, NetFromClientEvent, Tag, UseItemEvent, UseItemOnEvent,
};

use super::filter::{self, ItemFacts};
use super::{linked_controller, package};
use crate::util;

struct Screens;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Screens)
}

/// A player's open screen.
struct Session {
    kind: Kind,
    /// The hotbar slot the item was in when the screen opened.
    slot: usize,
    /// The Attribute Filter's reference item.
    reference: Option<ItemStack>,
    /// The last view sent.
    sent: String,
}

static SESSIONS: Mutex<BTreeMap<u128, Session>> = Mutex::new(BTreeMap::new());
static INBOX: Mutex<BTreeMap<u128, Vec<Edit>>> = Mutex::new(BTreeMap::new());

fn lock<T>(m: &'static Mutex<T>) -> std::sync::MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Blocks a Package Filter in the hand is used on by their own hooks, not opened over. The Post Box is a family
/// (`create:white_postbox` …, `create:package_postbox`) and the Frogport an entity (`create:package_frogport`), never
/// named `create:postbox` or `create:frogport`; both open their own screens.
const PACKAGE_TAKERS: &[&str] = &[
    "create:packager",
    "create:repackager",
    "create:stock_link",
    "create:redstone_requester",
    "create:factory_gauge",
];

// --- reading and writing the items ------------------------------------------------------------------------------

fn id_of(stack: &ItemStack) -> String {
    (&*stack.item).to_owned()
}

fn component<'a>(stack: &'a ItemStack, id: &str) -> Option<&'a Tag> {
    stack.data()?.other(id)
}

/// A List Filter's items by slot (`FILTER_ITEMS`: `{slot, item}` entries; the list's gaps are kept).
fn list_slots(stack: &ItemStack) -> Vec<Option<ItemStack>> {
    let mut slots = vec![None; Kind::List.ghost_count()];
    if let Some(Tag::List(entries)) = component(stack, rules::FILTER_ITEMS) {
        for entry in entries {
            let slot = match entry.get("slot") {
                Some(Tag::Int(slot)) => *slot as usize,
                _ => 0,
            };
            if let (Some(place), Some(item)) = (slots.get_mut(slot), entry.get("item").and_then(util::stack_of)) {
                *place = Some(item);
            }
        }
    }
    slots
}

fn write_list_slots(host: &dyn Host, stack: &mut ItemStack, slots: &[Option<ItemStack>], blacklist: bool, respect: bool) {
    let entries = slots
        .iter()
        .enumerate()
        .filter_map(|(slot, item)| {
            let mut entry = crate::compat::Compound::new();
            entry.insert("slot".into(), Tag::Int(slot as i32));
            entry.insert("item".into(), util::stack_tag(item.as_ref()?));
            Some(Tag::Compound(entry))
        })
        .collect();
    let _ = host.set_component(stack, rules::FILTER_ITEMS, Tag::List(entries));
    let _ = host.set_component(stack, rules::FILTER_ITEMS_BLACKLIST, Tag::Byte(i8::from(blacklist)));
    let _ = host.set_component(stack, rules::FILTER_ITEMS_RESPECT_NBT, Tag::Byte(i8::from(respect)));
}

fn one_of(stack: &ItemStack) -> ItemStack {
    let mut one = stack.clone();
    one.count = 1;
    one
}

/// The attributes of the reference item, in the order the selector steps through.
fn options_of(host: &dyn Host, reference: Option<&ItemStack>) -> Vec<Attribute> {
    reference.map(|stack| rules::all_attributes(&ItemFacts { host: Some(host), stack })).unwrap_or_default()
}

fn view_of(host: &dyn Host, session: &Session, stack: &ItemStack, inventory: &[Option<ItemStack>]) -> View {
    let mut view = View::new(session.kind);
    view.held = id_of(stack);
    view.inventory = (0..INVENTORY_SLOTS)
        .map(|i| inventory.get(i).and_then(|s| s.as_ref()).map(|s| (id_of(s), s.count)))
        .collect();
    match session.kind {
        Kind::List => {
            view.ghosts = list_slots(stack).iter().map(|s| s.as_ref().map(id_of)).collect();
            view.blacklist = filter::flag(stack, rules::FILTER_ITEMS_BLACKLIST);
            view.respect_nbt = filter::flag(stack, rules::FILTER_ITEMS_RESPECT_NBT);
        }
        Kind::Attribute => {
            view.ghosts = vec![session.reference.as_ref().map(id_of), None];
            view.mode = filter::read_attributes(stack).mode;
            view.selected = filter::attribute_list(stack)
                .iter()
                .map(|(attribute, inverted)| Selected {
                    label: attribute.describe(*inverted),
                    base: attribute.describe(false),
                    inverted: *inverted,
                })
                .collect();
            view.options = options_of(host, session.reference.as_ref()).iter().map(|a| a.describe(false)).collect();
        }
        Kind::Package => view.address = package::address(stack),
        Kind::Controller => view.ghosts = linked_controller::items_of(stack).iter().map(|s| s.as_ref().map(id_of)).collect(),
    }
    view
}

/// Applies one edit to the held item (and the session). True when the item changed.
fn apply(host: &dyn Host, session: &mut Session, stack: &mut ItemStack, inventory: &[Option<ItemStack>], edit: &Edit) -> bool {
    let kind = session.kind;
    match edit {
        Edit::SetGhost { slot, from } => {
            let slot = *slot as usize;
            if !kind.ghost_editable(slot) {
                return false;
            }
            // A copy of what the inventory really holds there, if it is still the item the screen saw.
            let copy = match from {
                None => None,
                Some((index, id)) => match inventory.get(*index as usize).and_then(|s| s.as_ref()) {
                    Some(have) if &*have.item == id.as_str() => Some(one_of(have)),
                    _ => return false,
                },
            };
            match kind {
                Kind::Attribute => {
                    session.reference = copy;
                    false
                }
                Kind::List => {
                    let mut slots = list_slots(stack);
                    if slots[slot] == copy {
                        return false;
                    }
                    slots[slot] = copy;
                    let (blacklist, respect) =
                        (filter::flag(stack, rules::FILTER_ITEMS_BLACKLIST), filter::flag(stack, rules::FILTER_ITEMS_RESPECT_NBT));
                    write_list_slots(host, stack, &slots, blacklist, respect);
                    true
                }
                Kind::Controller => {
                    let mut slots = linked_controller::items_of(stack);
                    if slots[slot] == copy {
                        return false;
                    }
                    slots[slot] = copy;
                    let _ = host.set_component(stack, controller::COMPONENT, Tag::Compound(linked_controller::tag_of_items(&slots)));
                    true
                }
                Kind::Package => false,
            }
        }
        Edit::Blacklist(on) | Edit::Respect(on) if kind == Kind::List => {
            let slots = list_slots(stack);
            let (mut blacklist, mut respect) =
                (filter::flag(stack, rules::FILTER_ITEMS_BLACKLIST), filter::flag(stack, rules::FILTER_ITEMS_RESPECT_NBT));
            match edit {
                Edit::Blacklist(_) => blacklist = *on,
                _ => respect = *on,
            }
            write_list_slots(host, stack, &slots, blacklist, respect);
            true
        }
        Edit::AttributeMode(mode) if kind == Kind::Attribute => {
            filter::write_attributes(host, stack, *mode, &filter::attribute_list(stack));
            true
        }
        Edit::Clear => match kind {
            Kind::List => {
                // `clearContents` keeps the two settings.
                let (blacklist, respect) =
                    (filter::flag(stack, rules::FILTER_ITEMS_BLACKLIST), filter::flag(stack, rules::FILTER_ITEMS_RESPECT_NBT));
                write_list_slots(host, stack, &[], blacklist, respect);
                true
            }
            Kind::Controller => {
                let _ = host.set_component(
                    stack,
                    controller::COMPONENT,
                    Tag::Compound(linked_controller::tag_of_items(&vec![None; controller::FREQUENCY_SLOTS])),
                );
                true
            }
            Kind::Attribute => {
                filter::write_attributes(host, stack, filter::read_attributes(stack).mode, &[]);
                true
            }
            Kind::Package => {
                package::set_address(host, stack, "");
                true
            }
        },
        Edit::AddAttribute { index, inverted } if kind == Kind::Attribute => {
            let Some(attribute) = options_of(host, session.reference.as_ref()).into_iter().nth(*index as usize) else {
                return false;
            };
            let mut tests = filter::attribute_list(stack);
            if tests.iter().any(|(existing, _)| *existing == attribute) {
                return false;
            }
            tests.push((attribute, *inverted));
            filter::write_attributes(host, stack, filter::read_attributes(stack).mode, &tests);
            true
        }
        Edit::Address(text) if kind == Kind::Package => {
            if package::address(stack) == *text && package::address_of(stack).is_some() {
                return false;
            }
            package::set_address(host, stack, text);
            true
        }
        _ => false,
    }
}

fn send_view(host: &mut dyn Host, uuid: u128, session: &mut Session, view: &View) {
    let text = view.encode();
    if text != session.sent && host.net_send_to_player(uuid, VIEW_CHANNEL, text.as_bytes()).is_ok() {
        session.sent = text;
    }
}

/// Opens the screen of the item `stack` held in hotbar slot `slot`.
pub(super) fn open(host: &mut dyn Host, uuid: u128, slot: usize, stack: &ItemStack) -> bool {
    let Some(kind) = Kind::for_item(&stack.item) else {
        return false;
    };
    let mut session = Session { kind, slot, reference: None, sent: String::new() };
    let inventory = host.player_stacks(uuid).unwrap_or_default();
    let view = view_of(&*host, &session, stack, &inventory);
    let text = view.encode();
    if host.net_send_to_player(uuid, OPEN_CHANNEL, text.as_bytes()).is_err() {
        return false;
    }
    session.sent = text;
    lock(&INBOX).remove(&uuid);
    lock(&SESSIONS).insert(uuid, session);
    true
}

fn close(host: &mut dyn Host, uuid: u128, tell: bool) {
    lock(&SESSIONS).remove(&uuid);
    lock(&INBOX).remove(&uuid);
    if tell {
        let _ = host.net_send_to_player(uuid, CLOSE_CHANNEL, b"");
    }
}

/// Whether a click with `stack` in the main hand opens a screen for the other two items (the filters open from `filter.rs`).
fn wants_open(player_sneaking: bool, stack: &ItemStack) -> bool {
    match Kind::for_item(&stack.item) {
        Some(Kind::Package) => !player_sneaking,
        Some(Kind::Controller) => player_sneaking,
        _ => false,
    }
}

fn click(host: &mut dyn Host, stack: &ItemStack) -> Flow {
    let Some(player) = host.acting_player() else {
        return Flow::Continue;
    };
    // `player.mayBuild()`, and the main hand's click only.
    if player.game_mode >= 2 || !wants_open(player.sneaking, stack) || host.held_stack(player.uuid).as_ref() != Some(stack) {
        return Flow::Continue;
    }
    open(host, player.uuid, usize::from(player.selected_slot), stack);
    Flow::Cancel
}

impl Hooks for Screens {
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        let Some(kind) = Kind::for_item(&event.stack.item) else {
            return Flow::Continue;
        };
        let block = host.block(event.pos);
        let skip = match kind {
            Kind::Package => PACKAGE_TAKERS.contains(&block.as_str()) || filter::TAKES_A_FILTER.contains(&block.as_str()),
            Kind::Controller => block == "create:lectern_controller",
            _ => true,
        };
        if skip {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else {
            return Flow::Continue;
        };
        if !wants_open(player.sneaking, event.stack) {
            return Flow::Continue;
        }
        if !util::first_click(host, player.uuid, event.pos) {
            return Flow::Cancel;
        }
        click(host, event.stack)
    }

    fn use_item(&self, host: &mut dyn Host, event: &mut UseItemEvent<'_>) -> Flow {
        let Some(player) = host.acting_player() else {
            return Flow::Continue;
        };
        if !wants_open(player.sneaking, event.stack) {
            return Flow::Continue;
        }
        if util::click_repeated_anywhere(host, player.uuid) {
            return Flow::Cancel;
        }
        let at = [player.position[0] as i32, player.position[1] as i32, player.position[2] as i32];
        util::click_taken(host, player.uuid, at);
        click(host, event.stack)
    }

    /// What a screen says is kept for the tick (a message arrives with no player swapped in).
    fn net_from_client(&self, _: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        if event.channel != EDIT_CHANNEL {
            return;
        }
        let Some(edit) = std::str::from_utf8(event.data).ok().and_then(Edit::decode) else {
            return;
        };
        if !lock(&SESSIONS).contains_key(&event.player) {
            return;
        }
        let mut inbox = lock(&INBOX);
        let queue = inbox.entry(event.player).or_default();
        if queue.len() < 64 {
            queue.push(edit);
        }
    }

    fn level_tick_post(&self, host: &mut dyn Host, _: &mut LevelTickPostEvent<'_>) {
        if host.window() || lock(&SESSIONS).is_empty() {
            return;
        }
        let players: Vec<u128> = lock(&SESSIONS).keys().copied().collect();
        for uuid in players {
            let Some(mut session) = lock(&SESSIONS).remove(&uuid) else { continue };
            let edits = lock(&INBOX).remove(&uuid).unwrap_or_default();
            let Some(inventory) = host.player_stacks(uuid) else {
                // Not in this level (or in the middle of a hook): try again next tick.
                lock(&SESSIONS).insert(uuid, session);
                continue;
            };
            let held = host.held_stack(uuid).filter(|held| Kind::for_item(&held.item) == Some(session.kind));
            let Some(held) = held.filter(|held| inventory.get(session.slot).and_then(|s| s.as_ref()) == Some(held)) else {
                let _ = host.net_send_to_player(uuid, CLOSE_CHANNEL, b"");
                continue;
            };
            let mut working = held.clone();
            let mut changed = false;
            let mut closing = false;
            for edit in &edits {
                if *edit == Edit::Close {
                    closing = true;
                    break;
                }
                changed |= apply(&*host, &mut session, &mut working, &inventory, edit);
            }
            let mut inventory = inventory;
            if changed {
                let wrote = host.set_inventory_slot_typed(uuid, NativeInventoryKind::Player, session.slot, Some(&held), Some(working.clone()));
                if wrote.is_ok() {
                    if let Some(place) = inventory.get_mut(session.slot) {
                        *place = Some(working.clone());
                    }
                } else {
                    working = held;
                }
            }
            if closing {
                continue;
            }
            let view = view_of(&*host, &session, &working, &inventory);
            send_view(host, uuid, &mut session, &view);
            lock(&SESSIONS).insert(uuid, session);
        }
    }
}

/// Ends a player's screen (they left, or died).
#[allow(dead_code)]
pub(super) fn end(host: &mut dyn Host, uuid: u128) {
    close(host, uuid, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_package_filter_and_the_controller_open_from_here() {
        let package = ItemStack { item: "create:package_filter".into(), count: 1, damage: 0, extra: None };
        let controller = ItemStack { item: "create:linked_controller".into(), count: 1, damage: 0, extra: None };
        let list = ItemStack { item: "create:filter".into(), count: 1, damage: 0, extra: None };
        assert!(wants_open(false, &package) && !wants_open(true, &package));
        assert!(wants_open(true, &controller) && !wants_open(false, &controller));
        assert!(!wants_open(false, &list));
    }
}
