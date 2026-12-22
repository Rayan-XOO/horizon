//! The server's half of the Stock Ticker's screens (`StockKeeperRequestMenu`, `StockKeeperCategoryMenu`, `LogisticalStockRequestPacket`,
//! `LogisticalStockResponsePacket`, `PackageOrderRequestPacket`, `StockKeeperLockPacket`, `StockKeeperCategoryEditPacket`,
//! `StockKeeperCategoryHidingPacket`, `StockKeeperCategoryRefundPacket`, `StockTickerInteractionHandler`). The client's half is
//! `stock_screen_client.rs`; what the screens show and say, and the codecs, are `create_kinetics::rules::stock_screen`,
//! `stock_categories` and `stock_grid`.
//!
//! Opening:
//! - The request screen opens from the shopkeeper seated beside a ticker (`interact_entity`; a Shopping List in the hand is handed over
//!   instead, as in Create) and from a Blaze Burner beside a ticker, and from `/stock screen` (no keeper needed).
//! - The category screen opens from the ticker block when a keeper is present (`StockTickerBlock.useItemOn`) and from `/stock categories`.
//!
//! A screen is a session. A message arrives with no player swapped in, so it is kept for the level tick, which answers it with the
//! player's own view (their inventory, the network's stock, the ticker's block entity), closes the screen when the player is too far,
//! the ticker is gone or the keeper left, and refuses what the player may not do (`mayInteract`, `mayAdministrate`).
//!
//! The stock is sent as `LogisticalStockResponsePacket` does: in parts of a hundred, the most first, already sorted into the ticker's
//! categories. A kind is named on the wire by a number the session hands out (`keys`), so an order says `(kind, count)` and the server
//! looks the stack up itself: nothing the client invents can be ordered. An order is checked against a fresh, accurate stock again
//! (`revalidateOrders`) before it is sent.
//!
//! The ticker keeps its categories as a list of filter stacks (`Categories`) and, for each player, which of them are folded
//! (`HiddenCategories`: `hiddenCategoriesByPlayer`).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use create_kinetics::rules::filter_items::ITEM_TAGS;
use create_kinetics::rules::logistics_network::Freq;
use create_kinetics::rules::package::Context;
use create_kinetics::rules::stock_categories::{self as categories_rules, CategoryEntry, Edit, InvSlot};
use create_kinetics::rules::stock_screen::{
    self as rules, Chunk, Down, Open, Up, WireEntry, DOWN_CHANNEL, MAX_KINDS, REACH, UP_CHANNEL,
};
use create_kinetics::rules::stock_ticker::{self as ticker_rules, OrderList, OrderRequest};
use create_kinetics::Pos;
use crate::compat::{
    Flow, Hooks, Host, InteractEntityEvent, ItemStack, LevelTickPostEvent, NativeInventoryKind, NetFromClientEvent, RightClickBlockEvent,
    Tag, Text, UseItemOnEvent,
};

use super::logistics as network;
use super::stock_ticker as ticker;
use super::{filter, seat, table_cloth};
use crate::util;

struct Screens;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Screens)
}

const CATEGORIES: &str = "Categories";
const HIDDEN: &str = "HiddenCategories";
const CUSTOM_NAME: &str = "minecraft:custom_name";
const HEATER: &str = "create:blaze_burner";

/// The most a player can say in a tick (a refresh, a few tags, an order, the end).
const INBOX_LIMIT: usize = 24;
/// The most categories a ticker keeps.
const MAX_CATEGORIES: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Request,
    Categories,
}

struct Session {
    mode: Mode,
    ticker: Pos,
    dimension: String,
    /// The request screen's keeper has to stay (`isKeeperPresent`); a command's screen has none.
    needs_keeper: bool,
    /// The kinds named to the screen so far, by the number they went with.
    keys: Vec<ItemStack>,
}

static SESSIONS: Mutex<BTreeMap<u128, Session>> = Mutex::new(BTreeMap::new());
static INBOX: Mutex<BTreeMap<u128, Vec<Up>>> = Mutex::new(BTreeMap::new());

