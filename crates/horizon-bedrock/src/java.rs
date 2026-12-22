//! The Java side of the bridge: one connection per Bedrock player to a Java Edition server of
//! Horizon's version (Horizon's own, an integrated server opened to LAN, vanilla or Paper), in
//! offline mode, as Geyser does. A thread logs in, goes through configuration as vanilla's client
//! does, answers keep-alives and pings, and hands the rest to the bridge as [`FromJava`] events.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use horizon_protocol::buf::Reader;
use horizon_protocol::chunk::Section;
use horizon_protocol::connection::{ConnReader, ConnWriter, Connection};
use horizon_protocol::crypto::offline_uuid;
use horizon_protocol::ids::play::clientbound as cb;
use horizon_protocol::packets::handshake::{self, Intention};
use horizon_protocol::packets::login::{self, ServerHello};
use horizon_protocol::packets::{Empty, configuration, play};
use horizon_protocol::{PROTOCOL_VERSION, text};

/// Bits of a direct (paletteless) block storage: enough for every Java block state.
const BLOCK_BITS: u8 = 16;

/// What the Java server told the player, for the bridge to say in Bedrock.
#[derive(Debug)]
pub enum FromJava {
    /// In the world: the first position after Login.
    Ready { entity_id: i32, game_type: i32, dimension: String, position: [f64; 3], yaw: f32, pitch: f32 },
    /// A chunk column's sections, bottom first, and each section's biome (Bedrock id).
    Chunk { x: i32, z: i32, blocks: Vec<Box<[u32; 4096]>>, biomes: Vec<u32>, signs: Vec<([i32; 3], crate::world::SignText)> },
    /// A title on the screen: 0 clear, 1 reset, 2 title, 3 subtitle, 4 action bar.
    Title { kind: i32, text: String },
    /// The titles' fade in, stay and fade out (ticks).
    TitleTimes([i32; 3]),
    /// A boss bar (by Java's id) added, changed or removed.
    Boss { id: u128, change: BossChange },
    /// A block event (a chest's lid, a note block, a bell): Java's type and parameter.
    BlockEvent { pos: [i32; 3], kind: u8, param: u8 },
    /// A painting: its variant's name, Java's facing and position.
    Painting { entity_id: i32, variant: String, facing: i32, position: [f64; 3] },
    /// Particles: Java's type, where, the spread on each axis, how many (0: one).
    Particles { kind: i32, pos: [f64; 3], dist: [f32; 3], count: i32 },
    /// An explosion: its centre, whether it is a big one, the push the player takes, the sound.
    Explosion { center: [f64; 3], big: bool, knockback: Option<[f64; 3]>, sound: i32 },
    /// A sign's text changed (BlockEntityData).
    Sign { pos: [i32; 3], text: crate::world::SignText },
    /// Java opens the sign editor on a side of a sign.
    SignEditor { pos: [i32; 3], front: bool },
    /// The chunk the player is centred on (SetChunkCacheCenter).
    Center { x: i32, z: i32 },
    /// The server moved the player.
    Teleport { position: [f64; 3], yaw: f32, pitch: f32 },
    /// What the player may do: Java's flags (invulnerable 1, flying 2, may fly 4, instabuild 8)
    /// and speeds.
    Abilities { flags: u8, fly_speed: f32, walk_speed: f32 },
    /// One block changed: position and Java state id.
    Block { pos: [i32; 3], state: u32 },
    /// Another player came into view: Java entity id, profile, feet position and look.
    PlayerAdded { entity_id: i32, uuid: u128, name: String, position: [f64; 3], yaw: f32, pitch: f32, head_yaw: f32 },
    /// A player in view moved or turned (absolute: the bridge keeps the sums of Java's deltas).
    PlayerMoved { entity_id: i32, position: [f64; 3], yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool },
    /// Any other entity came into view: Java entity id and type id, feet position, look.
    EntityAdded { entity_id: i32, kind: i32, position: [f64; 3], yaw: f32, pitch: f32, head_yaw: f32 },
    /// The entities riding `vehicle`, the driver first (empty: nobody).
    Passengers { vehicle: i32, passengers: Vec<i32> },
    /// A non-player entity in view moved or turned.
    EntityMoved { entity_id: i32, position: [f64; 3], yaw: f32, pitch: f32, head_yaw: f32, on_ground: bool },
    /// A non-player entity left the view.
    EntityRemoved { entity_id: i32 },
    /// A dropped item's stack (item entities get theirs in entity data, after AddEntity).
    ItemEntity { entity_id: i32, item: i32, count: i32, extra: u32, position: [f64; 3] },
    /// What an entity in view holds and wears: Java equipment slot (0 main hand, 1 offhand,
    /// 2 feet, 3 legs, 4 chest, 5 head), item id and count.
    Equipment { entity_id: i32, slots: Vec<(u8, Option<(i32, i32)>)> },
    /// Health (0 is dead), food and saturation.
    Health { health: f32, food: i32, saturation: f32 },
    /// Experience: level and progress to the next (0..1).
    Experience { level: i32, progress: f32 },
    /// The server respawned the player (after death, or into another dimension).
    Respawned { dimension: String, game_type: i32 },
    /// The time of day, in ticks.
    Time(i64),
    /// A player left the view (or the server).
    PlayerRemoved { entity_id: i32, uuid: u128 },
    /// Someone on the server's player list (Tab), in view or not.
    Listed { uuid: u128, name: String },
    /// A listed player's skin, fetched from Mojang's texture server.
    Skin { uuid: u128, skin: crate::skins::Skin },
    /// Off the player list: left the server.
    Unlisted(u128),
    /// ClientboundTrackedWaypointPacket: a locator-bar waypoint (a player's, by UUID).
    Waypoint { op: i32, id: u128, color: Option<i32>, target: play::WaypointTarget },
    /// Slots of the player's inventory menu (window 0) changed: slot, then item id and count.
    /// With the menu's state id when the packet had one (clicks must name the latest).
    Inventory { state: Option<i32>, slots: Vec<(i16, Option<crate::items::JavaItem>)> },
    /// A container menu opened (menu type in 26.3 registry order).
    OpenWindow { container: i32, menu: i32, title: String },
    /// A horse's (donkey's, llama's, camel's) inventory: its chest's columns, the animal and its
    /// entity type.
    MountWindow { container: i32, columns: i32, entity_id: i32, kind: i32 },
    /// A villager's offers for an open merchant menu: level and whether it has one (not a
    /// wandering trader).
    Trades { container: i32, trades: Vec<crate::items::Trade>, level: i32, show_progress: bool },
    /// Slots of an open container menu (its own slots, then the player's).
    Window { container: i32, state: i32, slots: Vec<(i16, Option<crate::items::JavaItem>)> },
    /// One of an open menu's data slots (an enchanting table's costs and hints).
    WindowData { container: i32, id: i16, value: i16 },
    /// The server closed a container menu.
    CloseWindow(i32),
    /// The server changed the player's game mode (0 survival, 1 creative, 2 adventure, 3 spectator).
    GameMode(u8),
    /// The rain's or the thunder's strength (0-1) changed.
    Weather { rain: Option<f32>, thunder: Option<f32> },
    /// A player in view swung its arm.
    Swing(i32),
    /// An entity's shared flags (crouching, sprinting, swimming ...) and pose changed.
    Flags { entity_id: i32, shared: u8, pose: i32 },
    /// Another player started or stopped using an item (eating, drawing a bow, a raised shield).
    Using { entity_id: i32, using: bool, offhand: bool },
    /// An entity took damage (the player's own one too).
    Hurt(i32),
    /// A living entity died (its death animation).
    Died(i32),
    /// A sound: Java sound id (26.3), where, volume and pitch.
    Sound { sound: i32, position: [f64; 3], volume: f32, pitch: f32 },
    /// A block was broken by someone: position and the Java state it had.
    BlockBroken { pos: [i32; 3], state: u32 },
    /// Someone is breaking a block: progress 0-9, anything else stopped.
    Breaking { pos: [i32; 3], progress: u8 },
    /// A chat line, ready to show ("<name> message" for players).
    Chat(String),
    /// Text over the hotbar (an overlay message).
    Tip(String),
    /// The server selected a hotbar slot.
    HeldSlot(i32),
    /// The connection ended, with the reason.
    Closed(String),
    /// The server pushed the player (knockback, explosions): blocks per tick.
    Motion([f64; 3]),
    /// The player's own pose as the server has it (3: swimming, or crawling on land).
    OwnPose(i32),
    /// An effect on the player: Java effect id (26.3), amplifier, duration in ticks (-1:
    /// forever) and flags (1 ambient, 2 particles, 4 icon).
    Effect { effect: i32, amplifier: i32, duration: i32, flags: u8 },
    /// An effect on the player ended.
    EffectGone(i32),
    /// The player's movement speed with every modifier (effects, sprinting, armour).
    Speed(f32),
    /// A jukebox at `pos` started a song (its Java name, as `cat`) or stopped (None).
    Record { pos: [i32; 3], song: Option<String> },
}

/// The client brand the bridge's sessions announce, so a Horizon host knows them
/// (horizon_hooks::crossplay::BRIDGE_BRAND says the same).
pub const BRIDGE_BRAND: &str = "horizon-bedrock";

/// A Java stack as the bridge keeps it: item, count and its components' id.
fn java_item(s: &horizon_protocol::item::Stack) -> crate::items::JavaItem {
    (s.item, s.count, crate::items::patch::intern(s))
}

/// A text component of a Java stack (its name, its lore lines) as plain text.
/// What happened to a boss bar.
#[derive(Clone, Debug, PartialEq)]
pub enum BossChange {
    Add { name: String, progress: f32, color: i32, overlay: i32 },
    Remove,
    Progress(f32),
    Name(String),
    Style { color: i32, overlay: i32 },
}

/// Java's block entity types for signs (26.3): sign 7, hanging sign 8.
const SIGN: i32 = 7;
const HANGING_SIGN: i32 = 8;

/// A sign's text from its block entity tag: each side's messages (text components) as plain
/// lines, its dye and glow. None for other block entities.
fn sign_text(kind: i32, tag: &horizon_core::nbt::Tag) -> Option<crate::world::SignText> {
    use horizon_core::nbt::Tag;
    if kind != SIGN && kind != HANGING_SIGN {
        return None;
    }
    let side = |key: &str| {
        let mut s = crate::world::SignSide::default();
        let Some(t) = tag.get(key) else { return s };
        if let Some(Tag::List(messages)) = t.get("messages") {
            for (line, m) in s.lines.iter_mut().zip(messages) {
                *line = text::plain(m, language());
            }
        }
        if let Some(Tag::String(c)) = t.get("color") {
            s.color = c.to_string_lossy();
        }
        s.glowing = matches!(t.get("has_glowing_text"), Some(Tag::Byte(b)) if *b != 0);
        s
    };
    Some(crate::world::SignText {
        hanging: kind == HANGING_SIGN,
        front: side("front_text"),
        back: side("back_text"),
        waxed: matches!(tag.get("is_waxed"), Some(Tag::Byte(b)) if *b != 0),
    })
}

/// A written book's pages as plain text in the player's language.
pub fn book_text(b: &horizon_protocol::item::WrittenBook) -> Vec<String> {
    b.pages.iter().map(|p| text::plain(p, language())).collect()
}

pub fn stack_text(s: &horizon_protocol::item::Stack, kind: i32) -> Vec<String> {
    use horizon_protocol::item::Component;
    match s.component(kind) {
        Some(Component::Text(t)) => vec![text::plain(t, language())],
        Some(Component::Lore(lines)) => lines.iter().map(|l| text::plain(l, language())).collect(),
        _ => Vec::new(),
    }
}

/// Java's attribute value with its modifiers (AttributeInstance.calculateValue, as Geyser's
/// AttributeUtils): additions to the base, then multiples of the base, then of the total.
/// Not the sprinting modifier: Bedrock adds its own sprint boost, it would count twice.
fn attribute_value(a: &play::AttributeSnapshot) -> f64 {
    let modifiers: Vec<&play::AttributeModifier> = a.modifiers.iter().filter(|m| m.id != "minecraft:sprinting").collect();
    let base = a.base + modifiers.iter().filter(|m| m.operation == 0).map(|m| m.amount).sum::<f64>();
    let mut value = base + modifiers.iter().filter(|m| m.operation == 1).map(|m| base * m.amount).sum::<f64>();
    for m in modifiers.iter().filter(|m| m.operation == 2) {
        value *= 1.0 + m.amount;
    }
    value
}

/// `minecraft:movement_speed` in 26.3's attribute registry.
const MOVEMENT_SPEED: i32 = 26;

pub struct JavaSession {
    events: Receiver<FromJava>,
    writer: Arc<Mutex<Option<ConnWriter>>>,
    /// When the last move went out: one per tick, as vanilla's client sends them.
    last_move: Mutex<Option<std::time::Instant>>,
    /// The feet position the server last knows (our moves and its teleports): relative
    /// teleports add to it.
    at: Arc<Mutex<[f64; 3]>>,
    /// Block-change sequence numbers, which the server acknowledges.
    sequence: std::sync::atomic::AtomicI32,
    /// The last use-on-block click, to drop the same click arriving twice.
    last_use: Mutex<Option<([i32; 3], u8, std::time::Instant)>>,
    /// The hotbar slot in hand, as last told to the server.
    held: std::sync::atomic::AtomicI16,
    last_use_air: Mutex<Option<std::time::Instant>>,
}

impl JavaSession {
    /// Starts logging `name` in to `host:port` on a thread of its own.
    pub fn connect(host: &str, port: u16, name: &str) -> Self {
        let (tx, events) = mpsc::channel();
        let writer = Arc::new(Mutex::new(None));
        let at = Arc::new(Mutex::new([0.0; 3]));
        let (host, name, w, at2) = (host.to_string(), name.to_string(), writer.clone(), at.clone());
        thread::spawn(move || {
            let reason = match join(&host, port, &name) {
                Ok(c) => {
                    let (reader, conn_writer) = c.split();
                    *w.lock().unwrap() = Some(conn_writer);
                    play_loop(reader, &w, &tx, &at2, &name)
                }
                Err(e) => e,
            };
            let _ = tx.send(FromJava::Closed(reason));
        });
        Self { events, writer, last_move: Mutex::new(None), at, sequence: Default::default(), last_use: Mutex::new(None), held: Default::default(), last_use_air: Mutex::new(None) }
    }

    /// Everything that arrived since the last call.
    pub fn poll(&self) -> Vec<FromJava> {
        self.events.try_iter().collect()
    }

    /// The player's feet position and look, as vanilla's client sends them: at most once a tick
    /// (50 ms), each followed by ClientTickEnd. Servers of 1.21.2+ refuse a second position in one
    /// tick ("invalid player movement"); Bedrock clients can send more. Later moves in the same
    /// tick are dropped: the next tick carries the newest position.
    pub fn move_to(&self, feet: [f64; 3], yaw: f32, pitch: f32, on_ground: bool) {
        if feet.iter().any(|v| !v.is_finite()) || !yaw.is_finite() || !pitch.is_finite() {
            return;
        }
        // One PlayerAuthInput is one client tick: every move goes, as the Java client sends one
        // a tick (dropping those that came within 50 ms of another lost steps to the network's
        // jitter, the landing on a block among them). The tick's end is the caller's
        // (`tick_end`), once a tick, after the move.
        *self.last_move.lock().unwrap() = Some(std::time::Instant::now());
        *self.at.lock().unwrap() = feet;
        self.send(
            play::Serverbound::MovePlayerPosRot(play::MovePlayerPosRot {
                x: feet[0],
                y: feet[1],
                z: feet[2],
                yaw,
                pitch,
                flags: u8::from(on_ground),
            })
            .encode(),
        );
    }

    /// A move and the end of its tick: one Java client tick.
    pub fn step(&self, feet: [f64; 3], yaw: f32, pitch: f32, on_ground: bool) {
        self.move_to(feet, yaw, pitch, on_ground);
        self.tick_end();
    }

    fn next_sequence(&self) -> i32 {
        self.sequence.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
    }

    /// Breaks a block as vanilla's client starts to (a creative player's break is instant).
    /// `face`: down, up, north, south, west, east, the same order in both editions.
    pub fn break_block(&self, pos: [i32; 3], face: u8) {
        let sequence = self.next_sequence();
        self.send(play::Serverbound::PlayerAction(play::PlayerAction { action: 0, pos, direction: face, sequence }).encode());
        self.swing();
    }

    /// Uses the held item on a block face (placing a block, opening a door...).
    pub fn use_item_on(&self, pos: [i32; 3], face: u8, cursor: [f32; 3]) {
        // The same click can come twice (PlayerAuthInput and InventoryTransaction): once only.
        {
            let now = std::time::Instant::now();
            let mut last = self.last_use.lock().unwrap();
            if last.is_some_and(|(p, f, t)| p == pos && f == face && now.duration_since(t) < Duration::from_millis(150)) {
                return;
            }
            *last = Some((pos, face, now));
        }
        let sequence = self.next_sequence();
        self.send(
            play::Serverbound::UseItemOn(play::UseItemOn { hand: 0, pos, face: face as i32, cursor, inside: false, world_border: false, sequence })
                .encode(),
        );
        self.swing();
    }

    /// Where the player looks (riding, when its position is the vehicle's).
    pub fn rotate(&self, yaw: f32, pitch: f32, on_ground: bool) {
        if yaw.is_finite() && pitch.is_finite() {
            self.send(play::Serverbound::MovePlayerRot(play::MovePlayerRot { yaw, pitch, flags: u8::from(on_ground) }).encode());
        }
    }

    /// Where the player, driving, moved its vehicle.
    pub fn move_vehicle(&self, position: [f64; 3], yaw: f32, pitch: f32, on_ground: bool) {
        if position.iter().any(|v| !v.is_finite()) || !yaw.is_finite() || !pitch.is_finite() {
            return;
        }
        self.send(play::Serverbound::MoveVehicle(play::MoveVehicleRequest { position, yaw, pitch, on_ground }).encode());
    }

    /// The boat's paddles the driver works.
    pub fn paddle(&self, left: bool, right: bool) {
        self.send(play::Serverbound::PaddleBoat(play::PaddleBoat { left, right }).encode());
    }

    /// Attacks entity `id` (a left click on it).
    pub fn attack(&self, id: i32) {
        self.send(play::Serverbound::Attack(play::Attack { id }).encode());
        self.swing();
    }

    /// Uses the main hand on entity `id` (a right click: trading, riding, shearing...).
    pub fn interact(&self, id: i32, location: [f64; 3]) {
        self.send(play::Serverbound::Interact(play::Interact { id, hand: 0, location, secondary: false }).encode());
        self.swing();
    }