fn lock<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

// --- the ticker's data ---------------------------------------------------------------------------------------------------

/// The ticker's categories' filters, in order (`categories`): `None` for an empty slot.
fn categories_of(host: &dyn Host, pos: Pos) -> Vec<Option<ItemStack>> {
    let Some(entity) = host.mod_block_entity(pos) else { return Vec::new() };
    match util::get(&entity.nbt, CATEGORIES) {
        Some(Tag::List(entries)) => entries.iter().map(util::stack_of).collect(),
        _ => Vec::new(),
    }
}

fn categories_tag(list: &[Option<ItemStack>]) -> Tag {
    Tag::List(
        list.iter()
            .map(|slot| match slot {
                Some(stack) => util::stack_tag(stack),
                None => Tag::Compound(crate::compat::Compound::new()),
            })
            .collect(),
    )
}

fn custom_name(stack: &ItemStack) -> Option<String> {
    stack.data().and_then(|data| data.custom_name_plain()).filter(|name| !name.is_empty())
}

/// A filter's hover name.
fn hover_name(stack: &ItemStack) -> String {
    custom_name(stack).unwrap_or_else(|| categories_rules::title_of(&stack.item))
}

fn hidden_of(host: &dyn Host, pos: Pos, uuid: u128) -> Vec<i32> {
    let Some(entity) = host.mod_block_entity(pos) else { return Vec::new() };
    let Some(Tag::List(entries)) = util::get(&entity.nbt, HIDDEN) else { return Vec::new() };
    let id = format!("{uuid:032x}");
    for entry in entries {
        if let (Some(Tag::String(who)), Some(Tag::IntArray(indices))) = (entry.get("Id"), entry.get("Indices"))
            && who.to_string_lossy() == id
        {
            return indices.clone();
        }
    }
    Vec::new()
}

fn save_hidden(host: &mut dyn Host, pos: Pos, uuid: u128, hidden: &[i32]) {
    let id = format!("{uuid:032x}");
    let hidden = hidden.to_vec();
    host.change_mod_block_entity(pos, &mut |entity| {
        let mut entries: Vec<Tag> = match util::get(&entity.nbt, HIDDEN) {
            Some(Tag::List(entries)) => entries
                .iter()
                .filter(|entry| !matches!(entry.get("Id"), Some(Tag::String(who)) if who.to_string_lossy() == id))
                .cloned()
                .collect(),
            _ => Vec::new(),
        };
        if !hidden.is_empty() {
            let mut entry = crate::compat::Compound::new();
            entry.insert("Id".into(), Tag::String(id.as_str().into()));
            entry.insert("Indices".into(), Tag::IntArray(hidden.clone()));
            entries.push(Tag::Compound(entry));
        }
        util::put(&mut entity.nbt, HIDDEN, Tag::List(entries));
    });
}

/// `StockTickerBlockEntity.previouslyUsedAddress`.
fn previous_address(host: &dyn Host, pos: Pos) -> String {
    host.mod_block_entity(pos)
        .map(|entity| match util::get(&entity.nbt, ticker::PREVIOUS_ADDRESS) {
            Some(Tag::String(text)) => text.to_string_lossy(),
            _ => String::new(),
        })
        .unwrap_or_default()
}

// --- opening --------------------------------------------------------------------------------------------------------------

fn say(host: &mut dyn Host, uuid: u128, line: &str) {
    host.action_bar(uuid, Text::literal(line.to_owned()));
}

fn send_down(host: &mut dyn Host, uuid: u128, message: &Down) {
    let _ = host.net_send_to_player(uuid, DOWN_CHANNEL, message.encode().as_bytes());
}

/// Whether the player's hand holds something the order can be written onto (`RedstoneRequesterBlock.programRequester`).
fn programs(host: &dyn Host, uuid: u128) -> bool {
    host.held_stack(uuid).is_some_and(|held| &*held.item == network::REDSTONE_REQUESTER || table_cloth::is_cloth(&held.item))
}

/// `StockTickerBlock`'s refusals shared by both screens: the ticker has a network, the player may use it, and (when it matters) a
/// keeper is there. The ticker's frequency.
fn may_open(host: &mut dyn Host, uuid: u128, pos: Pos, needs_keeper: bool) -> Option<Freq> {
    if host.block(pos) != network::STOCK_TICKER {
        say(host, uuid, "There is no Stock Ticker there");
        return None;
    }
    let Some(freq) = ticker::ticker_freq(host, pos) else {
        say(host, uuid, "The Stock Ticker is not on a network yet");
        return None;
    };
    if !network::may_interact(host, freq, uuid) {
        return None;
    }
    if needs_keeper && !ticker::keeper_present(&*host, pos) {
        say(host, uuid, "Seat a mob or blaze burner next to this block to use it");
        return None;
    }
    Some(freq)
}

fn distance(from: [f64; 3], pos: Pos) -> f64 {
    (0..3).map(|i| (f64::from(pos[i]) + 0.5 - from[i]).powi(2)).sum::<f64>().sqrt()
}

/// Opens the request screen for `uuid` at the ticker `pos` (`StockKeeperRequestMenu`). Whether it opened.
pub(super) fn open_request(host: &mut dyn Host, uuid: u128, pos: Pos, needs_keeper: bool) -> bool {
    let Some(freq) = may_open(host, uuid, pos, needs_keeper) else { return false };
    let cats = categories_of(&*host, pos);
    let names = cats.iter().map(|c| c.as_ref().map(hover_name).unwrap_or_default()).collect();
    let admin = network::may_administrate(freq, uuid) && network::is_lockable(freq);
    let open = Open {
        ticker: pos,
        admin,
        locked: network::is_locked(freq),
        program: programs(&*host, uuid),
        address: previous_address(&*host, pos),
        hidden: hidden_of(&*host, pos, uuid),
        names,
    };
    let dimension = host.dimension().to_owned();
    lock(&SESSIONS).insert(uuid, Session { mode: Mode::Request, ticker: pos, dimension, needs_keeper, keys: Vec::new() });
    lock(&INBOX).remove(&uuid);
    send_down(host, uuid, &Down::Open(open));
    true
}

/// Opens the category screen (`StockKeeperCategoryMenu`).
pub(super) fn open_categories(host: &mut dyn Host, uuid: u128, pos: Pos, needs_keeper: bool) -> bool {
    if may_open(host, uuid, pos, needs_keeper).is_none() {
        return false;
    }
    let entries = categories_of(&*host, pos)
        .iter()
        .map(|slot| match slot {
            Some(stack) => CategoryEntry { name: hover_name(stack), id: (&*stack.item).to_owned() },
            None => CategoryEntry { name: String::new(), id: String::new() },
        })
        .collect();
    let inventory = host
        .player_stacks(uuid)
        .unwrap_or_default()
        .iter()
        .take(categories_rules::INVENTORY_SLOTS)
        .map(|slot| slot.as_ref().map(|s| InvSlot { id: (&*s.item).to_owned(), count: s.count, name: custom_name(s).unwrap_or_default() }))
        .collect();
    let dimension = host.dimension().to_owned();
    lock(&SESSIONS).insert(uuid, Session { mode: Mode::Categories, ticker: pos, dimension, needs_keeper, keys: Vec::new() });
    lock(&INBOX).remove(&uuid);
    send_down(host, uuid, &Down::Categories(categories_rules::Open { ticker: pos, entries, inventory }));
    true
}

// --- answering ---------------------------------------------------------------------------------------------------------------

/// The number the session gives a kind of stack.
fn kid_of(session: &mut Session, key: &ItemStack) -> Option<u32> {
    if let Some(at) = session.keys.iter().position(|k| k == key) {
        return Some(at as u32);
    }
    if session.keys.len() >= MAX_KINDS {
        return None;
    }
    session.keys.push(key.clone());
    Some((session.keys.len() - 1) as u32)
}