    /// The hotbar slot in hand (0..9).
    /// A PlayerAction of 26.3: 0 start destroy, 2 abort, 3 stop destroy (finished).
    pub fn player_action(&self, action: i32, pos: [i32; 3], face: u8) {
        let sequence = self.next_sequence();
        self.send(play::Serverbound::PlayerAction(play::PlayerAction { action, pos, direction: face, sequence }).encode());
    }

    /// Held keys: jump 16, shift 32, sprint 64.
    pub fn input(&self, flags: u8) {
        self.send(play::Serverbound::PlayerInput(play::PlayerInput { flags }).encode());
    }

    /// PlayerCommand: 1 start sprinting, 2 stop sprinting.
    pub fn command(&self, entity_id: i32, action: i32) {
        self.send(play::Serverbound::PlayerCommand(play::PlayerCommand { id: entity_id, action, data: 0 }).encode());
    }

    /// Asks to respawn after death (ClientCommand PERFORM_RESPAWN).
    pub fn respawn(&self) {
        self.send(play::Serverbound::ClientCommand(play::ClientCommand { action: 0 }).encode());
    }

    /// A chat message, or a command when it starts with '/'. Unsigned: the bridge's players
    /// have no Mojang chat keys (offline servers take that).
    pub fn chat(&self, message: &str) {
        let message: String = message.chars().filter(|c| !c.is_control() && *c != '\u{a7}').take(256).collect();
        if let Some(command) = message.strip_prefix('/') {
            self.send(play::Serverbound::ChatCommand(play::ChatCommand { command: command.to_string() }).encode());
            return;
        }
        let timestamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        self.send(
            play::Serverbound::Chat(play::Chat {
                message,
                timestamp,
                salt: 0,
                signature: None,
                last_seen: play::LastSeenUpdate { offset: 0, acknowledged: [0; 3], checksum: 0 },
            })
            .encode(),
        );
    }

    /// The player started or stopped flying (creative double jump).
    pub fn fly(&self, flying: bool) {
        self.send(play::Serverbound::PlayerAbilities(play::PlayerAbilitiesRequest { flags: if flying { 2 } else { 0 } }).encode());
    }

    /// The end of one client tick. Since 1.21.2 the server ticks a player (damage cooldown,
    /// hunger, effects ...) only when its client says a tick ended.
    pub fn tick_end(&self) {
        self.send(play::Serverbound::ClientTickEnd(horizon_protocol::packets::Empty).encode());
    }

    /// A click on the player's inventory menu (window 0), with the stacks it should leave.
    pub fn click(&self, state: i32, c: &crate::items::JavaClick) {
        use horizon_protocol::item::Hashed;
        let hashed = |s: Option<crate::items::JavaItem>| s.map(|(item, count, extra)| Hashed::of(&crate::items::patch::stack(item, count, extra)));
        self.send(
            play::Serverbound::ContainerClick(play::ContainerClick {
                container: c.container,
                state,
                slot: c.slot,
                button: c.button,
                input: c.input,
                changed: c.changed.iter().map(|&(slot, s)| (slot, hashed(s))).collect(),
                carried: hashed(c.carried),
            })
            .encode(),
        );
    }

    /// The name typed into an anvil (`AnvilMenu.setItemName`), before its result is taken.
    pub fn rename(&self, name: &str) {
        self.send(play::Serverbound::RenameItem(play::RenameItem { name: name.to_string() }).encode());
    }

    /// A book and quill's pages (the held one, `slot` 0-8) and, to sign it, its title.
    pub fn edit_book(&self, slot: i32, pages: Vec<String>, title: Option<String>) {
        self.send(play::Serverbound::EditBook(play::EditBook { slot, pages, title }).encode());
    }

    /// The four lines written on a side of a sign.
    pub fn sign_update(&self, pos: [i32; 3], lines: [String; 4], front: bool) {
        self.send(play::Serverbound::SignUpdate(play::SignUpdate { pos, lines, front }).encode());
    }

    /// A crafter's grid slot turned on or off.
    pub fn crafter_slot(&self, container: i32, slot: i32, enabled: bool) {
        self.send(play::Serverbound::ContainerSlotStateChanged(play::ContainerSlotStateChanged { slot, container, enabled }).encode());
    }

    /// A beacon's powers (MobEffect ids): Java takes the payment.
    pub fn set_beacon(&self, primary: Option<i32>, secondary: Option<i32>) {
        self.send(play::Serverbound::SetBeacon(play::SetBeacon { primary, secondary }).encode());
    }

    /// Picks a villager's offer: Java moves the payment in from the inventory.
    pub fn select_trade(&self, index: i32) {
        self.send(play::Serverbound::SelectTrade(play::SelectTrade { item: index }).encode());
    }

    /// A menu button: an enchanting table's option 0-2.
    pub fn button_click(&self, container: i32, button: i32) {
        self.send(play::Serverbound::ContainerButtonClick(play::ContainerButtonClick { container, button }).encode());
    }

    /// The inventory screen closed: the server puts back what the cursor held.
    pub fn close_inventory(&self, container: i32) {
        self.send(play::Serverbound::ContainerClose(play::ContainerClose { container }).encode());
    }

    /// A creative player's slot change (window 0 slot; -1 drops the stack), with the stack's
    /// components: a creative client sets whole stacks, and without them a moved potion or
    /// a worn tool would come back plain.
    pub fn set_creative_slot(&self, slot: i16, item: Option<crate::items::JavaItem>) {
        let item = item.map(|(id, count, extra)| crate::items::patch::stack(id, count, extra));
        self.send(play::Serverbound::SetCreativeModeSlot(play::SetCreativeModeSlot { slot, item }).encode());
    }

    /// The hotbar slot in hand.
    pub fn held(&self) -> usize {
        self.held.load(std::sync::atomic::Ordering::Relaxed).clamp(0, 8) as usize
    }

    /// The server moved the hand to `slot` itself.
    pub fn set_held(&self, slot: i16) {
        self.held.store(slot, std::sync::atomic::Ordering::Relaxed);
    }

    /// Uses the item in `hand` (0 main, 1 off) on nothing: eating, putting armour on, a bow,
    /// a shield, throwing.
    pub fn use_item(&self, hand: i32, yaw: f32, pitch: f32) {
        // The same click can come twice (PlayerAuthInput and InventoryTransaction): once only.
        {
            let now = std::time::Instant::now();
            let mut last = self.last_use_air.lock().unwrap();
            if last.is_some_and(|t| now.duration_since(t) < Duration::from_millis(100)) {
                return;
            }
            *last = Some(now);
        }
        let sequence = self.next_sequence();
        self.send(play::Serverbound::UseItem(play::UseItem { hand, sequence, yaw, pitch }).encode());
    }

    /// Stops using the item (lowers a shield, shoots a bow).
    pub fn release_use(&self) {
        self.player_action(6, [0, 0, 0], 0);
    }

    pub fn hold(&self, slot: i16) {
        self.held.store(slot, std::sync::atomic::Ordering::Relaxed);
        self.send(play::Serverbound::SetCarriedItem(play::SetCarriedItem { slot }).encode());
    }

    pub fn swing(&self) {
        self.send(play::Serverbound::Punch(horizon_protocol::packets::Empty).encode());
    }

    fn send(&self, body: Vec<u8>) {
        if let Some(w) = self.writer.lock().unwrap().as_mut() {
            let _ = w.send(&body);
        }
    }
}

impl Drop for JavaSession {
    fn drop(&mut self) {
        // Dropping the writer closes the socket; the thread then ends on its next read.
        self.writer.lock().unwrap().take();
    }
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Login and configuration, as horizon-bots and vanilla's client do them.
fn join(host: &str, port: u16, name: &str) -> Result<Connection, String> {
    let mut c = Connection::connect(host, port, Duration::from_secs(10)).map_err(err)?;
    c.send(&handshake::Serverbound::Intention(Intention { protocol: PROTOCOL_VERSION, host: host.into(), port, intent: handshake::LOGIN }).encode())
        .map_err(err)?;
    c.send(&login::Serverbound::Hello(ServerHello { name: name.into(), uuid: offline_uuid(name) }).encode()).map_err(err)?;
    loop {
        let (id, body) = c.recv().map_err(err)?;
        match login::Clientbound::decode(id, &body).map_err(err)? {
            login::Clientbound::Compression(p) => c.set_compression(p.threshold),
            login::Clientbound::LoginFinished(_) => {
                c.send(&login::Serverbound::LoginAcknowledged(Empty).encode()).map_err(err)?;
                break;
            }
            login::Clientbound::Disconnect(p) => return Err(format!("refused: {}", p.reason_json)),
            login::Clientbound::Hello(_) => return Err("the Java server is in online mode; the bridge needs online-mode=false".into()),
            login::Clientbound::CustomQuery(p) => c
                .send(&login::Serverbound::CustomQueryAnswer(login::CustomQueryAnswer { transaction: p.transaction, payload: None }).encode())
                .map_err(err)?,
            login::Clientbound::CookieRequest(p) => {
                c.send(&login::Serverbound::CookieResponse(login::CookieResponse { key: p.key, payload: None }).encode()).map_err(err)?
            }
            login::Clientbound::Unknown(..) => {}
        }
    }
    let mut brand = vec![BRIDGE_BRAND.len() as u8];
    brand.extend_from_slice(BRIDGE_BRAND.as_bytes());
    c.send(&configuration::Serverbound::CustomPayload(configuration::CustomPayload { channel: "minecraft:brand".into(), data: brand }).encode())
        .map_err(err)?;
    c.send(&configuration::Serverbound::ClientInformation(configuration::ClientInformation::new(8)).encode()).map_err(err)?;
    loop {
        let (id, body) = c.recv().map_err(err)?;
        let reply = match configuration::Clientbound::decode(id, &body).map_err(err)? {
            configuration::Clientbound::SelectKnownPacks(p) => configuration::Serverbound::SelectKnownPacks(p),
            configuration::Clientbound::KeepAlive(p) => configuration::Serverbound::KeepAlive(p),
            configuration::Clientbound::Ping(p) => configuration::Serverbound::Pong(p),
            configuration::Clientbound::CodeOfConduct(_) => configuration::Serverbound::AcceptCodeOfConduct(Empty),
            configuration::Clientbound::CookieRequest(p) => {
                configuration::Serverbound::CookieResponse(configuration::CookieResponse { key: p.key, payload: None })
            }
            configuration::Clientbound::RegistryData(p) if p.registry == "minecraft:worldgen/biome" => {
                *BIOMES.lock().unwrap() = Some(p.entries.iter().map(|e| e.id.clone()).collect());
                continue;
            }
            configuration::Clientbound::RegistryData(p) if p.registry == "minecraft:enchantment" => {
                crate::items::set_java_enchantments(p.entries.iter().map(|e| e.id.clone()).collect());
                continue;
            }
            configuration::Clientbound::RegistryData(p) if p.registry == "minecraft:painting_variant" => {
                *PAINTINGS.lock().unwrap() = Some(p.entries.iter().map(|e| e.id.clone()).collect());
                continue;
            }
            configuration::Clientbound::RegistryData(p) if p.registry == "minecraft:jukebox_song" => {
                *SONGS.lock().unwrap() = Some(p.entries.iter().map(|e| e.id.clone()).collect());
                continue;
            }
            configuration::Clientbound::Disconnect(p) => {
                return Err(format!("disconnected during configuration: {}", text::plain(&p.reason, language())));
            }
            configuration::Clientbound::FinishConfiguration(_) => {
                c.send(&configuration::Serverbound::FinishConfiguration(Empty).encode()).map_err(err)?;
                return Ok(c);
            }
            _ => continue,
        };
        c.send(&reply.encode()).map_err(err)?;
    }
}

/// The biome registry the last configuration sent, by Java id: its names in order.
static BIOMES: Mutex<Option<Vec<String>>> = Mutex::new(None);

/// The jukebox songs the last configuration sent, in id order.
static SONGS: Mutex<Option<Vec<String>>> = Mutex::new(None);
/// The server's painting variants, in registry order (a painting names one by index).
static PAINTINGS: Mutex<Option<Vec<String>>> = Mutex::new(None);
/// Java's painting entity type (26.3).
const PAINTING_TYPE: i32 = 94;

/// A jukebox song's name (`cat`, `pigstep`): the server's registry, else vanilla's (its data
/// pack registers them alphabetically).
fn song_name(id: i32) -> Option<String> {
    let id = usize::try_from(id).ok()?;
    if let Some(names) = SONGS.lock().unwrap().as_ref() {
        let n = names.get(id)?;
        return Some(n.strip_prefix("minecraft:").unwrap_or(n).to_owned());
    }
    const VANILLA: [&str; 21] = [
        "11", "13", "5", "blocks", "cat", "chirp", "creator", "creator_music_box", "far", "lava_chicken", "mall", "mellohi", "otherside", "pigstep",
        "precipice", "relic", "stal", "strad", "tears", "wait", "ward",
    ];
    VANILLA.get(id).map(|s| s.to_string())
}

/// Java biome name → Bedrock biome id, from GeyserMC/mappings (MIT).
fn bedrock_biomes() -> &'static HashMap<String, u32> {
    static MAP: std::sync::OnceLock<HashMap<String, u32>> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let json: serde_json::Value = serde_json::from_slice(include_bytes!("../data/biomes.json")).unwrap_or_default();
        json.as_object()
            .map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.get("bedrock_id")?.as_u64()? as u32))).collect())
            .unwrap_or_default()
    })
}