/// `LogisticalStockRequestPacket` and its answer: the stock, sorted into the ticker's categories, in parts of a hundred.
fn send_stock(host: &mut dyn Host, uuid: u128, session: &mut Session, freq: Freq) {
    let stock = network::summary(host, freq, false);
    let cats = categories_of(&*host, session.ticker);
    let lists = {
        let view: &dyn Host = &*host;
        ticker_rules::categorize(&stock.stacks_by_count(), &cats, |filter_stack, key| filter::matches(view, filter_stack, key))
    };
    let mut entries = Vec::new();
    for (list, stacks) in lists.iter().enumerate() {
        for (key, count) in stacks {
            if let Some(kid) = kid_of(session, key) {
                entries.push(WireEntry { list: list as u32, kid, id: (&*key.item).to_owned(), count: *count });
            }
        }
    }
    // The parts are cut by count, as `divideAndSendTo` does.
    let mut chunks: Vec<&[WireEntry]> = entries.chunks(ticker_rules::SNAPSHOT_CHUNK).collect();
    if chunks.is_empty() {
        chunks.push(&[]);
    }
    let last = chunks.len() - 1;
    for (index, part) in chunks.into_iter().enumerate() {
        let chunk = Chunk { index: index as u32, last: index == last, links: stock.contributing_links, entries: part.to_vec() };
        send_down(host, uuid, &Down::Stock(chunk));
    }
}

/// The `#` search: the kinds the session named whose item has a tag that contains `query`.
fn tag_matches(host: &dyn Host, session: &Session, query: &str) -> Vec<u32> {
    let query = query.to_lowercase();
    let tags: Vec<&str> = ITEM_TAGS.iter().copied().filter(|tag| tag.to_lowercase().contains(&query)).collect();
    if tags.is_empty() {
        return Vec::new();
    }
    session
        .keys
        .iter()
        .enumerate()
        .filter(|(_, key)| tags.iter().any(|tag| host.server_item_in_tag(key, tag).unwrap_or(false)))
        .map(|(kid, _)| kid as u32)
        .collect()
}

/// `PackageOrderRequestPacket.applySettings`: the order is looked up, brought down to what the stock holds, and sent or written onto
/// the requester in the hand.
fn order(host: &mut dyn Host, uuid: u128, session: &Session, freq: Freq, program: bool, address: String, items: Vec<(u32, u32)>) {
    let mut list = OrderList::<ItemStack>::default();
    for (kid, count) in items.into_iter().take(ticker_rules::ORDER_ENTRIES) {
        let Some(key) = session.keys.get(kid as usize) else { continue };
        if count == 0 || list.items.iter().any(|(k, _)| k == key) {
            continue;
        }
        list.items.push((key.clone(), count.min(i32::MAX as u32) as i32));
    }
    // `LogisticsManager` wants it accurate.
    let stock = network::summary(host, freq, true);
    list.revalidate(Some(&stock));
    let context: Context<ItemStack> = list.to_order();
    let address: String = address.chars().take(rules::ADDRESS_LENGTH).collect();
    if context.is_empty() {
        // An empty order only keeps the address (`removed()`).
        host.change_mod_block_entity(session.ticker, &mut |entity| {
            util::put(&mut entity.nbt, ticker::PREVIOUS_ADDRESS, Tag::String(address.as_str().into()));
        });
        return;
    }
    match ticker_rules::apply_order_packet(context, address, program) {
        OrderRequest::Program { order, address } => {
            if !ticker::program_order(host, uuid, session.ticker, freq, order, address) {
                say(host, uuid, "Hold a Redstone Requester or a Table Cloth to program it");
            }
        }
        OrderRequest::Broadcast { order, address } => {
            if !ticker::send_order(host, session.ticker, freq, &order, &address) {
                say(host, uuid, "The order was not sent (nothing in stock for it, or a Packager has too many boxes waiting)");
            }
        }
    }
}

/// `StockKeeperCategoryEditPacket`: the ticker's categories become `edits`. A filter taken from the inventory goes in (one of the
/// stack); what is not kept goes back to the player (`StockKeeperCategoryRefundPacket`).
fn edit_categories(host: &mut dyn Host, uuid: u128, session: &Session, edits: &[Edit]) {
    let old = categories_of(&*host, session.ticker);
    let mut inventory = host.player_stacks(uuid).unwrap_or_default();
    let mut kept = vec![false; old.len()];
    let mut taken: BTreeMap<usize, u32> = BTreeMap::new();
    let mut list: Vec<Option<ItemStack>> = Vec::new();
    for edit in edits.iter().take(MAX_CATEGORIES) {
        let (mut stack, rename) = match edit {
            Edit::Keep { index, rename } => {
                let index = *index as usize;
                if index >= old.len() || std::mem::replace(&mut kept[index], true) {
                    continue;
                }
                (old[index].clone(), rename)
            }
            Edit::Take { slot, rename } => {
                let slot = *slot as usize;
                let Some(Some(held)) = inventory.get(slot) else { continue };
                if !categories_rules::is_category_filter(&held.item) || held.count <= taken.get(&slot).copied().unwrap_or(0) {
                    continue;
                }
                *taken.entry(slot).or_insert(0) += 1;
                let mut one = held.clone();
                one.count = 1;
                (Some(one), rename)
            }
        };
        if let (Some(stack), Some(name)) = (stack.as_mut(), rename) {
            let name: String = name.chars().take(60).collect();
            let _ = if name.trim().is_empty() {
                host.remove_component(stack, CUSTOM_NAME)
            } else {
                host.set_component(stack, CUSTOM_NAME, Tag::String(name.as_str().into()))
            };
        }
        list.push(stack);
    }
    // What leaves the inventory.
    for (slot, count) in &taken {
        let Some(Some(held)) = inventory.get(*slot).cloned() else { continue };
        let left = held.count.saturating_sub(*count);
        let new = (left > 0).then(|| ItemStack { count: left, ..held.clone() });
        if host.set_inventory_slot_typed(uuid, NativeInventoryKind::Player, *slot, Some(&held), new.clone()).is_ok() {
            inventory[*slot] = new;
        }
    }
    // What the ticker lets go of.
    for (index, stack) in old.iter().enumerate() {
        if kept[index] {
            continue;
        }
        if let Some(stack) = stack {
            if let Some(rest) = host.give_stack(uuid, stack.clone()) {
                let at = host.server_players().iter().find(|p| p.uuid == uuid).map_or(util::centre(session.ticker), |p| p.position);
                util::spawn_item(host, at, &rest, [0.0; 3], 0);
            }
        }
    }
    let tag = categories_tag(&list);
    let count = list.len() as i32;
    host.change_mod_block_entity(session.ticker, &mut |entity| {
        util::put(&mut entity.nbt, CATEGORIES, tag.clone());
        // The folded lists that no longer exist are forgotten.
        if let Some(Tag::List(entries)) = util::get(&entity.nbt, HIDDEN).cloned() {
            let fixed = entries
                .into_iter()
                .map(|entry| match (entry.get("Id").cloned(), entry.get("Indices")) {
                    (Some(id), Some(Tag::IntArray(indices))) => {
                        let mut compound = crate::compat::Compound::new();
                        compound.insert("Id".into(), id);
                        compound.insert("Indices".into(), Tag::IntArray(indices.iter().copied().filter(|i| *i < count).collect()));
                        Tag::Compound(compound)
                    }
                    _ => entry,
                })
                .collect();
            util::put(&mut entity.nbt, HIDDEN, Tag::List(fixed));
        }
    });
}