fn play_loop(mut reader: ConnReader, writer: &Arc<Mutex<Option<ConnWriter>>>, tx: &Sender<FromJava>, shared_at: &Mutex<[f64; 3]>, own_name: &str) -> String {
    let send = |body: Vec<u8>| -> bool {
        match writer.lock().unwrap().as_mut() {
            Some(w) => w.send(&body).is_ok(),
            None => false,
        }
    };
    let biome_bits = {
        let n = BIOMES.lock().unwrap().as_ref().map_or(64, |b| b.len().max(1));
        (usize::BITS - (n - 1).leading_zeros()) as u8
    };
    let biome_ids: Vec<u32> = {
        let names = BIOMES.lock().unwrap().clone().unwrap_or_default();
        names.iter().map(|n| bedrock_biomes().get(n).copied().unwrap_or(1)).collect()
    };
    let mut login: Option<play::Login> = None;
    // Other players: names from the player list, then each player entity in view.
    let mut names: HashMap<u128, String> = HashMap::new();
    let mut others: HashMap<i32, Other> = HashMap::new();
    let mut ready = false;
    // After Login and each Respawn the first position ends the loading screen: PlayerLoaded
    // tells the server, which until then keeps mobs off the player and ignores its actions.
    let mut loading = true;
    let mut sections = 24usize;
    loop {
        let (id, body) = match reader.recv() {
            Ok(p) => p,
            Err(e) => return format!("Java connection ended: {e}"),
        };
        if std::env::var_os("HORIZON_JAVA_TRACE").is_some() && ![cb::LEVEL_CHUNK_WITH_LIGHT, cb::KEEP_ALIVE].contains(&id) {
            log::warn!("java packet {id} ({} bytes)", body.len());
        }
        let mut r = Reader::new(&body);
        let ok = match id {
            cb::KEEP_ALIVE => r.i64().map(|v| send(play::Serverbound::KeepAlive(configuration::KeepAlive { id: v }).encode())).unwrap_or(true),
            cb::PING => r.i32().map(|v| send(play::Serverbound::Pong(configuration::Ping { id: v }).encode())).unwrap_or(true),
            cb::LOGIN | cb::RESPAWN => {
                match play::Clientbound::decode(id, &body) {
                    Ok(play::Clientbound::Login(p)) => {
                        sections = section_count(&p.spawn.dimension);
                        login = Some(p);
                    }
                    Ok(play::Clientbound::Respawn(p)) => {
                        loading = true;
                        sections = section_count(&p.spawn.dimension);
                        let _ = tx.send(FromJava::Respawned { dimension: p.spawn.dimension.clone(), game_type: p.spawn.game_type });
                    }
                    _ => {}
                }
                true
            }
            cb::SET_ENTITY_MOTION => {
                if let Ok(play::Clientbound::SetEntityMotion(p)) = play::Clientbound::decode(id, &body)
                    && login.as_ref().is_some_and(|l| l.player_id == p.id)
                {
                    let _ = tx.send(FromJava::Motion(p.velocity));
                }
                true
            }
            cb::SET_HEALTH => {
                if let Ok(play::Clientbound::SetHealth(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::Health { health: p.health, food: p.food, saturation: p.saturation });
                }
                true
            }
            cb::SET_EXPERIENCE => {
                if let Ok(play::Clientbound::SetExperience(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::Experience { level: p.level, progress: p.progress });
                }
                true
            }
            cb::CHUNK_BATCH_FINISHED => send(play::Serverbound::ChunkBatchReceived(play::ChunkBatchReceived { chunks_per_tick: 25.0 }).encode()),
            cb::LEVEL_CHUNK_WITH_LIGHT => {
                match play::Clientbound::decode(id, &body) {
                    Ok(play::Clientbound::LevelChunkWithLight(p)) => match p.chunk.sections(sections, BLOCK_BITS, biome_bits) {
                        Ok(java) => {
                            let blocks = java.iter().map(bedrock_order).collect();
                            let biomes = java.iter().map(|s| biome_ids.get(s.biomes.get(0) as usize).copied().unwrap_or(1)).collect();
                            let signs = p
                                .chunk
                                .block_entities
                                .iter()
                                .filter_map(|e| {
                                    let (x, z) = (p.x * 16 + i32::from((e.packed_xz as u8) >> 4), p.z * 16 + i32::from(e.packed_xz as u8 & 15));
                                    Some(([x, i32::from(e.y), z], sign_text(e.kind, &e.tag)?))
                                })
                                .collect();
                            let _ = tx.send(FromJava::Chunk { x: p.x, z: p.z, blocks, biomes, signs });
                        }
                        Err(e) => log::warn!("[java] chunk {} {}: sections: {e}", p.x, p.z),
                    },
                    Ok(_) => {}
                    Err(e) => log::warn!("[java] chunk packet: {e}"),
                }
                true
            }
            cb::SET_CHUNK_CACHE_CENTER => {
                if let Ok(play::Clientbound::SetChunkCacheCenter(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::Center { x: p.x, z: p.z });
                }
                true
            }
            cb::PLAYER_ABILITIES => {
                if let Ok(play::Clientbound::PlayerAbilities(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::Abilities { flags: p.flags as u8, fly_speed: p.flying_speed, walk_speed: p.walking_speed });
                }
                true
            }
            cb::GAME_EVENT => {
                if let Ok(play::Clientbound::GameEvent(p)) = play::Clientbound::decode(id, &body) {
                    match p.event {
                        3 => {
                            let _ = tx.send(FromJava::GameMode(p.param as u8));
                        }
                        // START_RAINING and STOP_RAINING do the opposite of their names (Geyser).
                        1 => {
                            let _ = tx.send(FromJava::Weather { rain: Some(0.0), thunder: None });
                        }
                        2 => {
                            let _ = tx.send(FromJava::Weather { rain: Some(1.0), thunder: None });
                        }
                        7 => {
                            let _ = tx.send(FromJava::Weather { rain: Some(p.param), thunder: None });
                        }
                        8 => {
                            let _ = tx.send(FromJava::Weather { rain: None, thunder: Some(p.param) });
                        }
                        // WIN_GAME (through the End's exit portal): no credits on Bedrock, so
                        // the player asks to come back at once, or Java keeps it in the End.
                        4 => {
                            send(play::Serverbound::ClientCommand(play::ClientCommand { action: 0 }).encode());
                        }
                        _ => {}
                    }
                }
                true
            }
            cb::OPEN_SCREEN => {
                if let Ok(play::Clientbound::OpenScreen(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::OpenWindow { container: p.container, menu: p.menu, title: text::plain(&p.title, language()) });
                }
                true
            }
            cb::MOUNT_SCREEN_OPEN => {
                if let Ok(play::Clientbound::MountScreenOpen(p)) = play::Clientbound::decode(id, &body) {
                    let kind = others.get(&p.entity).map_or(-1, |o| o.kind);
                    let _ = tx.send(FromJava::MountWindow { container: p.container, columns: p.columns, entity_id: p.entity, kind });
                }
                true
            }
            cb::MERCHANT_OFFERS => {
                if let Ok(play::Clientbound::MerchantOffers(p)) = play::Clientbound::decode(id, &body) {
                    let cost = |c: play::NetCost| (c.count > 0).then(|| java_item(&c.into()));
                    let trades = p
                        .offers
                        .into_iter()
                        .map(|o| crate::items::Trade {
                            buy_a: cost(o.cost_a),
                            buy_b: o.cost_b.and_then(cost),
                            sell: java_item(&o.result),
                            out_of_stock: o.out_of_stock,
                            uses: o.uses,
                            max_uses: o.max_uses,
                            xp: o.xp,
                            special_price: o.special_price,
                            multiplier: o.price_multiplier,
                            demand: o.demand,
                        })
                        .collect();
                    let _ = tx.send(FromJava::Trades { container: p.container, trades, level: p.level, show_progress: p.show_progress });
                }
                true
            }
            cb::CONTAINER_CLOSE => {
                if let Ok(play::Clientbound::ContainerClose(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::CloseWindow(p.container));
                }
                true
            }
            cb::SOUND => {
                if let Ok(play::Clientbound::Sound(p)) = play::Clientbound::decode(id, &body)
                    && p.sound.0 >= 0
                {
                    let position = [p.x as f64 / 8.0, p.y as f64 / 8.0, p.z as f64 / 8.0];
                    let _ = tx.send(FromJava::Sound { sound: p.sound.0, position, volume: p.volume, pitch: p.pitch });
                }
                true
            }
            cb::SOUND_ENTITY => {
                if let Ok(play::Clientbound::SoundEntity(p)) = play::Clientbound::decode(id, &body)
                    && p.sound.0 >= 0
                    && let Some(o) = others.get(&p.id)
                {
                    let _ = tx.send(FromJava::Sound { sound: p.sound.0, position: o.position, volume: p.volume, pitch: p.pitch });
                }
                true
            }
            cb::UPDATE_MOB_EFFECT => {
                if let Ok(play::Clientbound::UpdateMobEffect(p)) = play::Clientbound::decode(id, &body)
                    && login.as_ref().is_some_and(|l| l.player_id == p.id)
                {
                    let _ = tx.send(FromJava::Effect { effect: p.effect, amplifier: p.amplifier, duration: p.duration, flags: p.flags as u8 });
                }
                true
            }
            cb::REMOVE_MOB_EFFECT => {
                if let Ok(play::Clientbound::RemoveMobEffect(p)) = play::Clientbound::decode(id, &body)
                    && login.as_ref().is_some_and(|l| l.player_id == p.id)
                {
                    let _ = tx.send(FromJava::EffectGone(p.effect));
                }
                true
            }
            cb::UPDATE_ATTRIBUTES => {
                if let Ok(play::Clientbound::UpdateAttributes(p)) = play::Clientbound::decode(id, &body)
                    && login.as_ref().is_some_and(|l| l.player_id == p.id)
                {
                    for a in p.values.iter().filter(|a| a.attribute == MOVEMENT_SPEED) {
                        let _ = tx.send(FromJava::Speed(attribute_value(a) as f32));
                    }
                }
                true
            }
            cb::LEVEL_EVENT => {
                if let Ok(play::Clientbound::LevelEvent(p)) = play::Clientbound::decode(id, &body) {
                    match p.kind {
                        2001 => {
                            let _ = tx.send(FromJava::BlockBroken { pos: p.pos, state: p.data as u32 });
                        }
                        // A jukebox's song starts (data: the song's id) and stops.
                        1010 => {
                            let _ = tx.send(FromJava::Record { pos: p.pos, song: song_name(p.data) });
                        }
                        1011 => {
                            let _ = tx.send(FromJava::Record { pos: p.pos, song: None });
                        }
                        _ => {}
                    }
                }
                true
            }
            cb::BLOCK_DESTRUCTION => {
                if let Ok(play::Clientbound::BlockDestruction(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::Breaking { pos: p.pos, progress: p.progress });
                }
                true
            }
            cb::ENTITY_EVENT => {
                if let Ok(play::Clientbound::EntityEvent(p)) = play::Clientbound::decode(id, &body)
                    && p.event == 3
                {
                    let _ = tx.send(FromJava::Died(p.id));
                }
                true
            }
            cb::DAMAGE_EVENT => {
                if let Ok(play::Clientbound::DamageEvent(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::Hurt(p.id));
                }
                true
            }
            // 26.x swings with their own packet (hand, kind, duration); Animate keeps the rest.
            cb::SWING_ANIMATION => {
                if let Ok(play::Clientbound::SwingAnimation(p)) = play::Clientbound::decode(id, &body)
                    && others.contains_key(&p.id)
                {
                    let _ = tx.send(FromJava::Swing(p.id));
                }
                true
            }
            cb::ANIMATE => {
                if let Ok(play::Clientbound::Animate(p)) = play::Clientbound::decode(id, &body)
                    && p.action == 0
                    && others.contains_key(&p.id)
                {
                    let _ = tx.send(FromJava::Swing(p.id));
                }
                true
            }
            cb::SYSTEM_CHAT => {
                if let Ok(play::Clientbound::SystemChat(p)) = play::Clientbound::decode(id, &body) {
                    let line = text::plain(&p.content, language());
                    let _ = tx.send(if p.overlay { FromJava::Tip(line) } else { FromJava::Chat(line) });
                }
                true
            }
            cb::PLAYER_CHAT => {
                if let Ok(play::Clientbound::PlayerChat(p)) = play::Clientbound::decode(id, &body) {
                    let name = text::plain(&p.chat_type.name, language());
                    let content = p.unsigned_content.as_ref().map(|t| text::plain(t, language())).unwrap_or(p.content);
                    let _ = tx.send(FromJava::Chat(format!("<{name}> {content}")));
                }
                true
            }
            cb::DISGUISED_CHAT => {
                if let Ok(play::Clientbound::DisguisedChat(p)) = play::Clientbound::decode(id, &body) {
                    let name = text::plain(&p.chat_type.name, language());
                    let _ = tx.send(FromJava::Chat(format!("<{name}> {}", text::plain(&p.message, language()))));
                }
                true
            }
            cb::CONTAINER_SET_CONTENT => {
                if let Ok(play::Clientbound::ContainerSetContent(p)) = play::Clientbound::decode(id, &body) {
                    let slots = p.items.iter().enumerate().map(|(i, s)| (i as i16, s.as_ref().map(java_item))).collect();
                    let _ = tx.send(if p.container == 0 { FromJava::Inventory { state: Some(p.state), slots } } else { FromJava::Window { container: p.container, state: p.state, slots } });
                }
                true
            }
            cb::CONTAINER_SET_DATA => {
                if let Ok(play::Clientbound::ContainerSetData(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::WindowData { container: p.container, id: p.id, value: p.value });
                }
                true
            }
            cb::CONTAINER_SET_SLOT => {
                // Container -1 is the cursor, which the bridge keeps itself.
                if let Ok(play::Clientbound::ContainerSetSlot(p)) = play::Clientbound::decode(id, &body)
                    && p.container >= 0
                {
                    let slots = vec![(p.slot, p.item.as_ref().map(java_item))];
                    let _ = tx.send(if p.container == 0 { FromJava::Inventory { state: Some(p.state), slots } } else { FromJava::Window { container: p.container, state: p.state, slots } });
                }
                true
            }
            cb::SET_PLAYER_INVENTORY => {
                // Inventory indices: hotbar 0-8, main 9-35, armour 36 (feet) to 39 (head), offhand 40.
                if let Ok(play::Clientbound::SetPlayerInventory(p)) = play::Clientbound::decode(id, &body) {
                    let slot = match p.slot {
                        0..=8 => Some(36 + p.slot),
                        9..=35 => Some(p.slot),
                        36..=39 => Some(8 - (p.slot - 36)),
                        40 => Some(45),
                        _ => None,
                    };
                    if let Some(slot) = slot {
                        let _ = tx.send(FromJava::Inventory { state: None, slots: vec![(slot as i16, p.item.as_ref().map(java_item))] });
                    }
                }
                true
            }
            cb::SET_HELD_SLOT => {
                if let Ok(play::Clientbound::SetHeldSlot(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::HeldSlot(p.slot));
                }
                true
            }
            cb::PLAYER_INFO_UPDATE => {
                if let Ok(play::Clientbound::PlayerInfoUpdate(p)) = play::Clientbound::decode(id, &body) {
                    for e in p.entries {
                        if let Some(name) = e.name {
                            // The player list, as Geyser keeps it: everyone on the server, not only
                            // those in view (the bridge's own player is the client's own entry).
                            if name != own_name && e.listed != Some(false) {
                                let _ = tx.send(FromJava::Listed { uuid: e.uuid, name: name.clone() });
                            }
                            // Another Bedrock player on this bridge: the skin from their login.
                            // A signed-in Java player's: fetched off this thread, then given to
                            // the client (offline names have none and stay in Steve's colours).
                            if name != own_name
                                && let Some(skin) = crate::skins::bedrock(&name)
                            {
                                let _ = tx.send(FromJava::Skin { uuid: e.uuid, skin });
                            } else {
                                #[cfg(feature = "game")]
                                if name != own_name
                                    && let Some((url, slim)) = e.properties.iter().find(|p| p.name == "textures").and_then(|p| crate::skins::texture_url(&p.value))
                                {
                                    let (tx, uuid) = (tx.clone(), e.uuid);
                                    std::thread::spawn(move || match crate::skins::fetch(&url) {
                                        Some(image) => {
                                            let _ = tx.send(FromJava::Skin { uuid, skin: crate::skins::Skin { image, slim, bedrock: None } });
                                        }
                                        None => log::warn!("bedrock: no skin from {url}"),
                                    });
                                }
                            }
                            names.insert(e.uuid, name);
                        } else if e.listed == Some(false) {
                            let _ = tx.send(FromJava::Unlisted(e.uuid));
                        }
                    }
                }
                true
            }
            cb::WAYPOINT => {
                if let Ok(play::Clientbound::TrackedWaypoint(p)) = play::Clientbound::decode(id, &body) {
                    let id = match p.id {
                        play::WaypointId::Uuid(u) => u,
                        // A named one: a stable id from its name.
                        play::WaypointId::Name(s) => s.bytes().fold(0xcbf2_9ce4_8422_2325_u128, |h, b| (h ^ u128::from(b)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b)),
                    };
                    let _ = tx.send(FromJava::Waypoint { op: p.operation, id, color: p.color, target: p.target });
                }
                true
            }
            cb::PLAYER_INFO_REMOVE => {
                if let Ok(play::Clientbound::PlayerInfoRemove(p)) = play::Clientbound::decode(id, &body) {
                    for uuid in p.uuids {
                        names.remove(&uuid);
                        let _ = tx.send(FromJava::Unlisted(uuid));
                    }
                }
                true
            }
            cb::ADD_ENTITY => {
                if let Ok(play::Clientbound::AddEntity(p)) = play::Clientbound::decode(id, &body) {
                    let name = names.get(&p.uuid).cloned();
                    let player = name.is_some() || p.kind == PLAYER_TYPE;
                    let o = Other { uuid: p.uuid, player, kind: p.kind, data: p.data, position: p.position, yaw: angle(p.yaw), pitch: angle(p.pitch), head_yaw: angle(p.head_yaw), shared: 0, pose: 0 };
                    let _ = tx.send(match name {
                        Some(name) if player => FromJava::PlayerAdded {
                            entity_id: p.id,
                            uuid: p.uuid,
                            name,
                            position: o.position,
                            yaw: o.yaw,
                            pitch: o.pitch,
                            head_yaw: o.head_yaw,
                        },
                        _ => FromJava::EntityAdded {
                            entity_id: p.id,
                            kind: p.kind,
                            position: o.position,
                            yaw: o.yaw,
                            pitch: o.pitch,
                            head_yaw: o.head_yaw,
                        },
                    });
                    others.insert(p.id, o);
                }
                true
            }
            cb::SET_EQUIPMENT => {
                if let Ok(play::Clientbound::SetEquipment(p)) = play::Clientbound::decode(id, &body)
                    && others.contains_key(&p.id)
                {
                    let slots = p.slots.iter().map(|(slot, s)| (*slot, s.as_ref().map(|s| (s.item, s.count)))).collect();
                    let _ = tx.send(FromJava::Equipment { entity_id: p.id, slots });
                }
                true
            }
            cb::SET_TIME => {
                if let Ok(play::Clientbound::SetTime(p)) = play::Clientbound::decode(id, &body)
                    && let Some(clock) = p.clocks.first()
                {
                    let _ = tx.send(FromJava::Time(clock.total_ticks));
                }
                true
            }
            cb::SET_ENTITY_DATA => {
                let decoded = play::Clientbound::decode(id, &body);
                if let Ok(play::Clientbound::SetEntityData(p)) = &decoded
                    && login.as_ref().is_some_and(|l| l.player_id == p.id)
                {
                    // The player's own pose: the server's word on crawling under a block.
                    for (index, _, value) in &p.values {
                        if let (6, horizon_protocol::entity_data::Value::Id(pose)) = (index, value) {
                            let _ = tx.send(FromJava::OwnPose(*pose));
                        }
                    }
                }
                if let Ok(play::Clientbound::SetEntityData(p)) = decoded
                    && let Some(o) = others.get_mut(&p.id)
                {
                    let (mut shared, mut pose) = (None, None);
                    for (index, _, value) in &p.values {
                        match (index, value) {
                            (0, horizon_protocol::entity_data::Value::Byte(b)) => shared = Some(*b as u8),
                            (6, horizon_protocol::entity_data::Value::Id(i)) => pose = Some(*i),
                            _ => {}
                        }
                    }
                    for (index, _, value) in p.values.iter().filter(|_| o.player) {
                        if let (8, horizon_protocol::entity_data::Value::Byte(b)) = (index, value) {
                            let _ = tx.send(FromJava::Using { entity_id: p.id, using: b & 1 != 0, offhand: b & 2 != 0 });
                        }
                    }
                    if shared.is_some() || pose.is_some() {
                        o.shared = shared.unwrap_or(o.shared);
                        o.pose = pose.unwrap_or(o.pose);
                        let _ = tx.send(FromJava::Flags { entity_id: p.id, shared: o.shared, pose: o.pose });
                    }
                    // A painting's variant (a registry holder: its index + 1).
                    for (index, _, value) in p.values.iter().filter(|_| o.kind == PAINTING_TYPE) {
                        if let (8, horizon_protocol::entity_data::Value::Id(raw)) = (index, value)
                            && let Some(variant) = PAINTINGS.lock().unwrap().as_ref().and_then(|v| v.get(usize::try_from(*raw - 1).ok()?).cloned())
                        {
                            let _ = tx.send(FromJava::Painting { entity_id: p.id, variant, facing: o.data, position: o.position });
                        }
                    }
                    for (index, _, value) in p.values.iter().filter(|_| !o.player) {
                        if let (8, horizon_protocol::entity_data::Value::Item(Some(stack))) = (index, value) {
                            let extra = crate::items::patch::intern(stack);
                            let _ = tx.send(FromJava::ItemEntity { entity_id: p.id, item: stack.item, count: stack.count, extra, position: o.position });
                        }
                    }
                }
                true
            }
            cb::MOVE_ENTITY_POS | cb::MOVE_ENTITY_POS_ROT | cb::MOVE_ENTITY_ROT => {
                let m = match play::Clientbound::decode(id, &body) {
                    Ok(play::Clientbound::MoveEntityPos(play::MoveEntityPos(m)))
                    | Ok(play::Clientbound::MoveEntityPosRot(play::MoveEntityPosRot(m)))
                    | Ok(play::Clientbound::MoveEntityRot(play::MoveEntityRot(m))) => Some(m),
                    _ => None,
                };
                if let Some(m) = m
                    && let Some(o) = others.get_mut(&m.id)
                {
                    if let Some(d) = &m.delta {
                        let d = delta_sum(d);
                        for i in 0..3 {
                            o.position[i] += d[i] as f64 / 4096.0;
                        }
                    }
                    if let Some((yaw, pitch)) = m.rotation {
                        o.yaw = angle(yaw);
                        o.pitch = angle(pitch);
                    }
                    let _ = tx.send(o.moved(m.id, m.on_ground));
                }
                true
            }
            cb::ENTITY_POSITION_SYNC => {
                if let Ok(play::Clientbound::EntityPositionSync(p)) = play::Clientbound::decode(id, &body)
                    && let Some(o) = others.get_mut(&p.id)
                {
                    o.position = p.path.end();
                    o.yaw = p.yaw;
                    o.pitch = p.pitch;
                    let _ = tx.send(o.moved(p.id, p.on_ground));
                }
                true
            }
            cb::TELEPORT_ENTITY => {
                if let Ok(play::Clientbound::TeleportEntity(p)) = play::Clientbound::decode(id, &body)
                    && let Some(o) = others.get_mut(&p.id)
                {
                    for i in 0..3 {
                        o.position[i] = if p.relatives & (1 << i) != 0 { o.position[i] + p.position[i] } else { p.position[i] };
                    }
                    o.yaw = if p.relatives & 8 != 0 { o.yaw + p.yaw } else { p.yaw };
                    o.pitch = if p.relatives & 16 != 0 { o.pitch + p.pitch } else { p.pitch };
                    let _ = tx.send(o.moved(p.id, p.on_ground));
                }
                true
            }
            cb::SET_PASSENGERS => {
                if let Ok(play::Clientbound::SetPassengers(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::Passengers { vehicle: p.vehicle, passengers: p.passengers });
                }
                true
            }
            cb::ROTATE_HEAD => {
                if let Ok(play::Clientbound::RotateHead(p)) = play::Clientbound::decode(id, &body)
                    && let Some(o) = others.get_mut(&p.id)
                {
                    o.head_yaw = angle(p.head_yaw);
                    let _ = tx.send(o.moved(p.id, true));
                }
                true
            }
            cb::REMOVE_ENTITIES => {
                if let Ok(play::Clientbound::RemoveEntities(p)) = play::Clientbound::decode(id, &body) {
                    for e in p.ids {
                        if let Some(o) = others.remove(&e) {
                            let _ = tx.send(if o.player { FromJava::PlayerRemoved { entity_id: e, uuid: o.uuid } } else { FromJava::EntityRemoved { entity_id: e } });
                        }
                    }
                }
                true
            }
            cb::SET_TITLE_TEXT | cb::SET_SUBTITLE_TEXT | cb::SET_ACTION_BAR_TEXT => {
                let kind = match id {
                    cb::SET_TITLE_TEXT => 2,
                    cb::SET_SUBTITLE_TEXT => 3,
                    _ => 4,
                };
                if let Ok(play::Clientbound::SetTitleText(t) | play::Clientbound::SetSubtitleText(t) | play::Clientbound::SetActionBarText(t)) =
                    play::Clientbound::decode(id, &body)
                {
                    let _ = tx.send(FromJava::Title { kind, text: text::plain(&t.text, language()) });
                }
                true
            }
            cb::SET_TITLES_ANIMATION => {
                if let Ok(play::Clientbound::SetTitlesAnimation(t)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::TitleTimes([t.fade_in, t.stay, t.fade_out]));
                }
                true
            }
            cb::CLEAR_TITLES => {
                if let Ok(play::Clientbound::ClearTitles(reset)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::Title { kind: if reset.value { 1 } else { 0 }, text: String::new() });
                }
                true
            }
            cb::BOSS_EVENT => {
                if let Ok(play::Clientbound::BossEvent(b)) = play::Clientbound::decode(id, &body) {
                    use play::BossAction;
                    let change = match b.action {
                        BossAction::Add { name, progress, color, overlay, .. } => {
                            Some(BossChange::Add { name: text::plain(&name, language()), progress, color, overlay })
                        }
                        BossAction::Remove => Some(BossChange::Remove),
                        BossAction::UpdateProgress { progress } => Some(BossChange::Progress(progress)),
                        BossAction::UpdateName { name } => Some(BossChange::Name(text::plain(&name, language()))),
                        BossAction::UpdateStyle { color, overlay } => Some(BossChange::Style { color, overlay }),
                        BossAction::UpdateProperties { .. } => None,
                    };
                    if let Some(change) = change {
                        let _ = tx.send(FromJava::Boss { id: b.id, change });
                    }
                }
                true
            }
            cb::BLOCK_EVENT => {
                if let Ok(play::Clientbound::BlockEvent(e)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::BlockEvent { pos: e.pos, kind: e.b0, param: e.b1 });
                }
                true
            }
            cb::LEVEL_PARTICLES => {
                if let Ok(play::Clientbound::LevelParticles(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::Particles { kind: p.particle.id, pos: p.pos, dist: p.dist, count: p.count });
                }
                true
            }
            cb::EXPLODE => {
                if let Ok(play::Clientbound::Explode(e)) = play::Clientbound::decode(id, &body) {
                    let big = e.radius >= 2.0;
                    let _ = tx.send(FromJava::Explosion { center: e.center, big, knockback: e.knockback, sound: e.sound.0 });
                }
                true
            }
            cb::BLOCK_ENTITY_DATA => {
                if let Ok(play::Clientbound::BlockEntityData(p)) = play::Clientbound::decode(id, &body)
                    && let Some(text) = sign_text(p.kind, &p.tag)
                {
                    let _ = tx.send(FromJava::Sign { pos: p.pos, text });
                }
                true
            }
            cb::OPEN_SIGN_EDITOR => {
                if let Ok(play::Clientbound::OpenSignEditor(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::SignEditor { pos: p.pos, front: p.front });
                }
                true
            }
            cb::BLOCK_UPDATE => {
                if let Ok(play::Clientbound::BlockUpdate(p)) = play::Clientbound::decode(id, &body) {
                    let _ = tx.send(FromJava::Block { pos: p.pos, state: p.state as u32 });
                }
                true
            }
            cb::SECTION_BLOCKS_UPDATE => {
                if let Ok(play::Clientbound::SectionBlocksUpdate(p)) = play::Clientbound::decode(id, &body) {
                    // Each change: state << 12 | x << 8 | z << 4 | y, within the section.
                    for c in p.changes {
                        let (local, state) = ((c & 0xfff) as i32, (c >> 12) as u32);
                        let pos = [p.section[0] * 16 + (local >> 8), p.section[1] * 16 + (local & 15), p.section[2] * 16 + ((local >> 4) & 15)];
                        let _ = tx.send(FromJava::Block { pos, state });
                    }
                }
                true
            }
            cb::PLAYER_POSITION => match play::Clientbound::decode(id, &body) {
                Ok(play::Clientbound::PlayerPosition(p)) => {
                    // Relative flags: X 1, Y 2, Z 4, from where the server last knew the player:
                    // its own last teleport and every move since.
                    let at: [f64; 3] = {
                        let mut known = shared_at.lock().unwrap();
                        let base = *known;
                        *known = std::array::from_fn(|i| if p.relatives & (1 << i) != 0 { base[i] + p.position[i] } else { p.position[i] });
                        *known
                    };
                    let accepted = send(
                        play::Serverbound::AcceptTeleportation(play::AcceptTeleportation {
                            id: p.teleport,
                            x: at[0],
                            y: at[1],
                            z: at[2],
                            yaw: p.yaw,
                            pitch: p.pitch,
                        })
                        .encode(),
                    );
                    let event = match (&login, ready) {
                        (Some(l), false) => {
                            ready = true;
                            FromJava::Ready {
                                entity_id: l.player_id,
                                game_type: l.spawn.game_type,
                                dimension: l.spawn.dimension.clone(),
                                position: at,
                                yaw: p.yaw,
                                pitch: p.pitch,
                            }
                        }
                        _ => FromJava::Teleport { position: at, yaw: p.yaw, pitch: p.pitch },
                    };
                    let _ = tx.send(event);
                    if std::mem::take(&mut loading) {
                        send(play::Serverbound::PlayerLoaded(horizon_protocol::packets::Empty).encode());
                    }
                    accepted
                }
                _ => true,
            },
            cb::DISCONNECT => {
                let reason = match play::Clientbound::decode(id, &body) {
                    Ok(play::Clientbound::Disconnect(p)) => text::plain(&p.reason, language()),
                    _ => "disconnected".into(),
                };
                return reason;
            }
            cb::START_CONFIGURATION => return "the Java server sent the player back to configuration".into(),
            _ => true,
        };
        if !ok {
            return "the Java connection closed".into();
        }
    }
}