/// What one message of the player does. False when the session is over.
fn handle(host: &mut dyn Host, uuid: u128, session: &mut Session, freq: Freq, message: Up) -> bool {
    match (session.mode, message) {
        (Mode::Request, Up::Refresh) => send_stock(host, uuid, session, freq),
        (Mode::Request, Up::Tags(query)) => {
            let kids = tag_matches(&*host, session, &query);
            send_down(host, uuid, &Down::Tags { query, kids });
        }
        (Mode::Request, Up::Order { program, address, items }) => order(host, uuid, session, freq, program, address, items),
        (Mode::Request, Up::Lock(on)) => {
            // `StockKeeperLockPacket`: only the owner, and only a network that can be locked.
            if network::may_administrate(freq, uuid) && network::is_lockable(freq) {
                network::set_locked(freq, uuid, on);
            }
        }
        (Mode::Request, Up::Leave { address, hidden }) => {
            let address: String = address.chars().take(rules::ADDRESS_LENGTH).collect();
            let at = session.ticker;
            host.change_mod_block_entity(at, &mut |entity| {
                util::put(&mut entity.nbt, ticker::PREVIOUS_ADDRESS, Tag::String(address.as_str().into()));
            });
            let count = categories_of(&*host, at).len() as i32;
            let hidden: Vec<i32> = hidden.into_iter().filter(|h| *h >= 0 && *h < count).collect();
            save_hidden(host, at, uuid, &hidden);
            return false;
        }
        (Mode::Categories, Up::Categories(edits)) => {
            edit_categories(host, uuid, session, &edits);
            return false;
        }
        (Mode::Categories, Up::Leave { .. }) => return false,
        _ => {}
    }
    true
}

/// Whether the player still has what the screen needs: a ticker, a keeper, a network, and reach.
fn valid(host: &mut dyn Host, uuid: u128, session: &Session) -> Option<Freq> {
    let players = host.server_players();
    let player = players.iter().find(|p| p.uuid == uuid)?;
    if player.game_mode == util::SPECTATOR || player.dimension != session.dimension {
        return None;
    }
    if distance(player.position, session.ticker) > REACH * 2.0 {
        return None;
    }
    if host.block(session.ticker) != network::STOCK_TICKER {
        return None;
    }
    if session.needs_keeper && !ticker::keeper_present(&*host, session.ticker) {
        return None;
    }
    let freq = ticker::ticker_freq(host, session.ticker)?;
    network::may_interact(host, freq, uuid).then_some(freq)
}

// --- the keeper -------------------------------------------------------------------------------------------------------------

/// `StockTickerInteractionHandler.getStockTickerPosition` for the mob `entity` (a living one, sitting on a Seat).
fn ticker_of_keeper(host: &mut dyn Host, entity: u32) -> Option<Pos> {
    let entity = host.entity(entity)?;
    host.living(entity)?;
    let at = host.entity_position(entity)?;
    let uuid = host.entity_uuid(entity)?;
    let block = [at[0].floor() as i32, at[1].floor() as i32, at[2].floor() as i32];
    let dimension = host.dimension().to_owned();
    // The mob rides a Seat block: the one it stands in, or the one under it.
    let seated = [block, [block[0], block[1] - 1, block[2]]].iter().any(|seat_at| seat::riders_at(&*host, &dimension, *seat_at).contains(&uuid));
    if !seated {
        return None;
    }
    let view: &dyn Host = &*host;
    ticker_rules::ticker_position(block, &|p| view.block(p) == network::STOCK_TICKER)
}

/// What the keeper (or the Blaze Burner) does for a click of the player's: the Shopping List is handed over, anything else opens the shop.
fn use_shop(host: &mut dyn Host, uuid: u128, pos: Pos, held: Option<&ItemStack>) {
    if let Some(list) = held.filter(|h| &*h.item == table_cloth::SHOPPING_LIST) {
        ticker::sell(host, uuid, pos, list);
        return;
    }
    open_request(host, uuid, pos, true);
}

/// The ticker beside a Blaze Burner at `pos` (`BlazeBurnerBlock.useItemOn` → `getStockTickerPosition`).
fn ticker_of_burner(host: &dyn Host, pos: Pos) -> Option<Pos> {
    if host.block(pos) != HEATER {
        return None;
    }
    ticker_rules::ticker_position(pos, &|p| host.block(p) == network::STOCK_TICKER)
}

impl Hooks for Screens {
    /// A click on the seated shopkeeper.
    fn interact_entity(&self, host: &mut dyn Host, event: &mut InteractEntityEvent<'_>) -> Flow {
        if host.window() || !event.main_hand {
            return Flow::Continue;
        }
        let Some(player) = host.acting_player() else { return Flow::Continue };
        if player.game_mode == util::SPECTATOR {
            return Flow::Continue;
        }
        let Ok(id) = u32::try_from(event.entity) else { return Flow::Continue };
        let Some(pos) = ticker_of_keeper(host, id) else { return Flow::Continue };
        if !util::first_click(&*host, player.uuid, pos) {
            return Flow::Cancel;
        }
        use_shop(host, player.uuid, pos, event.stack);
        Flow::Cancel
    }

    /// An empty hand on a Blaze Burner beside a ticker.
    fn right_click_block(&self, host: &mut dyn Host, event: &mut RightClickBlockEvent) -> Flow {
        if host.window() {
            return Flow::Continue;
        }
        let Some(pos) = ticker_of_burner(&*host, event.pos) else { return Flow::Continue };
        let Some(player) = host.acting_player() else { return Flow::Continue };
        if player.sneaking || player.game_mode == util::SPECTATOR || host.held_stack(player.uuid).is_some() {
            return Flow::Continue;
        }
        if !util::first_click(&*host, player.uuid, event.pos) {
            return Flow::Cancel;
        }
        use_shop(host, player.uuid, pos, None);
        Flow::Cancel
    }

    /// An item on a Blaze Burner beside a ticker (the burner's own uses of items come first, in `burner.rs`).
    fn use_item_on(&self, host: &mut dyn Host, event: &mut UseItemOnEvent<'_>) -> Flow {
        if host.window() {
            return Flow::Continue;
        }
        let Some(pos) = ticker_of_burner(&*host, event.pos) else { return Flow::Continue };
        let Some(player) = host.acting_player() else { return Flow::Continue };
        if player.sneaking || player.game_mode == util::SPECTATOR || &*event.stack.item == util::WRENCH {
            return Flow::Continue;
        }
        if !util::first_click(&*host, player.uuid, event.pos) {
            return Flow::Cancel;
        }
        let held = event.stack.clone();
        use_shop(host, player.uuid, pos, Some(&held));
        Flow::Cancel
    }

    /// What a screen says is kept for the tick (a message arrives with no player swapped in).
    fn net_from_client(&self, _: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        if event.channel != UP_CHANNEL || !lock(&SESSIONS).contains_key(&event.player) {
            return;
        }
        let Some(message) = std::str::from_utf8(event.data).ok().and_then(Up::decode) else { return };
        let mut inbox = lock(&INBOX);
        let queue = inbox.entry(event.player).or_default();
        // A refresh the screen already asked for in this tick says the same.
        if matches!(message, Up::Refresh) && queue.contains(&Up::Refresh) {
            return;
        }
        if queue.len() < INBOX_LIMIT {
            queue.push(message);
        }
    }

    fn level_tick_post(&self, host: &mut dyn Host, _: &mut LevelTickPostEvent<'_>) {
        if host.window() || lock(&SESSIONS).is_empty() {
            return;
        }
        // Each level answers the sessions of its own dimension.
        let here = host.dimension();
        let players: Vec<u128> = lock(&SESSIONS).iter().filter(|(_, s)| s.dimension == here).map(|(uuid, _)| *uuid).collect();
        for uuid in players {
            let Some(mut session) = lock(&SESSIONS).remove(&uuid) else { continue };
            let messages = lock(&INBOX).remove(&uuid).unwrap_or_default();
            // The player left the game.
            if host.server_players().iter().all(|p| p.uuid != uuid) {
                continue;
            }
            let Some(freq) = valid(host, uuid, &session) else {
                send_down(host, uuid, &Down::Close);
                continue;
            };
            let mut alive = true;
            for message in messages {
                if !handle(host, uuid, &mut session, freq, message) {
                    alive = false;
                    break;
                }
            }
            if alive {
                lock(&SESSIONS).insert(uuid, session);
            }
        }
    }
}