/// A player entity in view, as the bridge tracks it from Java's deltas.
struct Other {
    uuid: u128,
    player: bool,
    /// The entity type (26.3 id).
    kind: i32,
    /// AddEntity's data (a painting's facing).
    data: i32,
    /// Last shared flags (data 0) and pose (data 6).
    shared: u8,
    pose: i32,
    position: [f64; 3],
    yaw: f32,
    pitch: f32,
    head_yaw: f32,
}

impl Other {
    fn moved(&self, entity_id: i32, on_ground: bool) -> FromJava {
        let (position, yaw, pitch, head_yaw) = (self.position, self.yaw, self.pitch, self.head_yaw);
        if self.player {
            FromJava::PlayerMoved { entity_id, position, yaw, pitch, head_yaw, on_ground }
        } else {
            FromJava::EntityMoved { entity_id, position, yaw, pitch, head_yaw, on_ground }
        }
    }
}

/// `minecraft:player` in Java 26.3's entity type registry.
const PLAYER_TYPE: i32 = 159;

/// A Java byte angle (256 steps a turn) in degrees.
/// The language Java's translated texts are shown in: the vanilla files under
/// `HORIZON_JAVA_DATA/lang` (`HORIZON_BEDROCK_LANG`, default ru_ru, over en_us).
fn language() -> &'static text::Language {
    static LANG: std::sync::OnceLock<text::Language> = std::sync::OnceLock::new();
    LANG.get_or_init(|| {
        let (dir, wanted) = crate::java_data();
        let mut out = text::Language::new();
        for name in ["en_us".to_owned(), wanted] {
            // A java-data folder (`lang/`) or a prepared game folder (`assets/minecraft/lang/`).
            let file = format!("{name}.json");
            let text = std::fs::read_to_string(dir.join("lang").join(&file)).or_else(|_| std::fs::read_to_string(dir.join("assets/minecraft/lang").join(&file)));
            if let Ok(s) = text
                && let Ok(map) = serde_json::from_str::<std::collections::HashMap<String, String>>(&s)
            {
                out.extend(map);
            }
        }
        log::info!("language: {} texts", out.len());
        out
    })
}

fn angle(b: i8) -> f32 {
    b as f32 * 360.0 / 256.0
}

/// A move's whole delta in 1/4096 blocks: a stepped one is the sum of its steps.
fn delta_sum(d: &play::VecDelta) -> [i32; 3] {
    match d {
        play::VecDelta::Linear(v) => v.map(i32::from),
        play::VecDelta::Stepped(steps) => steps.iter().fold([0; 3], |a, (v, _)| [a[0] + v[0] as i32, a[1] + v[1] as i32, a[2] + v[2] as i32]),
    }
}

/// Sections per column: the overworld spans Y -64..320, the nether and the end 0..256.
fn section_count(dimension: &str) -> usize {
    if dimension == "minecraft:overworld" { 24 } else { 16 }
}

/// A Java section's states (index y << 8 | z << 4 | x) in Bedrock's order (x << 8 | z << 4 | y),
/// still Java state ids.
fn bedrock_order(s: &Section) -> Box<[u32; 4096]> {
    let mut out = Box::new([0u32; 4096]);
    for y in 0..16 {
        for z in 0..16 {
            for x in 0..16 {
                out[(x << 8) | (z << 4) | y] = s.states.get((y << 8) | (z << 4) | x) as u32;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_protocol::chunk::{Paletted, Strategy};

    #[test]
    fn sections_turn_into_bedrock_order() {
        let mut values = vec![0i32; 4096];
        values[(3 << 8) | (2 << 4) | 1] = 9; // y 3, z 2, x 1 in Java's order
        let s = Section {
            non_empty: 1,
            fluids: 0,
            states: Paletted::from_values(&values, Strategy::Blocks, BLOCK_BITS),
            biomes: Paletted::from_values(&[0; 64], Strategy::Biomes, 6),
        };
        let b = bedrock_order(&s);
        assert_eq!(b[(1 << 8) | (2 << 4) | 3], 9);
        assert_eq!(b.iter().filter(|&&v| v == 9).count(), 1);
    }

    /// Against a real server: `HORIZON_JAVA_SERVER=host:port cargo test -p horizon-bedrock
    /// joins_a_java_server -- --ignored` (offline mode).
    #[test]
    #[ignore]
    fn joins_a_java_server() {
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let s = JavaSession::connect(host, port.parse().unwrap(), ".bridge_test");
        let (mut ready, mut chunks, mut solid) = (false, 0, 0usize);
        let end = std::time::Instant::now() + Duration::from_secs(30);
        while std::time::Instant::now() < end && chunks < 289 {
            for ev in s.poll() {
                match ev {
                    FromJava::Ready { position, game_type, .. } => {
                        println!("ready at {position:?}, game type {game_type}");
                        ready = true;
                    }
                    FromJava::Chunk { blocks, .. } => {
                        chunks += 1;
                        solid += blocks.iter().map(|b| b.iter().filter(|&&v| v != 0).count()).sum::<usize>();
                    }
                    FromJava::Closed(reason) => panic!("closed: {reason}"),
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
        println!("{chunks} chunks, {solid} non-air blocks");
        assert!(ready && chunks >= 200 && solid > 0);
    }

    /// A chat message from one session reaches another.
    #[test]
    #[ignore]
    fn chat_reaches_others() {
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let port: u16 = port.parse().unwrap();
        let a = JavaSession::connect(host, port, "bridge_chat_a");
        let b = JavaSession::connect(host, port, "bridge_chat_b");
        thread::sleep(Duration::from_secs(4));
        a.poll();
        b.poll();
        a.chat("hello from the bridge");
        let end = std::time::Instant::now() + Duration::from_secs(5);
        let mut got = None;
        while std::time::Instant::now() < end && got.is_none() {
            for ev in b.poll() {
                match ev {
                    FromJava::Chat(line) if line.contains("hello from the bridge") => got = Some(line),
                    FromJava::Chat(line) => println!("chat (other): {line}"),
                    FromJava::Closed(r) => panic!("{r}"),
                    _ => {}
                }
            }
            for ev in a.poll() {
                if let FromJava::Closed(r) = ev {
                    panic!("sender closed: {r}");
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
        println!("chat: {got:?}");
        assert!(got.is_some());
    }

    /// Survival-style clicks planned by the bridge move items on the server.
    #[test]
    #[ignore]
    fn clicks_move_items() {
        use crate::items::{Inventory, Place, ReqAction, ReqSlot, Request, slot_type};
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let port: u16 = port.parse().unwrap();
        let collect = |s: &JavaSession, inv: &mut Inventory, state: &mut i32, secs: u64| {
            let end = std::time::Instant::now() + Duration::from_secs(secs);
            while std::time::Instant::now() < end {
                for ev in s.poll() {
                    match ev {
                        FromJava::Inventory { state: st, slots } => {
                            if let Some(st) = st {
                                *state = st;
                            }
                            for (slot, item) in slots {
                                if let Some(p) = Place::from_java_slot(slot) {
                                    inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(50));
            }
        };
        let a = JavaSession::connect(host, port, "bridge_click");
        let (mut inv, mut state) = (Inventory::default(), 0);
        collect(&a, &mut inv, &mut state, 4);
        a.set_creative_slot(36, Some((1, 10, 0)));
        a.set_creative_slot(9, None);
        collect(&a, &mut inv, &mut state, 1);
        inv.set_from_java(Place::Inv(0), Some((1, 10)));
        inv.set_from_java(Place::Inv(9), None);
        let s = |t, slot| ReqSlot { slot_type: t, slot };
        let req = Request { filters: Vec::new(), id: 1, actions: vec![ReqAction::Take { count: 3, from: s(slot_type::HOTBAR, 0), to: s(slot_type::CURSOR, 0) }, ReqAction::Place { count: 3, from: s(slot_type::CURSOR, 0), to: s(slot_type::INVENTORY, 9) }] };
        let (_, clicks) = inv.survival(&req).unwrap();
        for c in &clicks {
            a.click(state, c);
        }
        collect(&a, &mut inv, &mut state, 1);
        drop(a);
        thread::sleep(Duration::from_secs(2));
        let b = JavaSession::connect(host, port, "bridge_click");
        let mut after = Inventory::default();
        collect(&b, &mut after, &mut state, 4);
        let count = |p| after.get(p).map(|s| s.count);
        println!("slot 36: {:?}, slot 9: {:?}", count(Place::Inv(0)), count(Place::Inv(9)));
        assert_eq!((count(Place::Inv(0)), count(Place::Inv(9))), (Some(7), Some(3)));
        b.set_creative_slot(36, None);
        b.set_creative_slot(9, None);
        thread::sleep(Duration::from_millis(500));
    }

    /// A chest placed and used opens a 27-slot menu, and a click plan moves an item into it.
    #[test]
    #[ignore]
    fn chest_opens_and_takes_items() {
        use crate::items::{Inventory, Place, ReqAction, ReqSlot, Request, Window, slot_type, window_for_menu};
        const CHEST: i32 = 404;
        const STONE: i32 = 1;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_chest");
        let mut inv = Inventory::default();
        let mut feet = None;
        let mut opened = None;
        let pump = |a: &JavaSession, inv: &mut Inventory, secs: u64, feet: &mut Option<[f64; 3]>, opened: &mut Option<(i32, i32)>| {
            let end = std::time::Instant::now() + Duration::from_secs(secs);
            while std::time::Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Ready { position, .. } | FromJava::Teleport { position, .. } => *feet = Some(position),
                        FromJava::OpenWindow { container, menu, .. } => {
                            println!("menu {menu} opened as window {container}");
                            *opened = Some((container, menu));
                            let (kind, layout) = window_for_menu(menu).expect("a chest menu");
                            inv.window = Some(Window { slots: vec![None; 27], ..Window::new(container, kind, layout) });
                        }
                        FromJava::Window { container, state, slots } => {
                            if let Some(w) = inv.window.as_mut() {
                                w.state = state;
                            }
                            for (slot, item) in slots {
                                if let Some(p) = inv.from_java(container, slot) {
                                    inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::Inventory { slots, .. } => {
                            for (slot, item) in slots {
                                if let Some(p) = Place::from_java_slot(slot) {
                                    inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::Block { pos, state } => println!("block {pos:?} -> {state}"),
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
        };
        pump(&a, &mut inv, 4, &mut feet, &mut opened);
        println!("feet {feet:?}");
        let f = feet.expect("a position");
        let below = [f[0].floor() as i32 + 2, f[1].floor() as i32 - 1, f[2].floor() as i32];
        let chest = [below[0], below[1] + 1, below[2]];
        a.set_creative_slot(36, Some((CHEST, 1, 0)));
        a.set_creative_slot(37, Some((STONE, 7, 0)));
        a.hold(0);
        pump(&a, &mut inv, 1, &mut feet, &mut opened);
        a.use_item_on(below, 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut inv, 1, &mut feet, &mut opened);
        a.use_item_on(chest, 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut inv, 2, &mut feet, &mut opened);
        let (container, menu) = opened.expect("the chest opened");
        assert_eq!(menu, 2);
        println!("chest window {container}, hotbar 1 holds {:?}", inv.get(Place::Inv(1)));
        let s = |t, slot| ReqSlot { slot_type: t, slot };
        let req = Request { filters: Vec::new(), id: 1, actions: vec![ReqAction::Take { count: 7, from: s(slot_type::HOTBAR, 1), to: s(slot_type::CURSOR, 0) }, ReqAction::Place { count: 7, from: s(slot_type::CURSOR, 0), to: s(slot_type::LEVEL_ENTITY, 0) }] };
        let (_, clicks) = inv.survival(&req).unwrap();
        let state = inv.window.as_ref().unwrap().state;
        for c in &clicks {
            a.click(state, c);
        }
        a.close_inventory(container);
        inv.window = None;
        pump(&a, &mut inv, 1, &mut feet, &mut opened);
        // Open again: the stone must be in the chest's first slot.
        opened = None;
        a.use_item_on(chest, 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut inv, 2, &mut feet, &mut opened);
        let got = inv.get(Place::Win(0)).map(|s| (s.java, s.count));
        println!("chest slot 0 after reopening: {got:?}");
        a.close_inventory(opened.unwrap().0);
        a.player_action(0, chest, 1); // creative: breaks the chest again
        a.player_action(0, [chest[0], chest[1] + 1, chest[2]], 1); // and one an earlier run left
        thread::sleep(Duration::from_millis(500));
        assert_eq!(got, Some((STONE, 7)));
    }

    /// Two chests side by side name each other in their Java states and open one 54-slot menu;
    /// an anvil renames a sword through the bridge's request plan; an enchanting table's data
    /// becomes Bedrock options, and the chosen one's button enchants the sword.
    #[test]
    #[ignore]
    fn double_chest_anvil_and_enchanting_table() {
        use crate::items::{Inventory, Place, ReqAction, ReqSlot, Request, UI_RESULT, Window, patch, slot_type, window_for_menu};
        use std::collections::HashMap;
        use std::time::Instant;
        const CHEST: i32 = 404;
        const ANVIL: i32 = 553;
        const TABLE: i32 = 507;
        const SWORD: i32 = 1045;
        const LAPIS: i32 = 1014;
        struct Seen {
            inv: Inventory,
            feet: Option<[f64; 3]>,
            opened: Option<(i32, i32)>,
            blocks: HashMap<[i32; 3], u32>,
            options: Option<Vec<u8>>,
        }
        let pump = |a: &JavaSession, s: &mut Seen, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Ready { position, .. } | FromJava::Teleport { position, .. } => s.feet = Some(position),
                        FromJava::OpenWindow { container, menu, .. } => {
                            println!("menu {menu} opened as window {container}");
                            s.opened = Some((container, menu));
                            s.inv.window = window_for_menu(menu).map(|(kind, layout)| Window::new(container, kind, layout));
                        }
                        FromJava::Window { container, state, slots } => {
                            if let Some(w) = s.inv.window.as_mut() {
                                w.state = state;
                            }
                            for (slot, item) in slots {
                                if let Some(p) = s.inv.from_java(container, slot) {
                                    s.inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::WindowData { container, id, value } => {
                            if let Some(w) = s.inv.window.as_mut().filter(|w| w.java_id == container) {
                                if let Some(d) = w.data.get_mut(id as usize) {
                                    *d = i32::from(value);
                                }
                                if id == 9 {
                                    let mut n = 0;
                                    s.options = w.enchant_options(&mut || {
                                        n += 1;
                                        n
                                    });
                                }
                            }
                        }
                        FromJava::Inventory { slots, .. } => {
                            for (slot, item) in slots {
                                if let Some(p) = Place::from_java_slot(slot) {
                                    s.inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::Block { pos, state } => {
                            println!("block {pos:?} -> {state}");
                            s.blocks.insert(pos, state);
                        }
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
        };
        let plan = |a: &JavaSession, inv: &mut Inventory, req: Request| {
            let Some((_, clicks)) = inv.survival(&req) else {
                panic!("no click plan for {:?} with hotbar {:?} and window {:?}", req.actions, &inv.inv[..9], inv.window.as_ref().map(|w| &w.slots));
            };
            let state = inv.window.as_ref().map_or(0, |w| w.state);
            for c in &clicks {
                a.click(state, c);
            }
        };
        let s = |t, slot| ReqSlot { slot_type: t, slot };
        let moved = |count: u8, from: ReqSlot, to: ReqSlot| Request {
            filters: Vec::new(),
            id: 1,
            actions: vec![ReqAction::Take { count, from, to: s(slot_type::CURSOR, 0) }, ReqAction::Place { count, from: s(slot_type::CURSOR, 0), to }],
        };
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_tables");
        let mut seen = Seen { inv: Inventory::default(), feet: None, opened: None, blocks: HashMap::new(), options: None };
        pump(&a, &mut seen, 4.0);
        let f = seen.feet.expect("a position");
        println!("feet {f:?}");
        let (x, y, z) = (f[0].floor() as i32, f[1].floor() as i32, f[2].floor() as i32);
        let chests = [[x + 2, y, z - 3], [x + 3, y, z - 3]];
        let anvil = [x + 2, y, z + 3];
        let table = [x - 2, y, z + 3];
        let below = |p: [i32; 3]| [p[0], p[1] - 1, p[2]];
        a.rotate(0.0, 0.0, true);
        a.hold(0);
        for slot in 36..=44 {
            a.set_creative_slot(slot, None);
        }
        // A fresh stone under each spot: what an earlier run left there is broken first.
        a.set_creative_slot(36, Some((1, 1, 0)));
        pump(&a, &mut seen, 0.5);
        for p in [chests[0], chests[1], anvil, table] {
            a.player_action(0, p, 1);
            a.player_action(0, below(p), 1);
            pump(&a, &mut seen, 0.2);
            a.use_item_on(below(below(p)), 1, [0.5, 1.0, 0.5]);
            pump(&a, &mut seen, 0.2);
        }
        pump(&a, &mut seen, 1.0);

        // Two chests placed facing the same way (north) along x: a double chest.
        a.set_creative_slot(36, Some((CHEST, 2, 0)));
        pump(&a, &mut seen, 0.5);
        a.use_item_on(below(chests[0]), 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut seen, 0.5);
        a.use_item_on(below(chests[1]), 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut seen, 1.0);
        let halves: Vec<_> = chests.iter().map(|p| seen.blocks.get(p).and_then(|&st| crate::palette::java_chest(st))).collect();
        println!("chest halves {halves:?}");
        for (i, half) in halves.iter().enumerate() {
            let (facing, kind) = half.expect("a chest");
            assert_ne!(kind, 0, "chest {i} is single");
            assert_eq!(crate::palette::chest_pair(chests[i], facing, kind), Some(chests[1 - i]));
        }
        seen.opened = None;
        a.use_item_on(chests[0], 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut seen, 1.5);
        let (container, menu) = seen.opened.expect("the double chest opened");
        assert_eq!(menu, 5);
        assert_eq!(seen.inv.window.as_ref().map(|w| w.slots.len()), Some(54));
        a.close_inventory(container);
        seen.inv.window = None;

        // The anvil: a sword in, renamed, the result taken into hotbar 5.
        a.set_creative_slot(36, Some((ANVIL, 1, 0)));
        a.set_creative_slot(37, Some((SWORD, 1, 0)));
        pump(&a, &mut seen, 1.5);
        a.use_item_on(below(anvil), 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut seen, 0.5);
        seen.opened = None;
        a.use_item_on(anvil, 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut seen, 1.5);
        let (container, menu) = seen.opened.expect("the anvil opened");
        assert_eq!(menu, 8);
        plan(&a, &mut seen.inv, moved(1, s(slot_type::HOTBAR, 1), s(slot_type::ANVIL_INPUT, 1)));
        pump(&a, &mut seen, 1.0);
        assert_eq!(seen.inv.get(Place::Win(0)).map(|st| st.java), Some(SWORD));
        a.rename("Blade");
        pump(&a, &mut seen, 0.5);
        let take = Request {
            filters: vec!["Blade".into()],
            id: 2,
            actions: vec![ReqAction::CraftOptional { net: 0, filter: 0 }, ReqAction::Take { count: 1, from: s(slot_type::CREATED_OUTPUT, UI_RESULT), to: s(slot_type::HOTBAR, 5) }],
        };
        plan(&a, &mut seen.inv, take);
        pump(&a, &mut seen, 1.5);
        let renamed = seen.inv.get(Place::Inv(5));
        let components = renamed.and_then(|st| patch::get(st.extra)).map(|st| format!("{st:?}")).unwrap_or_default();
        println!("hotbar 5 after the anvil: {renamed:?} {components}");
        a.close_inventory(container);
        seen.inv.window = None;
        assert_eq!(renamed.map(|st| st.java), Some(SWORD));
        // custom_name (component 6) is "Blade", kept as Java string bytes.
        assert!(components.contains("(6, Text(String(JavaString([66, 108, 97, 100, 101]))))"), "the sword was not renamed: {components}");

        // The enchanting table: a sword and lapis in, Java's options, option 0 chosen.
        a.set_creative_slot(36, Some((TABLE, 1, 0)));
        a.set_creative_slot(38, Some((SWORD, 1, 0)));
        a.set_creative_slot(39, Some((LAPIS, 3, 0)));
        pump(&a, &mut seen, 1.5);
        a.use_item_on(below(table), 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut seen, 0.5);
        seen.opened = None;
        a.use_item_on(table, 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut seen, 1.5);
        let (container, menu) = seen.opened.expect("the enchanting table opened");
        assert_eq!(menu, 13);
        plan(&a, &mut seen.inv, moved(1, s(slot_type::HOTBAR, 2), s(slot_type::ENCHANTING_INPUT, 14)));
        pump(&a, &mut seen, 0.5);
        plan(&a, &mut seen.inv, moved(3, s(slot_type::HOTBAR, 3), s(slot_type::ENCHANTING_MATERIAL, 15)));
        pump(&a, &mut seen, 1.5);
        let w = seen.inv.window.as_ref().expect("the table's window");
        println!("enchanting data {:?}, options {:?}", w.data, w.enchants);
        assert!(seen.options.is_some(), "no enchanting options were built");
        let button = w.enchant_button(w.enchants[0]).expect("option 0 offered");
        a.button_click(container, button);
        pump(&a, &mut seen, 1.5);
        let enchanted = seen.inv.get(Place::Win(0));
        let lapis = seen.inv.get(Place::Win(1)).map(|st| st.count);
        let components = enchanted.and_then(|st| patch::get(st.extra)).map(|st| format!("{st:?}")).unwrap_or_default();
        println!("enchanted: {enchanted:?} {components}, lapis left {lapis:?}");
        a.close_inventory(container);
        for p in [chests[0], chests[1], anvil, table] {
            a.player_action(0, p, 1);
        }
        for slot in 36..=44 {
            a.set_creative_slot(slot, None);
        }
        thread::sleep(Duration::from_millis(500));
        assert_eq!(enchanted.map(|st| st.java), Some(SWORD));
        assert!(enchanted.is_some_and(|st| st.extra != 0), "the sword was not enchanted");
    }

    /// The stonecutter, grindstone, smithing table and loom as a Bedrock player works them
    /// (Java's buttons, then a click on the result), the cartography table and brewing stand
    /// opening, and the recipe book filling the inventory grid. Needs `HORIZON_JAVA_DATA`.
    #[test]
    #[ignore]
    fn work_blocks_and_recipe_book() {
        use crate::items::{Inventory, Place, ReqAction, ReqSlot, Request, Window, slot_type, window_for_menu};
        use crate::recipes::{self, Station};
        use std::time::Instant;
        const STONE: i32 = 1;
        const STONE_SLAB: i32 = 355;
        const PLANKS: i32 = 63;
        const CRAFTING_TABLE: i32 = 405;
        const IRON_SWORD: i32 = 1045;
        const DIAMOND_SWORD: i32 = 1050;
        const NETHERITE_SWORD: i32 = 1055;
        const TEMPLATE: i32 = 1579;
        const NETHERITE: i32 = 1023;
        const BANNER: i32 = 1417;
        const RED_DYE: i32 = 1213;
        let all = recipes::global();
        assert!(!all.is_empty(), "no recipes: set HORIZON_JAVA_DATA");
        struct Seen {
            inv: Inventory,
            feet: Option<[f64; 3]>,
            opened: Option<(i32, i32)>,
        }
        let pump = |a: &JavaSession, s: &mut Seen, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Ready { position, .. } | FromJava::Teleport { position, .. } => s.feet = Some(position),
                        FromJava::OpenWindow { container, menu, .. } => {
                            println!("menu {menu} opened as window {container}");
                            s.opened = Some((container, menu));
                            s.inv.window = window_for_menu(menu).map(|(kind, layout)| Window::new(container, kind, layout));
                        }
                        FromJava::Window { container, state, slots } => {
                            if let Some(w) = s.inv.window.as_mut() {
                                w.state = state;
                            }
                            for (slot, item) in slots {
                                if let Some(p) = s.inv.from_java(container, slot) {
                                    s.inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::Inventory { slots, .. } => {
                            for (slot, item) in slots {
                                if let Some(p) = Place::from_java_slot(slot) {
                                    s.inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::Block { pos, state } => println!("block {pos:?} -> {state}"),
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
        };
        let plan = |a: &JavaSession, inv: &mut Inventory, req: Request| {
            let Some((_, clicks)) = inv.survival_crafting(&req, &|n| recipes::get(all, n)) else {
                panic!("no click plan for {:?} with hotbar {:?} and window {:?}", req.actions, &inv.inv[..9], inv.window.as_ref().map(|w| &w.slots));
            };
            let state = inv.window.as_ref().map_or(0, |w| w.state);
            for c in &clicks {
                a.click(state, c);
            }
        };
        let s = |t, slot| ReqSlot { slot_type: t, slot };
        let cursor = s(slot_type::CURSOR, 0);
        let moved = |count: u8, from: ReqSlot, to: ReqSlot| Request { filters: Vec::new(), id: 1, actions: vec![ReqAction::Take { count, from, to: cursor }, ReqAction::Place { count, from: cursor, to }] };
        let take = |actions: Vec<ReqAction>, count: u8| {
            let mut actions = actions;
            actions.push(ReqAction::CraftResults);
            actions.push(ReqAction::Take { count, from: s(slot_type::CREATED_OUTPUT, 50), to: s(slot_type::HOTBAR, 8) });
            Request { filters: Vec::new(), id: 2, actions }
        };
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_blocks");
        let mut seen = Seen { inv: Inventory::default(), feet: None, opened: None };
        pump(&a, &mut seen, 4.0);
        let f = seen.feet.expect("a position");
        let (x, y, z) = (f[0].floor() as i32, f[1].floor() as i32, f[2].floor() as i32);
        let spots = [[x + 2, y, z + 3], [x + 4, y, z + 3], [x - 2, y, z + 3], [x - 4, y, z + 3], [x + 2, y, z - 3], [x - 2, y, z - 3]];
        let below = |p: [i32; 3]| [p[0], p[1] - 1, p[2]];
        a.rotate(0.0, 0.0, true);
        a.hold(0);
        let give = |a: &JavaSession, s: &mut Seen, hotbar: u8, item: Option<(i32, i32)>| {
            a.set_creative_slot(36 + hotbar as i16, item.map(|(id, n)| (id, n, 0)));
            s.inv.set_from_java(Place::Inv(hotbar), item);
        };
        for i in 0..9 {
            give(&a, &mut seen, i, None);
        }
        // A fresh stone under each spot.
        give(&a, &mut seen, 0, Some((STONE, 1)));
        pump(&a, &mut seen, 0.5);
        for p in spots {
            a.player_action(0, p, 1);
            a.player_action(0, below(p), 1);
            pump(&a, &mut seen, 0.2);
            a.use_item_on(below(below(p)), 1, [0.5, 1.0, 0.5]);
            pump(&a, &mut seen, 0.2);
        }
        let open = |a: &JavaSession, s: &mut Seen, block: i32, at: [i32; 3], menu: i32| -> i32 {
            give(a, s, 0, Some((block, 1)));
            pump(a, s, 0.5);
            a.use_item_on(below(at), 1, [0.5, 1.0, 0.5]);
            pump(a, s, 0.5);
            s.opened = None;
            a.use_item_on(at, 1, [0.5, 1.0, 0.5]);
            pump(a, s, 1.5);
            let (container, m) = s.opened.unwrap_or_else(|| panic!("menu {menu} did not open"));
            assert_eq!(m, menu);
            container
        };
        let close = |a: &JavaSession, s: &mut Seen, container: i32| {
            a.close_inventory(container);
            s.inv.window = None;
            pump(a, s, 0.5);
        };

        // Stonecutter: three stone in, the slab recipe's button, two slabs out.
        give(&a, &mut seen, 1, Some((STONE, 3)));
        let container = open(&a, &mut seen, 1513, spots[0], 24);
        plan(&a, &mut seen.inv, moved(3, s(slot_type::HOTBAR, 1), s(slot_type::STONECUTTER_INPUT, 3)));
        pump(&a, &mut seen, 1.0);
        let net = all.iter().find(|r| matches!(r.station, Station::Stonecutter(_)) && r.inputs == [Some(STONE)] && r.output.0 == STONE_SLAB).expect("stone to slab").net;
        let button = recipes::stonecutter_button(all, net, STONE).expect("a button");
        println!("stone slab: recipe {net}, button {button}");
        a.button_click(container, button);
        pump(&a, &mut seen, 0.5);
        plan(&a, &mut seen.inv, take(vec![ReqAction::CraftRecipe { net, times: 1 }, ReqAction::Consume { count: 1, from: s(slot_type::STONECUTTER_INPUT, 3) }], 2));
        pump(&a, &mut seen, 1.0);
        let slabs = seen.inv.get(Place::Inv(8)).map(|st| (st.java, st.count));
        let left = seen.inv.get(Place::Win(0)).map(|st| st.count);
        println!("stonecutter: hotbar 8 {slabs:?}, stone left {left:?}");
        close(&a, &mut seen, container);
        assert_eq!(slabs, Some((STONE_SLAB, 2)));
        assert_eq!(left, Some(2));
        give(&a, &mut seen, 8, None);

        // Grindstone: two iron swords become one.
        give(&a, &mut seen, 1, Some((IRON_SWORD, 1)));
        give(&a, &mut seen, 2, Some((IRON_SWORD, 1)));
        let container = open(&a, &mut seen, 1511, spots[1], 15);
        plan(&a, &mut seen.inv, moved(1, s(slot_type::HOTBAR, 1), s(slot_type::GRINDSTONE_INPUT, 16)));
        pump(&a, &mut seen, 0.5);
        plan(&a, &mut seen.inv, moved(1, s(slot_type::HOTBAR, 2), s(slot_type::GRINDSTONE_ADDITIONAL, 17)));
        pump(&a, &mut seen, 1.0);
        plan(&a, &mut seen.inv, take(vec![ReqAction::Grindstone], 1));
        pump(&a, &mut seen, 1.0);
        let sword = seen.inv.get(Place::Inv(8)).map(|st| st.java);
        let inputs = (seen.inv.get(Place::Win(0)), seen.inv.get(Place::Win(1)));
        println!("grindstone: hotbar 8 {sword:?}, inputs {inputs:?}");
        close(&a, &mut seen, container);
        assert_eq!(sword, Some(IRON_SWORD));
        assert_eq!(inputs, (None, None));
        give(&a, &mut seen, 8, None);

        // Smithing table: the netherite upgrade.
        give(&a, &mut seen, 1, Some((TEMPLATE, 1)));
        give(&a, &mut seen, 2, Some((DIAMOND_SWORD, 1)));
        give(&a, &mut seen, 3, Some((NETHERITE, 1)));
        let container = open(&a, &mut seen, 1512, spots[2], 21);
        plan(&a, &mut seen.inv, moved(1, s(slot_type::HOTBAR, 1), s(slot_type::SMITHING_TEMPLATE, 53)));
        pump(&a, &mut seen, 0.3);
        plan(&a, &mut seen.inv, moved(1, s(slot_type::HOTBAR, 2), s(slot_type::SMITHING_INPUT, 51)));
        pump(&a, &mut seen, 0.3);
        plan(&a, &mut seen.inv, moved(1, s(slot_type::HOTBAR, 3), s(slot_type::SMITHING_MATERIAL, 52)));
        pump(&a, &mut seen, 1.0);
        let net = all.iter().find(|r| matches!(r.station, Station::Smithing { .. }) && r.inputs == [Some(DIAMOND_SWORD)]).expect("the sword upgrade").net;
        plan(&a, &mut seen.inv, take(vec![ReqAction::CraftRecipe { net, times: 1 }], 1));
        pump(&a, &mut seen, 1.0);
        let upgraded = seen.inv.get(Place::Inv(8)).map(|st| st.java);
        println!("smithing: hotbar 8 {upgraded:?}");
        close(&a, &mut seen, container);
        assert_eq!(upgraded, Some(NETHERITE_SWORD));
        give(&a, &mut seen, 8, None);

        // Loom: a white banner and red dye, the bottom stripe ("bs").
        give(&a, &mut seen, 1, Some((BANNER, 1)));
        give(&a, &mut seen, 2, Some((RED_DYE, 1)));
        let container = open(&a, &mut seen, 1493, spots[3], 18);
        plan(&a, &mut seen.inv, moved(1, s(slot_type::HOTBAR, 1), s(slot_type::LOOM_INPUT, 9)));
        pump(&a, &mut seen, 0.3);
        plan(&a, &mut seen.inv, moved(1, s(slot_type::HOTBAR, 2), s(slot_type::LOOM_DYE, 10)));
        pump(&a, &mut seen, 1.0);
        let button = recipes::loom_button(recipes::loom_patterns(), "bs", false).expect("stripe_bottom in the tag");
        a.button_click(container, button);
        pump(&a, &mut seen, 0.5);
        plan(&a, &mut seen.inv, take(vec![ReqAction::Loom { pattern: "bs".into() }], 1));
        pump(&a, &mut seen, 1.0);
        let banner = seen.inv.get(Place::Inv(8));
        let components = banner.and_then(|st| crate::items::patch::get(st.extra)).map(|st| format!("{st:?}")).unwrap_or_default();
        println!("loom: button {button}, hotbar 8 {banner:?} {components}");
        close(&a, &mut seen, container);
        assert_eq!(banner.map(|st| st.java), Some(BANNER));
        assert!(banner.is_some_and(|st| st.extra != 0), "no pattern on the banner");
        give(&a, &mut seen, 8, None);

        // The cartography table and brewing stand open as Bedrock screens.
        let container = open(&a, &mut seen, 1509, spots[4], 23);
        close(&a, &mut seen, container);
        let container = open(&a, &mut seen, 1276, spots[5], 11);
        assert_eq!(seen.inv.window.as_ref().map(|w| w.slots.len()), Some(5));
        close(&a, &mut seen, container);

        // The recipe book: a crafting table from four planks in hotbar 3, into hotbar 4.
        give(&a, &mut seen, 3, Some((PLANKS, 4)));
        pump(&a, &mut seen, 0.5);
        let net = all.iter().find(|r| r.output.0 == CRAFTING_TABLE && r.inputs.iter().all(|i| *i == Some(PLANKS))).expect("the crafting table recipe").net;
        let mut actions = vec![ReqAction::CraftAuto { net, times: 1 }, ReqAction::CraftResults];
        actions.extend((0..4).map(|_| ReqAction::Consume { count: 1, from: s(slot_type::HOTBAR, 3) }));
        actions.push(ReqAction::Take { count: 1, from: s(slot_type::CREATED_OUTPUT, 50), to: s(slot_type::HOTBAR, 4) });
        plan(&a, &mut seen.inv, Request { filters: Vec::new(), id: 3, actions });
        pump(&a, &mut seen, 1.0);
        let table = seen.inv.get(Place::Inv(4)).map(|st| (st.java, st.count));
        let planks = seen.inv.get(Place::Inv(3));
        println!("recipe book: hotbar 4 {table:?}, planks left {planks:?}");

        for p in spots {
            a.player_action(0, p, 1);
        }
        for i in 0..9 {
            give(&a, &mut seen, i, None);
        }
        thread::sleep(Duration::from_millis(500));
        assert_eq!(table, Some((CRAFTING_TABLE, 1)));
        assert!(planks.is_none());
    }

    /// A farmer's trades: the offers arrive, the bridge's UpdateTrade builds, and an offer is
    /// bought the way a Bedrock client asks (the payment placed, the trade, the result taken).
    /// The player must be an operator (it summons the villager).
    #[test]
    #[ignore]
    fn trades_with_a_villager() {
        use crate::items::{Inventory, Place, ReqAction, ReqSlot, Request, Window, slot_type, window_for_menu};
        use std::time::Instant;
        const VILLAGER: i32 = 143;
        struct Seen {
            inv: Inventory,
            feet: Option<[f64; 3]>,
            villager: Option<(i32, [f64; 3])>,
            trades: Option<(i32, Vec<crate::items::Trade>, i32)>,
        }
        let pump = |a: &JavaSession, s: &mut Seen, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Ready { position, .. } | FromJava::Teleport { position, .. } => s.feet = Some(position),
                        FromJava::EntityAdded { entity_id, kind: VILLAGER, position, .. } => s.villager = Some((entity_id, position)),
                        FromJava::OpenWindow { container, menu, title } => {
                            println!("menu {menu} \"{title}\" opened as window {container}");
                            s.inv.window = window_for_menu(menu).map(|(kind, layout)| Window::new(container, kind, layout));
                        }
                        FromJava::Trades { container, trades, level, .. } => {
                            if let Some(w) = s.inv.window.as_mut() {
                                w.trades = trades.clone();
                            }
                            s.trades = Some((container, trades, level));
                        }
                        FromJava::Window { container, state, slots } => {
                            if let Some(w) = s.inv.window.as_mut() {
                                w.state = state;
                            }
                            for (slot, item) in slots {
                                if let Some(p) = s.inv.from_java(container, slot) {
                                    s.inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::Inventory { slots, .. } => {
                            for (slot, item) in slots {
                                if let Some(p) = Place::from_java_slot(slot) {
                                    s.inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::Chat(line) => println!("chat: {line}"),
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
        };
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_trader");
        let mut seen = Seen { inv: Inventory::default(), feet: None, villager: None, trades: None };
        pump(&a, &mut seen, 4.0);
        let f = seen.feet.expect("a position");
        a.chat("/kill @e[type=minecraft:villager,distance=..20]");
        pump(&a, &mut seen, 1.0);
        seen.villager = None;
        a.chat(&format!(
            "/summon minecraft:villager {} {} {} {{VillagerData:{{profession:\"minecraft:farmer\",level:2,type:\"minecraft:plains\"}},NoAI:1b}}",
            f[0].floor() + 2.5,
            f[1],
            f[2].floor() + 0.5
        ));
        pump(&a, &mut seen, 2.0);
        let (villager, at) = seen.villager.expect("the villager in view");
        // Payment: everything a farmer may ask for, in the hotbar.
        let wants: Vec<i32> = vec![1066, 1013]; // wheat, emerald
        for (i, item) in wants.iter().enumerate() {
            a.set_creative_slot(36 + i as i16, Some((*item, 64, 0)));
            seen.inv.set_from_java(Place::Inv(i as u8), Some((*item, 64)));
        }
        pump(&a, &mut seen, 1.0);
        a.interact(villager, [0.0, 1.0, 0.0]);
        let _ = at;
        pump(&a, &mut seen, 2.0);
        let (container, trades, level) = seen.trades.clone().expect("the villager's offers");
        println!("level {level}, {} trades: {trades:?}", trades.len());
        let ver = crate::proto::version(2225).unwrap();
        let packet = crate::items::update_trade(crate::items::for_version(ver), crate::palette::for_version(ver), container as u8, 1, 2, "Farmer", &trades, level);
        assert!(packet.len() > 100, "UpdateTrade {} bytes", packet.len());
        // The first offer the hotbar pays for.
        let (index, trade) = trades.iter().enumerate().find(|(_, t)| t.buy_a.is_some_and(|b| wants.contains(&b.0)) && t.buy_b.is_none() && !t.out_of_stock).expect("an offer we can pay");
        let (pay, price) = (trade.buy_a.unwrap().0, trade.buy_a.unwrap().1);
        let hotbar = wants.iter().position(|w| *w == pay).unwrap() as u8;
        let s = |t, slot| ReqSlot { slot_type: t, slot };
        let cursor = s(slot_type::CURSOR, 0);
        let plan = |a: &JavaSession, inv: &mut Inventory, req: Request| {
            let (_, clicks) = inv.survival(&req).unwrap_or_else(|| panic!("no plan for {:?}", req.actions));
            let state = inv.window.as_ref().map_or(0, |w| w.state);
            for c in &clicks {
                a.click(state, c);
            }
        };
        // The client puts the payment in, then trades.
        plan(&a, &mut seen.inv, Request { filters: Vec::new(), id: 1, actions: vec![ReqAction::Take { count: price as u8, from: s(slot_type::HOTBAR, hotbar), to: cursor }, ReqAction::Place { count: price as u8, from: cursor, to: s(slot_type::TRADE2_INGREDIENT_1, 4) }] });
        pump(&a, &mut seen, 1.0);
        a.select_trade(index as i32);
        pump(&a, &mut seen, 0.5);
        let req = Request {
            filters: Vec::new(),
            id: 2,
            actions: vec![
                ReqAction::CraftRecipe { net: index as u32 + 1, times: 1 },
                ReqAction::CraftResults,
                ReqAction::Consume { count: price as u8, from: s(slot_type::TRADE2_INGREDIENT_1, 4) },
                ReqAction::Take { count: trade.sell.1 as u8, from: s(slot_type::CREATED_OUTPUT, 50), to: s(slot_type::HOTBAR, 8) },
            ],
        };
        plan(&a, &mut seen.inv, req);
        pump(&a, &mut seen, 1.5);
        let bought = seen.inv.get(Place::Inv(8)).map(|st| (st.java, st.count));
        println!("bought {bought:?} for {price} of {pay}; trades now {:?}", seen.trades.as_ref().map(|t| t.1.get(index).map(|t| t.uses)));
        a.close_inventory(container);
        for i in 0..9 {
            a.set_creative_slot(36 + i, None);
        }
        a.chat("/kill @e[type=minecraft:villager,distance=..20]");
        thread::sleep(Duration::from_millis(500));
        assert_eq!(bought, Some((trade.sell.0, trade.sell.1 as u8)));
    }

    /// A beacon on a one-level iron pyramid: its screen opens with the level, an iron ingot is
    /// paid and speed chosen as the bridge passes a Bedrock request on. Needs an operator.
    #[test]
    #[ignore]
    fn beacon_takes_its_powers() {
        use crate::items::{Inventory, Place, ReqAction, ReqSlot, Request, Window, slot_type, window_for_menu};
        use std::time::Instant;
        const IRON_INGOT: i32 = 1018;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_trader");
        let mut inv = Inventory::default();
        let mut feet = None;
        let mut pump = |a: &JavaSession, inv: &mut Inventory, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Ready { position, .. } | FromJava::Teleport { position, .. } => feet = Some(position),
                        FromJava::OpenWindow { container, menu, .. } => {
                            println!("menu {menu} opened as window {container}");
                            inv.window = window_for_menu(menu).map(|(kind, layout)| Window::new(container, kind, layout));
                        }
                        FromJava::Window { container, state, slots } => {
                            if let Some(w) = inv.window.as_mut() {
                                w.state = state;
                            }
                            for (slot, item) in slots {
                                if let Some(p) = inv.from_java(container, slot) {
                                    inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::WindowData { container, id, value } => {
                            if let Some(w) = inv.window.as_mut().filter(|w| w.java_id == container)
                                && let Some(d) = w.data.get_mut(id as usize)
                            {
                                *d = i32::from(value);
                            }
                        }
                        FromJava::Chat(line) => println!("chat: {line}"),
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
            feet
        };
        let f = pump(&a, &mut inv, 4.0).expect("a position");
        let (x, y, z) = (f[0].floor() as i32, f[1].floor() as i32 + 8, f[2].floor() as i32 + 3);
        a.chat(&format!("/fill {} {} {} {} {} {} minecraft:iron_block", x - 1, y, z - 1, x + 1, y, z + 1));
        a.chat(&format!("/setblock {x} {} {z} minecraft:beacon", y + 1));
        a.chat(&format!("/tp @s {x} {} {}", y + 1, z - 2));
        pump(&a, &mut inv, 6.0); // Java counts the levels every 80 ticks
        a.set_creative_slot(36, Some((IRON_INGOT, 1, 0)));
        inv.set_from_java(Place::Inv(0), Some((IRON_INGOT, 1)));
        a.use_item_on([x, y + 1, z], 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut inv, 1.5);
        let s = |t, slot| ReqSlot { slot_type: t, slot };
        let cursor = s(slot_type::CURSOR, 0);
        let req = Request { filters: Vec::new(), id: 1, actions: vec![ReqAction::Take { count: 1, from: s(slot_type::HOTBAR, 0), to: cursor }, ReqAction::Place { count: 1, from: cursor, to: s(slot_type::BEACON_PAYMENT, 27) }] };
        let (_, clicks) = inv.survival(&req).expect("a plan for the payment");
        let state = inv.window.as_ref().map_or(0, |w| w.state);
        for c in &clicks {
            a.click(state, c);
        }
        pump(&a, &mut inv, 1.0);
        let w = inv.window.as_ref().expect("the beacon's screen");
        println!("beacon data {:?}, payment {:?}", &w.data[..3], w.slots[0]);
        let powers = w.beacon_powers(1, 0).expect("speed at this level");
        a.set_beacon(powers.0, powers.1);
        pump(&a, &mut inv, 1.0);
        let w = inv.window.as_ref().expect("the beacon's screen");
        let (primary, payment) = (w.data[1], w.slots[0]);
        println!("after: data {:?}, payment {payment:?}", &w.data[..3]);
        a.close_inventory(w.java_id);
        a.chat(&format!("/fill {} {} {} {} {} {} minecraft:air", x - 1, y, z - 1, x + 1, y + 1, z + 1));
        a.set_creative_slot(36, None);
        thread::sleep(Duration::from_millis(500));
        assert_eq!(primary, 1, "speed (Bedrock's 1)");
        assert!(payment.is_none(), "the ingot was taken");
    }

    /// A tamed donkey with a chest, ridden: the inventory command opens its screen, which the
    /// bridge lays out as Bedrock's mount screen, and an item goes into the chest. Needs an
    /// operator.
    #[test]
    #[ignore]
    fn donkey_inventory_opens_from_the_saddle() {
        use crate::items::{Inventory, Place, ReqAction, ReqSlot, Request, slot_type};
        use std::time::Instant;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_trader");
        let mut inv = Inventory::default();
        let (mut me, mut feet, mut opened) = (None, None, None);
        let mut pump = |a: &JavaSession, inv: &mut Inventory, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Ready { entity_id, position, .. } => {
                            me = Some(entity_id);
                            feet = Some(position);
                        }
                        FromJava::MountWindow { container, columns, entity_id, kind } => {
                            println!("mount window {container}: {columns} columns, entity {entity_id} type {kind}");
                            let (w, open) = crate::items::mount_window(container, columns, i64::from(entity_id), kind);
                            assert!(open.len() > 20);
                            inv.window = Some(w);
                            opened = Some((container, kind));
                        }
                        FromJava::Window { container, state, slots } => {
                            if let Some(w) = inv.window.as_mut() {
                                w.state = state;
                            }
                            for (slot, item) in slots {
                                if let Some(p) = inv.from_java(container, slot) {
                                    inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::Chat(line) => println!("chat: {line}"),
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
            (me, feet, opened)
        };
        let (me, f, _) = pump(&a, &mut inv, 4.0);
        let (me, f) = (me.expect("own id"), f.expect("a position"));
        a.chat("/kill @e[type=minecraft:donkey,distance=..20]");
        a.chat(&format!("/summon minecraft:donkey {} {} {} {{Tame:1b,ChestedHorse:1b,NoAI:1b}}", f[0], f[1], f[2] + 2.0));
        pump(&a, &mut inv, 1.0);
        a.chat("/ride @s mount @e[type=minecraft:donkey,limit=1,sort=nearest]");
        pump(&a, &mut inv, 1.0);
        a.set_creative_slot(36, Some((1, 5, 0)));
        inv.set_from_java(Place::Inv(0), Some((1, 5)));
        a.command(me, 5);
        let (_, _, opened) = pump(&a, &mut inv, 1.5);
        let (container, kind) = opened.expect("the donkey's screen");
        assert_eq!(kind, crate::items::mount::DONKEY);
        let s = |t, slot| ReqSlot { slot_type: t, slot };
        let cursor = s(slot_type::CURSOR, 0);
        let req = Request { filters: Vec::new(), id: 1, actions: vec![ReqAction::Take { count: 5, from: s(slot_type::HOTBAR, 0), to: cursor }, ReqAction::Place { count: 5, from: cursor, to: s(slot_type::LEVEL_ENTITY, 1) }] };
        let (_, clicks) = inv.survival(&req).expect("a plan into the chest");
        let state = inv.window.as_ref().map_or(0, |w| w.state);
        for c in &clicks {
            a.click(state, c);
        }
        pump(&a, &mut inv, 1.0);
        let chest = inv.get(Place::Win(2));
        println!("donkey chest slot 0: {chest:?}, clicks {:?}", clicks.iter().map(|c| c.slot).collect::<Vec<_>>());
        a.close_inventory(container);
        a.chat("/kill @e[type=minecraft:donkey,distance=..20]");
        a.set_creative_slot(36, None);
        thread::sleep(Duration::from_millis(500));
        assert_eq!(chest.map(|s| (s.java, s.count)), Some((1, 5)));
    }

    /// A book and quill is written in and signed as the bridge passes Bedrock's edits on: Java
    /// turns it into a written book, whose pages the bridge gives Bedrock. Needs an operator.
    #[test]
    #[ignore]
    fn books_are_written_and_signed() {
        use crate::items::{BookEdit, Inventory, Place, WRITABLE_BOOK, book_pages, edit_book, with_pages};
        use std::time::Instant;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_trader");
        let mut inv = Inventory::default();
        let pump = |a: &JavaSession, inv: &mut Inventory, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Inventory { slots, .. } => {
                            for (slot, item) in slots {
                                if let Some(p) = Place::from_java_slot(slot) {
                                    inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
        };
        pump(&a, &mut inv, 4.0);
        a.hold(0);
        a.set_creative_slot(36, Some((WRITABLE_BOOK, 1, 0)));
        pump(&a, &mut inv, 1.0);
        let mut pages = Vec::new();
        for edit in [BookEdit::Replace { page: 0, text: "first page".into() }, BookEdit::Add { page: 1, text: "second".into() }] {
            pages = edit_book(pages, &edit).unwrap();
        }
        a.edit_book(0, pages.clone(), None);
        pump(&a, &mut inv, 1.5);
        let written = inv.get(Place::Inv(0)).expect("the book");
        println!("after writing: {written:?}, pages {:?}", book_pages(written.extra));
        assert_eq!(book_pages(written.extra), pages);
        assert_eq!(with_pages(0, &pages), written.extra, "the bridge's copy is Java's");
        a.edit_book(0, pages, Some("Bridge".into()));
        pump(&a, &mut inv, 1.5);
        let signed = inv.get(Place::Inv(0)).expect("the signed book");
        let reg = crate::items::for_version(crate::proto::version(2225).unwrap());
        let k = reg.bedrock(signed.java).expect("a Bedrock item");
        let (_, nbt) = reg.bedrock_look(k, signed.extra);
        let nbt = nbt.expect("a written book's NBT");
        let text = String::from_utf8_lossy(&nbt);
        println!("signed: {signed:?}, {} bytes of NBT", nbt.len());
        a.set_creative_slot(36, None);
        thread::sleep(Duration::from_millis(500));
        assert_eq!(signed.java, WRITABLE_BOOK + 1, "a written book");
        for s in ["first page", "second", "Bridge", "bridge_trader"] {
            assert!(text.contains(s), "{s} in the NBT");
        }
    }

    /// A crafter: its screen opens as Bedrock's, an item goes into its grid, and a slot turned
    /// off (as Bedrock's toggle is passed on) shows in the block entity. Needs an operator.
    #[test]
    #[ignore]
    fn crafter_takes_items_and_toggles() {
        use crate::items::{Inventory, Place, ReqAction, ReqSlot, Request, Window, crafter_entity, slot_type, window_for_menu};
        use std::time::Instant;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_trader");
        let mut inv = Inventory::default();
        let mut feet = None;
        let mut pump = |a: &JavaSession, inv: &mut Inventory, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Ready { position, .. } | FromJava::Teleport { position, .. } => feet = Some(position),
                        FromJava::OpenWindow { container, menu, .. } => {
                            println!("menu {menu} opened as window {container}");
                            inv.window = window_for_menu(menu).map(|(kind, layout)| Window::new(container, kind, layout));
                        }
                        FromJava::Window { container, state, slots } => {
                            if let Some(w) = inv.window.as_mut() {
                                w.state = state;
                            }
                            for (slot, item) in slots {
                                if let Some(p) = inv.from_java(container, slot) {
                                    inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::WindowData { container, id, value } => {
                            if let Some(w) = inv.window.as_mut().filter(|w| w.java_id == container)
                                && let Some(d) = w.data.get_mut(id as usize)
                            {
                                *d = i32::from(value);
                            }
                        }
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
            feet
        };
        let f = pump(&a, &mut inv, 4.0).expect("a position");
        let (x, y, z) = (f[0].floor() as i32, f[1].floor() as i32, f[2].floor() as i32 + 2);
        a.chat(&format!("/setblock {x} {y} {z} minecraft:crafter"));
        a.set_creative_slot(36, Some((1, 3, 0)));
        inv.set_from_java(Place::Inv(0), Some((1, 3)));
        pump(&a, &mut inv, 1.0);
        a.use_item_on([x, y, z], 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut inv, 1.5);
        let s = |t, slot| ReqSlot { slot_type: t, slot };
        let cursor = s(slot_type::CURSOR, 0);
        let req = Request { filters: Vec::new(), id: 1, actions: vec![ReqAction::Take { count: 3, from: s(slot_type::HOTBAR, 0), to: cursor }, ReqAction::Place { count: 3, from: cursor, to: s(slot_type::LEVEL_ENTITY, 4) }] };
        let (_, clicks) = inv.survival(&req).expect("a plan into the grid");
        let w = inv.window.as_ref().expect("the crafter's screen");
        let (state, container) = (w.state, w.java_id);
        for c in &clicks {
            a.click(state, c);
        }
        a.crafter_slot(container, 1, false);
        pump(&a, &mut inv, 1.0);
        let w = inv.window.as_ref().expect("the crafter's screen");
        let (centre, data) = (inv.get(Place::Win(4)), w.data);
        println!("centre {centre:?}, data {data:?}");
        let packet = crafter_entity([x, y, z], &data);
        a.close_inventory(container);
        a.chat(&format!("/setblock {x} {y} {z} minecraft:air"));
        a.set_creative_slot(36, None);
        thread::sleep(Duration::from_millis(500));
        assert_eq!(centre.map(|s| (s.java, s.count)), Some((1, 3)));
        assert_eq!(data[1], 1, "slot 1 disabled");
        assert!(packet.len() > 30);
    }

    /// Signs: one set with text comes to the bridge as a sign's text; a click on it opens Java's
    /// editor, and the lines the bridge splits from Bedrock's text are what Java then holds.
    /// Needs an operator.
    #[test]
    #[ignore]
    fn signs_are_read_and_written() {
        use std::time::Instant;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_trader");
        let (mut feet, mut signs, mut editor) = (None, Vec::new(), None);
        let mut pump = |a: &JavaSession, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Ready { position, .. } | FromJava::Teleport { position, .. } => feet = Some(position),
                        FromJava::Sign { pos, text } => signs.push((pos, text)),
                        FromJava::SignEditor { pos, front } => editor = Some((pos, front)),
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
            (feet, signs.clone(), editor)
        };
        let f = pump(&a, 4.0).0.expect("a position");
        let (x, y, z) = (f[0].floor() as i32, f[1].floor() as i32, f[2].floor() as i32 + 2);
        a.chat(&format!(
            "/setblock {x} {y} {z} minecraft:oak_sign{{front_text:{{messages:[\"first\",\"second\",\"\",\"\"],color:\"red\",has_glowing_text:1b}}}}"
        ));
        let (_, seen, _) = pump(&a, 1.5);
        let (_, text) = seen.iter().rev().find(|(p, _)| *p == [x, y, z]).cloned().expect("the sign's text");
        println!("set: {text:?}");
        a.use_item_on([x, y, z], 1, [0.5, 0.5, 0.5]);
        let (_, _, opened) = pump(&a, 1.0);
        println!("editor: {opened:?}");
        let lines = crate::world::sign_lines("written from bedrock with a long line\nbye", false);
        a.sign_update([x, y, z], lines.clone(), true);
        let (_, seen, _) = pump(&a, 1.5);
        let (_, after) = seen.iter().rev().find(|(p, _)| *p == [x, y, z]).cloned().expect("the sign's new text");
        println!("written: {after:?}");
        a.chat(&format!("/setblock {x} {y} {z} minecraft:air"));
        thread::sleep(Duration::from_millis(500));
        assert_eq!((text.front.lines[0].as_str(), text.front.color.as_str(), text.front.glowing), ("first", "red", true));
        assert_eq!(opened, Some(([x, y, z], true)));
        assert_eq!(after.front.lines, lines);
    }

    /// Titles, a boss bar, particles and an explosion's push come to the bridge as it shows
    /// them.
    /// Needs an operator.
    #[test]
    #[ignore]
    fn titles_bosses_and_blasts() {
        use std::time::Instant;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_trader");
        let mut feet = None;
        let mut seen: Vec<FromJava> = Vec::new();
        let mut pump = |a: &JavaSession, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Ready { position, .. } | FromJava::Teleport { position, .. } => feet = Some(position),
                        FromJava::Closed(r) => panic!("{r}"),
                        e @ (FromJava::Title { .. } | FromJava::TitleTimes(_) | FromJava::Boss { .. } | FromJava::Explosion { .. } | FromJava::Particles { .. }) => {
                            seen.push(e)
                        }
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
            feet
        };
        let f = pump(&a, 4.0).expect("a position");
        a.chat("/title @s times 5 40 5");
        a.chat("/title @s subtitle \"sub\"");
        a.chat("/title @s title \"Big title\"");
        a.chat("/title @s actionbar \"bar text\"");
        a.chat("/particle minecraft:heart ~ ~2 ~ 0.5 0.5 0.5 0 5");
        a.chat("/bossbar add bridge:test \"Bridge boss\"");
        a.chat("/bossbar set bridge:test players @s");
        a.chat("/bossbar set bridge:test value 50");
        a.chat("/gamemode survival");
        a.chat(&format!("/summon minecraft:tnt {} {} {} {{fuse:1}}", f[0] + 2.0, f[1], f[2]));
        pump(&a, 2.0);
        a.chat("/bossbar remove bridge:test");
        a.chat("/gamemode creative");
        a.chat("/effect give @s minecraft:instant_health 1 5");
        pump(&a, 1.0);
        for e in &seen {
            println!("{e:?}");
        }
        let has = |f: &dyn Fn(&FromJava) -> bool| seen.iter().any(f);
        assert!(has(&|e| matches!(e, FromJava::Title { kind: 2, text } if text == "Big title")));
        assert!(has(&|e| matches!(e, FromJava::Title { kind: 3, text } if text == "sub")));
        assert!(has(&|e| matches!(e, FromJava::Title { kind: 4, text } if text == "bar text")));
        assert!(has(&|e| matches!(e, FromJava::TitleTimes([5, 40, 5]))));
        assert!(has(&|e| matches!(e, FromJava::Boss { change: BossChange::Add { name, .. }, .. } if name == "Bridge boss")));
        assert!(has(&|e| matches!(e, FromJava::Boss { change: BossChange::Remove, .. })));
        assert!(has(&|e| matches!(e, FromJava::Explosion { knockback: Some(_), .. })));
        assert!(has(&|e| matches!(e, FromJava::Particles { kind, count: 5, .. } if crate::world::java_particle(*kind) == Some("minecraft:heart_particle"))));
    }

    /// Block events: a chest opened (its lid) and a note block played reach the bridge.
    /// Needs an operator.
    #[test]
    #[ignore]
    fn chest_lids_and_notes() {
        use std::time::Instant;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_trader");
        let (mut feet, mut events, mut container) = (None, Vec::new(), None);
        let mut pump = |a: &JavaSession, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Ready { position, .. } | FromJava::Teleport { position, .. } => feet = Some(position),
                        FromJava::BlockEvent { pos, kind, param } => events.push((pos, kind, param)),
                        FromJava::OpenWindow { container: c, .. } => container = Some(c),
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
            (feet, events.clone(), container)
        };
        let f = pump(&a, 4.0).0.expect("a position");
        let (x, y, z) = (f[0].floor() as i32, f[1].floor() as i32, f[2].floor() as i32 + 2);
        a.chat(&format!("/setblock {x} {y} {z} minecraft:chest"));
        a.chat(&format!("/setblock {} {y} {z} minecraft:note_block[note=5]", x + 1));
        pump(&a, 1.0);
        a.use_item_on([x, y, z], 1, [0.5, 1.0, 0.5]);
        a.chat(&format!("/setblock {} {} {z} minecraft:redstone_block", x + 1, y - 1));
        let (_, events, container) = pump(&a, 1.5);
        if let Some(c) = container {
            a.close_inventory(c);
        }
        a.chat(&format!("/fill {x} {} {z} {} {y} {z} minecraft:air", y - 1, x + 1));
        thread::sleep(Duration::from_millis(500));
        println!("{events:?}");
        assert!(events.contains(&([x, y, z], 1, 1)), "the chest's lid");
        assert!(events.iter().any(|(p, _, _)| *p == [x + 1, y, z]), "the note block");
    }

    /// Weather: rain and thunder strengths reach the bridge. Needs an operator.
    #[test]
    #[ignore]
    fn weather_comes_through() {
        use std::time::Instant;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_trader");
        let mut seen = Vec::new();
        let mut pump = |a: &JavaSession, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Weather { rain, thunder } => seen.push((rain, thunder)),
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
            seen.clone()
        };
        pump(&a, 4.0);
        a.chat("/weather thunder");
        pump(&a, 4.0);
        a.chat("/weather clear");
        let seen = pump(&a, 4.0);
        println!("{seen:?}");
        assert!(seen.iter().any(|(r, _)| r.is_some_and(|r| r > 0.0)), "rain");
        assert!(seen.iter().any(|(_, t)| t.is_some_and(|t| t > 0.0)), "thunder");
        assert!(seen.iter().any(|(r, _)| *r == Some(1.0) || *r == Some(0.0)), "rain start or stop");
    }

    /// A painting hung by command reaches the bridge with its variant (one Bedrock has) and
    /// facing. Needs an operator.
    #[test]
    #[ignore]
    fn paintings_come_with_their_variant() {
        use std::time::Instant;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_trader");
        let (mut feet, mut paintings) = (None, Vec::new());
        let mut pump = |a: &JavaSession, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Ready { position, .. } | FromJava::Teleport { position, .. } => feet = Some(position),
                        FromJava::Painting { variant, facing, position, .. } => paintings.push((variant, facing, position)),
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
            (feet, paintings.clone())
        };
        let f = pump(&a, 4.0).0.expect("a position");
        let (x, y, z) = (f[0].floor() as i32, f[1].floor() as i32 + 1, f[2].floor() as i32 + 3);
        a.chat(&format!("/fill {} {} {} {} {} {} minecraft:stone", x - 2, y - 1, z, x + 2, y + 2, z));
        a.chat(&format!("/summon minecraft:painting {x} {y} {} {{facing:2b,variant:\"minecraft:kebab\"}}", z - 1));
        let (_, seen) = pump(&a, 1.5);
        a.chat("/kill @e[type=minecraft:painting,distance=..10]");
        a.chat(&format!("/fill {} {} {} {} {} {} minecraft:air", x - 2, y - 1, z, x + 2, y + 2, z));
        thread::sleep(Duration::from_millis(500));
        println!("{seen:?}");
        // The test server (Horizon's) picks a variant that fits, whatever the command asks.
        let (variant, facing, position) = seen.last().cloned().expect("the painting");
        assert!(variant.starts_with("minecraft:"));
        assert_eq!(facing, 2, "north");
        assert!(crate::world::add_painting(1, &variant, facing, position).is_some());
    }

    /// A lectern with a written book: its screen opens with the book, which the bridge shows
    /// Bedrock in the lectern's block entity, and a page turn (Java's button) moves Java's page.
    /// Needs an operator.
    #[test]
    #[ignore]
    fn lectern_shows_its_book() {
        use crate::items::{Inventory, Window, book_page_count, window_for_menu};
        use std::time::Instant;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_trader");
        let mut inv = Inventory::default();
        let mut feet = None;
        let mut pump = |a: &JavaSession, inv: &mut Inventory, secs: f64| {
            let end = Instant::now() + Duration::from_secs_f64(secs);
            while Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Ready { position, .. } | FromJava::Teleport { position, .. } => feet = Some(position),
                        FromJava::OpenWindow { container, menu, .. } => {
                            println!("menu {menu} opened as window {container}");
                            inv.window = window_for_menu(menu).map(|(kind, layout)| Window::new(container, kind, layout));
                        }
                        FromJava::Window { container, state, slots } => {
                            if let Some(w) = inv.window.as_mut() {
                                w.state = state;
                            }
                            for (slot, item) in slots {
                                if let Some(p) = inv.from_java(container, slot) {
                                    inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::WindowData { container, id, value } => {
                            if let Some(w) = inv.window.as_mut().filter(|w| w.java_id == container)
                                && let Some(d) = w.data.get_mut(id as usize)
                            {
                                *d = i32::from(value);
                            }
                        }
                        FromJava::Chat(line) => println!("chat: {line}"),
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
            feet
        };
        let f = pump(&a, &mut inv, 4.0).expect("a position");
        let (x, y, z) = (f[0].floor() as i32, f[1].floor() as i32, f[2].floor() as i32 + 2);
        a.chat(&format!(
            "/setblock {x} {y} {z} minecraft:lectern[has_book=true]{{Book:{{id:\"minecraft:written_book\",count:1,components:{{\"minecraft:written_book_content\":{{title:\"Lectern\",author:\"bridge\",pages:[\"one\",\"two\",\"three\"]}}}}}}}}"
        ));
        pump(&a, &mut inv, 1.0);
        assert_eq!(crate::palette::java_lectern(0), None);
        a.use_item_on([x, y, z], 1, [0.5, 1.0, 0.5]);
        pump(&a, &mut inv, 1.5);
        let w = inv.window.as_ref().expect("the lectern's screen");
        let book = w.slots[0].expect("its book");
        let pages = book_page_count(book.extra);
        let container = w.java_id;
        println!("book {book:?}: {pages} pages, page {}", w.data[0]);
        a.button_click(container, 2);
        pump(&a, &mut inv, 1.0);
        let page = inv.window.as_ref().map_or(-1, |w| w.data[0]);
        println!("after a turn: page {page}");
        a.close_inventory(container);
        a.chat(&format!("/setblock {x} {y} {z} minecraft:air"));
        thread::sleep(Duration::from_millis(500));
        assert_eq!(pages, 3);
        assert_eq!(page, 1);
    }

    /// A log in the inventory grid and a click on the result give four planks, using the
    /// recipe network id the bridge sends Bedrock.
    #[test]
    #[ignore]
    fn crafts_planks() {
        use crate::items::{Inventory, Place, ReqAction, ReqSlot, Request, slot_type};
        const LOG: i32 = 163;
        const PLANKS: i32 = 63;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let recipes = crate::recipes::global();
        let net = recipes.iter().find(|r| r.output.0 == PLANKS && r.inputs == vec![Some(LOG)]).expect("oak planks from an oak log").net;
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_craft");
        let mut inv = Inventory::default();
        let mut state = 0;
        let pump = |a: &JavaSession, inv: &mut Inventory, state: &mut i32, secs: u64| {
            let end = std::time::Instant::now() + Duration::from_secs(secs);
            while std::time::Instant::now() < end {
                for ev in a.poll() {
                    match ev {
                        FromJava::Inventory { state: st, slots } => {
                            if let Some(st) = st {
                                *state = st;
                            }
                            for (slot, item) in slots {
                                if let Some(p) = inv.from_java(0, slot) {
                                    inv.set_java(p, item);
                                }
                            }
                        }
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(20));
            }
        };
        pump(&a, &mut inv, &mut state, 4);
        a.set_creative_slot(36, Some((LOG, 1, 0)));
        a.set_creative_slot(37, None);
        pump(&a, &mut inv, &mut state, 1);
        inv.set_from_java(Place::Inv(0), Some((LOG, 1))); // the server does not echo creative sets
        inv.set_from_java(Place::Inv(1), None);
        let s = |t, slot| ReqSlot { slot_type: t, slot };
        let req = Request { filters: Vec::new(), id: 1, actions: vec![ReqAction::Take { count: 1, from: s(slot_type::HOTBAR, 0), to: s(slot_type::CURSOR, 0) }, ReqAction::Place { count: 1, from: s(slot_type::CURSOR, 0), to: s(slot_type::CRAFTING_INPUT, 28) }] };
        for c in &inv.survival(&req).unwrap().1 {
            a.click(state, c);
        }
        pump(&a, &mut inv, &mut state, 1);
        println!("grid 0: {:?}", inv.get(Place::Grid(0)));
        let req = Request { filters: Vec::new(), id: 2, actions: vec![ReqAction::CraftRecipe { net, times: 1 }, ReqAction::Consume { count: 1, from: s(slot_type::CRAFTING_INPUT, 28) }, ReqAction::Take { count: 4, from: s(slot_type::CREATED_OUTPUT, 50), to: s(slot_type::HOTBAR, 1) }] };
        let (_, clicks) = inv.survival_crafting(&req, &|n| crate::recipes::get(recipes, n)).unwrap();
        for c in &clicks {
            a.click(state, c);
        }
        pump(&a, &mut inv, &mut state, 2);
        let got = inv.get(Place::Inv(1)).map(|s| (s.java, s.count));
        println!("hotbar 1 after crafting: {got:?}, grid 0: {:?}", inv.get(Place::Grid(0)));
        a.set_creative_slot(37, None);
        thread::sleep(Duration::from_millis(300));
        assert_eq!(got, Some((PLANKS, 4)));
    }

    /// Another player's arm swing and sneaking reach the bridge.
    #[test]
    #[ignore]
    fn swings_arrive() {
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let port: u16 = port.parse().unwrap();
        let a = JavaSession::connect(host, port, "bridge_swing_a");
        thread::sleep(Duration::from_secs(2));
        let mut at = [0.0; 3];
        for ev in a.poll() {
            if let FromJava::Ready { position, .. } = ev {
                at = position;
            }
        }
        let b = JavaSession::connect(host, port, "bridge_swing_b");
        for i in 0..120 {
            a.step([at[0] + (i % 2) as f64 * 0.1, at[1], at[2]], 0.0, 0.0, true);
            b.step([at[0] + 2.0 + (i % 2) as f64 * 0.1, at[1], at[2]], 0.0, 0.0, true);
            a.tick_end();
            b.tick_end();
            thread::sleep(Duration::from_millis(50));
        }
        for ev in b.poll() {
            if let FromJava::PlayerAdded { ref name, entity_id, .. } = ev {
                println!("ev added {name} {entity_id}");
            }
            if let FromJava::Ready { entity_id, .. } = ev {
                println!("ev b is {entity_id}");
            }
        }
        for i in 0..20 {
            if i % 5 == 0 {
                a.swing();
            }
            a.input(32); // shift
            a.tick_end();
            b.tick_end();
            thread::sleep(Duration::from_millis(50));
        }
        let end = std::time::Instant::now() + Duration::from_secs(2);
        let (mut swings, mut flags) = (0, Vec::new());
        while std::time::Instant::now() < end {
            for ev in b.poll() {
                match ev {
                    FromJava::Swing(_) => swings += 1,
                    FromJava::Flags { shared, pose, .. } => flags.push((shared, pose)),
                    FromJava::Chunk { .. } | FromJava::Block { .. } | FromJava::Time(_) => {}
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
        println!("seen {swings} swings, flags {flags:?}");
        assert!(swings > 0);
    }

    /// A block placed with UseItemOn comes back to the placer as a block update.
    #[test]
    #[ignore]
    fn placing_echoes() {
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_place");
        let mut at = None;
        for _ in 0..100 {
            for ev in a.poll() {
                if let FromJava::Ready { position, .. } = ev {
                    at = Some(position);
                }
            }
            if at.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let at = at.expect("ready");
        println!("at {at:?}");
        for _ in 0..40 {
            a.step(at, 0.0, 0.0, true);
            a.tick_end();
            a.poll();
            thread::sleep(Duration::from_millis(50));
        }
        a.set_creative_slot(36, Some((1, 1, 0)));
        a.hold(0);
        let below = [at[0].floor() as i32 + 1, at[1].floor() as i32 - 1, at[2].floor() as i32];
        a.use_item_on(below, 1, [0.5, 1.0, 0.5]);
        let end = std::time::Instant::now() + Duration::from_secs(2);
        let mut seen = Vec::new();
        while std::time::Instant::now() < end {
            a.tick_end();
            for ev in a.poll() {
                if let FromJava::Block { pos, state } = ev {
                    println!("block {pos:?} = {state}");
                    seen.push(pos);
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(seen.contains(&[below[0], below[1] + 1, below[2]]));
    }

    /// Attacking a mob in view hurts it.
    #[test]
    #[ignore]
    fn attacks_hurt() {
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_hit");
        let mut at = None;
        let mut mobs: HashMap<i32, [f64; 3]> = HashMap::new();
        let end = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < end {
            for ev in a.poll() {
                match ev {
                    FromJava::Ready { position, .. } => at = Some(position),
                    FromJava::EntityAdded { entity_id, kind, position, .. } if kind != PLAYER_TYPE => {
                        mobs.insert(entity_id, position);
                    }
                    _ => {}
                }
            }
            if let Some(p) = at {
                a.step(p, 0.0, 0.0, true);
            }
            a.tick_end();
            thread::sleep(Duration::from_millis(50));
        }
        let mut at = at.expect("ready");
        // Fly (creative) to the nearest mob, half a block a tick, and keep its position fresh.
        if let Some((&id, _)) = mobs.iter().min_by(|a, b| {
            let d = |p: &[f64; 3]| (0..3).map(|i| (p[i] - at[i]).powi(2)).sum::<f64>();
            d(a.1).total_cmp(&d(b.1))
        }) {
            a.fly(true);
            for _ in 0..400 {
                for ev in a.poll() {
                    match ev {
                        FromJava::EntityMoved { entity_id, position, .. } | FromJava::EntityAdded { entity_id, position, .. } => {
                            mobs.insert(entity_id, position);
                        }
                        FromJava::Teleport { position, .. } => at = position,
                        _ => {}
                    }
                }
                let goal = mobs[&id];
                let goal = [goal[0] + 1.5, goal[1] + 0.5, goal[2]];
                let d = (0..3).map(|i| goal[i] - at[i]).collect::<Vec<_>>();
                let len = d.iter().map(|v| v * v).sum::<f64>().sqrt();
                if len < 0.3 {
                    break;
                }
                let step = (0.5 / len).min(1.0);
                at = [at[0] + d[0] * step, at[1] + d[1] * step, at[2] + d[2] * step];
                a.step(at, 0.0, 0.0, false);
                a.tick_end();
                thread::sleep(Duration::from_millis(50));
            }
            println!("walked to {at:?}, mob {id} at {:?}", mobs[&id]);
        }
        let near = mobs.iter().map(|(id, p)| (*id, (0..3).map(|i| (p[i] - at[i]).powi(2)).sum::<f64>())).filter(|(_, d)| *d < 9.0).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((target, _)) = near else {
            println!("hit: no mob within 3 blocks of {at:?} ({} in view)", mobs.len());
            return;
        };
        a.attack(target);
        let end = std::time::Instant::now() + Duration::from_secs(2);
        let mut hurt = false;
        while std::time::Instant::now() < end {
            a.tick_end();
            for ev in a.poll() {
                if matches!(ev, FromJava::Hurt(id) if id == target) {
                    hurt = true;
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
        println!("hit {target}: hurt {hurt}");
        assert!(hurt);
    }

    /// Using armour on nothing puts it on.
    #[test]
    #[ignore]
    fn armor_on_use() {
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_armor");
        let mut at = None;
        for _ in 0..80 {
            for ev in a.poll() {
                if let FromJava::Ready { position, .. } = ev {
                    at = Some(position);
                }
            }
            if let Some(p) = at {
                a.step(p, 0.0, 0.0, true);
            }
            a.tick_end();
            thread::sleep(Duration::from_millis(50));
        }
        a.set_creative_slot(6, None);
        a.set_creative_slot(36, Some((1081, 1, 0)));
        a.hold(0);
        thread::sleep(Duration::from_millis(200));
        a.use_item(0, 0.0, 0.0);
        let end = std::time::Instant::now() + Duration::from_secs(2);
        let mut worn = false;
        while std::time::Instant::now() < end {
            a.tick_end();
            for ev in a.poll() {
                if let FromJava::Inventory { slots, .. } = ev {
                    for (slot, item) in slots {
                        if slot == 6 || slot == 36 {
                            println!("slot {slot} = {item:?}");
                        }
                        if slot == 6 && item.is_some_and(|(i, _, _)| i == 1081) {
                            worn = true;
                        }
                    }
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(worn);
    }

    /// A shield raised (use item, held) is seen by another player as an item in use.
    #[test]
    #[ignore]
    fn shield_raised() {
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_shield");
        let b = JavaSession::connect(host, port.parse().unwrap(), "bridge_eyes");
        let (mut at_a, mut at_b, mut id_a) = (None, None, None);
        for _ in 0..80 {
            for ev in a.poll() {
                if let FromJava::Ready { position, entity_id, .. } = ev {
                    at_a = Some(position);
                    id_a = Some(entity_id);
                }
            }
            for ev in b.poll() {
                if let FromJava::Ready { position, .. } = ev {
                    at_b = Some(position);
                }
            }
            if let (Some(p), Some(q)) = (at_a, at_b) {
                a.step(p, 0.0, 0.0, true);
                b.step([p[0] + 2.0, p[1], p[2]], 90.0, 0.0, true);
                let _ = q;
            }
            a.tick_end();
            b.tick_end();
            thread::sleep(Duration::from_millis(50));
        }
        let id_a = id_a.expect("ready");
        a.set_creative_slot(36, Some((1446, 1, 0)));
        a.hold(0);
        thread::sleep(Duration::from_millis(200));
        a.use_item(0, 0.0, 0.0);
        let end = std::time::Instant::now() + Duration::from_secs(3);
        let mut seen = Vec::new();
        while std::time::Instant::now() < end {
            a.tick_end();
            b.tick_end();
            let _ = a.poll();
            for ev in b.poll() {
                if let FromJava::Using { entity_id, using, offhand } = ev {
                    println!("using {entity_id}: {using} offhand {offhand}");
                    if entity_id == id_a {
                        seen.push(using);
                    }
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(seen.contains(&true), "the raised shield was not seen");
        seen.clear();
        a.release_use();
        let end = std::time::Instant::now() + Duration::from_secs(2);
        while std::time::Instant::now() < end {
            a.tick_end();
            b.tick_end();
            let _ = a.poll();
            for ev in b.poll() {
                if let FromJava::Using { entity_id, using, .. } = ev
                    && entity_id == id_a
                {
                    println!("after release: {using}");
                    seen.push(using);
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(seen.contains(&false), "the shield stayed up after the release");
    }

    /// A boat placed and clicked carries the player.
    #[test]
    #[ignore]
    fn boat_ride() {
        const BOAT_ITEM: i32 = 975;
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_boat");
        let (mut at, mut me) = (None, 0);
        for _ in 0..80 {
            for ev in a.poll() {
                if let FromJava::Ready { position, entity_id, .. } = ev {
                    at = Some(position);
                    me = entity_id;
                }
            }
            if let Some(p) = at {
                a.step(p, 0.0, 50.0, true);
            }
            a.tick_end();
            thread::sleep(Duration::from_millis(50));
        }
        a.set_creative_slot(36, Some((BOAT_ITEM, 1, 0)));
        a.hold(0);
        thread::sleep(Duration::from_millis(200));
        eprintln!("USE NOW");
        a.use_item(0, 0.0, 50.0);
        let mut boat = None;
        let mut riding = false;
        let end = std::time::Instant::now() + Duration::from_secs(4);
        while std::time::Instant::now() < end {
            a.tick_end();
            for ev in a.poll() {
                match ev {
                    FromJava::EntityAdded { entity_id, kind, position, .. } if { println!("added {kind} at {position:?}"); true } && [0, 9, 12, 23, 34, 75, 82, 90, 95, 106, 128].contains(&kind) => {
                        println!("boat {entity_id} kind {kind}");
                        if boat.is_none() {
                            boat = Some(entity_id);
                            a.interact(entity_id, [0.0, 0.3, 0.0]);
                        }
                    }
                    FromJava::Passengers { vehicle, passengers } => {
                        println!("ride {vehicle}: {passengers:?} (me {me})");
                        riding |= passengers.contains(&me);
                    }
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(riding);
    }

    /// Prints the abilities the server sends (how often, which flags).
    #[test]
    #[ignore]
    fn abilities_seen() {
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let a = JavaSession::connect(host, port.parse().unwrap(), "bridge_abil");
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(8) {
            for ev in a.poll() {
                if let FromJava::Abilities { flags, .. } = ev {
                    println!("abilities at {:?}: flags {flags:#x}", start.elapsed());
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// A creative slot set by the bridge is still there when the player comes back.
    #[test]
    #[ignore]
    fn creative_slot_sticks() {
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let port: u16 = port.parse().unwrap();
        let wait_inventory = |s: &JavaSession| {
            let end = std::time::Instant::now() + Duration::from_secs(15);
            let mut slots = HashMap::new();
            let mut ready = false;
            while std::time::Instant::now() < end && !(ready && !slots.is_empty()) {
                for ev in s.poll() {
                    match ev {
                        FromJava::Ready { .. } => ready = true,
                        FromJava::Inventory { slots: v, .. } => slots.extend(v),
                        FromJava::Closed(r) => panic!("{r}"),
                        _ => {}
                    }
                }
                thread::sleep(Duration::from_millis(50));
            }
            slots
        };
        let a = JavaSession::connect(host, port, "bridge_inv");
        let before = wait_inventory(&a);
        println!("slot 36 before: {:?}", before.get(&36));
        a.set_creative_slot(36, Some((1, 33, 0)));
        thread::sleep(Duration::from_secs(1));
        drop(a);
        thread::sleep(Duration::from_secs(2));
        let b = JavaSession::connect(host, port, "bridge_inv");
        let after = wait_inventory(&b);
        println!("slot 36 after: {:?}", after.get(&36));
        assert_eq!(after.get(&36), Some(&Some((1, 33, 0))));
        b.set_creative_slot(36, None);
        thread::sleep(Duration::from_millis(500));
    }

    /// Two sessions on a real server: the first sees the second come, move and go.
    #[test]
    #[ignore]
    fn sees_another_player() {
        let server = std::env::var("HORIZON_JAVA_SERVER").expect("HORIZON_JAVA_SERVER=host:port");
        let (host, port) = server.rsplit_once(':').unwrap();
        let port: u16 = port.parse().unwrap();
        let a = JavaSession::connect(host, port, "bridge_a");
        thread::sleep(Duration::from_secs(2));
        let b = JavaSession::connect(host, port, "bridge_b");
        let mut spawn = None;
        let (mut saw, mut moved, mut removed) = (false, false, false);
        let end = std::time::Instant::now() + Duration::from_secs(20);
        let mut step = 0;
        while std::time::Instant::now() < end && !removed {
            for ev in b.poll() {
                if let FromJava::Ready { position, .. } = ev {
                    spawn = Some(position);
                }
            }
            if let Some(p) = spawn {
                step += 1;
                b.step([p[0] + (step as f64 * 0.1).min(3.0), p[1], p[2]], 0.0, 0.0, true);
            }
            if step == 60 {
                spawn = None;
            }
            for ev in a.poll() {
                match ev {
                    FromJava::PlayerAdded { name, .. } => {
                        println!("saw {name}");
                        saw = true;
                    }
                    FromJava::PlayerMoved { position, .. } if saw && !moved => {
                        println!("moved to {position:?}");
                        moved = true;
                    }
                    FromJava::PlayerRemoved { .. } => {
                        println!("removed");
                        removed = true;
                    }
                    FromJava::Closed(r) => panic!("{r}"),
                    _ => {}
                }
            }
            if moved && step > 60 {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(saw && moved);
        drop(b);
        let end = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < end && !removed {
            removed = a.poll().into_iter().any(|e| matches!(e, FromJava::PlayerRemoved { .. }));
            thread::sleep(Duration::from_millis(50));
        }
        println!("removed: {removed}");
        assert!(removed);
    }

    #[test]
    fn every_mapped_biome_has_an_id() {
        assert!(bedrock_biomes().len() > 60);
        assert_eq!(bedrock_biomes().get("minecraft:plains"), Some(&1));
    }
}
