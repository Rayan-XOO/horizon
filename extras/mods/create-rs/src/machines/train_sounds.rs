//! Train sounds: `CarriageSounds` (the rolling loops `train`, `train2`, `train3`, the steam and the manual honk, on the
//! client), the honk (`HonkPacket`, the Train Controls' sprint key, `TrainHUD.tick`) and `ArrivalSoundQueue` (the bells, note
//! blocks and steam whistles a train plays as it comes into a station, on the server). The decisions are
//! `create_kinetics::rules::trains::sounds`; this module reads the carriage anchors, keeps the loops and carries them out.
//!
//! - **The client.** Each carriage's anchor block entity ticks on the client (`parts.rs`'s `block_entity_client_tick`):
//!   [`observe`] reads its pose (the same news the drawing uses), works out the camera's place and motion, runs the rules
//!   and plays what they ask with `ClientHost::play_local_sound`. [`client_tick`] ends the sounds of a train none of
//!   whose anchors tick any more (Create's `onClientRemoval`).
//! - **The honk.** While the player drives (`train_controls.rs`) the sprint key (left control, as a default binding:
//!   a rebound key can't be read) sends `create:train_honk` `[1]` every 5 ticks and `[0]` when let go. The server finds
//!   the train's first steam whistle and tells the players near the train (`HonkNews`: the train, whether the honk starts
//!   or ends, the whistle's size and pitch) from each player's own tick.
//! - **The arrival.** [`server_tick`], once a tick from `trains.rs`: a train that has announced its arrival
//!   (`Navigation.announceArrival`) walks the queues of its carriages' playable blocks two ticks a step, each sounding at its
//!   carriage as the walk reaches it.
//!
//! Known differences from Create, for the README:
//! - A looping sound can't change its pitch or place (`SoundRef` has `fade` and `stop` only). Each loop's volume is faded
//!   to the new value every tick; the loop is stopped and started again when its pitch has moved 0.1, when its place has
//!   drifted 12 blocks (4 for the honk) or when the camera starts or stops riding the carriage (the loops then play at the
//!   listener). The rolling loops carry the distance in their volume as Create's do, so they play with no attenuation of
//!   their own: the left-right placement is where the loop started, not where the carriage is.
//! - The carriage entity does not exist, so its position and motion come from the pose news (`Motion::at`), the bogey
//!   anchors are worked out from the pose and the bogey spacing, the entity id is the carriage's id, and a camera riding any
//!   vehicle next to the carriage counts as riding it.
//! - The honk's whistle is found on the server and sent with the news; `GameEvent.RESONATE_15` and the advancement are not.
//! - The arrival queues are made when needed from the carriage's saved blocks, and a carriage's `offset` is the sum of the
//!   train's `carriage_spacing` before it (Java's is the bogey's place along the station).
//! - Create plays the arrival's sounds with `level.playSound(null, entity, event, NEUTRAL, 5 * volume, pitch)`: the main
//!   event only, on the neutral group, so they do not go through `util::create_sound`.

use std::collections::{BTreeMap, HashMap};
use std::sync::{LazyLock, Mutex, PoisonError};

use create_kinetics::rules::sound_entries;
use create_kinetics::rules::trains::graph::Uuid;
use create_kinetics::rules::trains::railways::Railways;
use create_kinetics::rules::trains::sounds::{self as rules, Arrival, Event, HonkKey, HonkNews, HonkSend, Input, Loop, Queue, TrainSounds};
use crate::compat::{ClientTickPostEvent, Hooks, Host, KeyEvent, NativeScreenKind, NetFromClientEvent, NetFromServerEvent, PlayerTickEvent, Tag};
use crate::util;

use super::train_controls;
use super::train_draw::{self as draw, ANCHOR};
use super::trains::CarriageRt;

/// The honk key's packets (client to server: `[1]` honk, `[0]` let go) and the news (server to client: [`HonkNews`]).
pub const HONK_CHANNEL: &str = "create:train_honk";
/// The vanilla name of the default sprint binding.
const SPRINT_KEY: &str = "key.keyboard.left.control";

struct Sounds;

pub fn hooks() -> Box<dyn Hooks> {
    Box::new(Sounds)
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

// --- the client --------------------------------------------------------------------------------------------------------------------------

/// What the glue keeps of a playing loop.
struct Playing {
    sound: mod_api::SoundRef,
    pitch: f32,
    at: [f64; 3],
    volume: f32,
    relative: bool,
}

/// The loop handles of a train.
#[derive(Default)]
struct Handles {
    esque: Option<Playing>,
    wheel: Option<Playing>,
    seated: Option<Playing>,
    honk: Option<(bool, Playing)>,
}

struct Live {
    sounds: TrainSounds,
    handles: Handles,
    /// Client tick of the last carriage tick or news.
    touched: i64,
    /// Whether the camera rides the carriage that last ticked.
    riding: bool,
}

#[derive(Default)]
struct Client {
    trains: HashMap<u128, Live>,
    /// Client ticks since the module started.
    ticks: i64,
    camera: Option<[f64; 3]>,
    camera_before: Option<[f64; 3]>,
}

static CLIENT: Mutex<Option<Client>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Client) -> R) -> R {
    let mut guard = lock(&CLIENT);
    f(guard.get_or_insert_with(Client::default))
}

/// A carriage anchor's block entity is to tick on the client.
pub(crate) fn listens(id: &str) -> bool {
    id == ANCHOR
}

/// `SoundSource` by the index `sound_entries` uses.
fn source_of(index: usize) -> mod_api::SoundSource {
    use mod_api::SoundSource::*;
    [Master, Music, Records, Weather, Blocks, Hostile, Neutral, Players, Ambient, Voice, Ui].get(index).copied().unwrap_or(Neutral)
}

fn uuid_of(tag: &Tag) -> Option<u128> {
    match tag {
        Tag::IntArray(v) if v.len() == 4 => Some(v.iter().fold(0u128, |acc, part| (acc << 32) | u128::from(*part as u32))),
        _ => None,
    }
}

/// One shot of a Create entry at `at` (`SoundEntry.playAt(level, at, volume, pitch, false)`): every layer, local to this player.
fn play_entry(host: &dyn mod_api::ClientHost, name: &str, volume: f32, pitch: f32, at: [f64; 3]) {
    for play in sound_entries::plays(name, volume, pitch) {
        let sound = mod_api::SoundPlay::at(&play.event, source_of(play.source), at).with_volume(play.volume).with_pitch(play.pitch);
        host.play_local_sound(&sound, 0);
    }
}

fn carry_out(host: &dyn mod_api::ClientHost, event: &Event) {
    match event {
        Event::Steam { volume, pitch, at } => play_entry(host, "steam", *volume, *pitch, *at),
        Event::Vanilla { event, volume, pitch, at } => {
            let sound = mod_api::SoundPlay::at(event, mod_api::SoundSource::Neutral, *at).with_volume(*volume).with_pitch(*pitch);
            host.play_local_sound(&sound, 0);
        }
        Event::HonkEnd { low, volume, pitch, at } => {
            play_entry(host, if *low { "whistle_train_manual_low_end" } else { "whistle_train_manual_end" }, *volume, *pitch, *at)
        }
    }
}

/// A loop's volume below this is silence: it isn't played.
const SILENT: f32 = 0.0005;
/// A loop's volume above this starts it.
const AUDIBLE: f32 = 0.001;
/// How far the pitch may move before the loop is started again.
const PITCH_STEP: f32 = 0.1;

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// Brings one loop to what the rules say: started, faded to its volume, restarted when it must, or stopped.
#[allow(clippy::too_many_arguments)]
fn sync_loop(
    host: &dyn mod_api::ClientHost,
    slot: &mut Option<Playing>,
    event: &str,
    target: Option<Loop>,
    relative: bool,
    attenuated: bool,
    drift: f64,
    camera: [f64; 3],
) {
    let Some(target) = target.filter(|t| t.volume >= if slot.is_some() { SILENT } else { AUDIBLE }) else {
        if let Some(old) = slot.take() {
            old.sound.stop(host);
        }
        return;
    };
    if let Some(old) = slot.as_ref() {
        let moved = !relative && distance(old.at, target.at) > drift;
        if old.relative != relative || (old.pitch - target.pitch).abs() >= PITCH_STEP || moved {
            if let Some(old) = slot.take() {
                old.sound.stop(host);
            }
        }
    }
    match slot {
        Some(playing) => {
            if (playing.volume - target.volume).abs() > 0.02 * playing.volume + 0.0002 {
                playing.sound.fade(host, target.volume, 1);
                playing.volume = target.volume;
            }
        }
        None => {
            let at = if relative { camera } else { target.at };
            let mut play = mod_api::SoundPlay::at(event, mod_api::SoundSource::Neutral, at)
                .with_volume(target.volume)
                .with_pitch(target.pitch)
                .looping(0);
            if !attenuated {
                play.attenuation = mod_api::SoundAttenuation::None;
            }
            play.relative = relative;
            if let Some(sound) = host.play_local_sound(&play, 0) {
                *slot = Some(Playing { sound, pitch: target.pitch, at, volume: target.volume, relative });
            }
        }
    }
}

/// Every loop of a train to what its rules say now.
fn sync_train(host: &dyn mod_api::ClientHost, live: &mut Live, now: i64, camera: [f64; 3]) {
    let loops = live.sounds.loops(now);
    let riding = live.riding;
    let (esque, wheel, seated) = match loops {
        Some((a, b, c)) => (Some(a), Some(b), Some(c)),
        None => (None, None, None),
    };
    let handles = &mut live.handles;
    sync_loop(host, &mut handles.esque, "create:train", esque, riding, false, DRIFT, camera);
    sync_loop(host, &mut handles.wheel, "create:train2", wheel, riding, false, DRIFT, camera);
    sync_loop(host, &mut handles.seated, "create:train3", seated, riding, false, DRIFT, camera);
    // The honk: one loop of the whistle's own sample.
    let honk = live.sounds.honk_loop;
    if let Some((low, _)) = handles.honk.as_ref() {
        if honk.is_none_or(|h| h.low != *low) {
            if let Some((_, old)) = handles.honk.take() {
                old.sound.stop(host);
            }
        }
    }
    if let Some(honk) = honk {
        let mut slot = handles.honk.take().map(|(_, p)| p);
        let event = if honk.low { "create:whistle_train_manual_low" } else { "create:whistle_train_manual" };
        sync_loop(host, &mut slot, event, Some(honk.sound), riding, true, HONK_DRIFT, camera);
        handles.honk = slot.map(|p| (honk.low, p));
    }
}

/// Blocks a rolling loop may drift from where the carriage is before it is started again.
const DRIFT: f64 = 12.0;
/// The same for the honk, which is only a second long and attenuates with distance.
const HONK_DRIFT: f64 = 4.0;
/// Blocks from a carriage within which a camera riding some vehicle counts as riding the carriage.
const SEAT_REACH: f64 = 6.0;

fn stop_all(host: &dyn mod_api::ClientHost, live: &mut Live) {
    let h = &mut live.handles;
    for slot in [&mut h.esque, &mut h.wheel, &mut h.seated] {
        if let Some(old) = slot.take() {
            old.sound.stop(host);
        }
    }
    if let Some((_, old)) = h.honk.take() {
        old.sound.stop(host);
    }
}

/// A carriage anchor's client tick: `CarriageSounds.tick` for its carriage.
pub(crate) fn observe(host: &dyn mod_api::ClientHost, event: &mod_api::BlockEntityClientTickEvent<'_>) {
    let entity = event.entity;
    if entity.id() != ANCHOR {
        return;
    }
    let nbt = &entity.nbt;
    let Some(train) = util::get(nbt, draw::TRAIN).and_then(uuid_of) else { return };
    let Some((motion, _)) = draw::latest(event.pos, nbt) else { return };
    let dimension = host.dimension();
    let Some(game_time) = host.level(dimension).and_then(|level| level.game_time(host)) else { return };
    let Some(camera_entity) = host.camera_entity() else { return };
    let Some(feet) = camera_entity.position(host) else { return };
    let riding_something = camera_entity.vehicle(host).is_some();

    let t = game_time as f64;
    let (now_pose, before_pose) = (motion.at(t), motion.at(t - 1.0));
    let spacing = f64::from(util::int(nbt, "Spacing"));
    let (leading, trailing) = rules::bogey_anchors(now_pose.position, now_pose.yaw, now_pose.pitch, spacing);
    let eye = [feet[0], feet[1] + 1.62, feet[2]];
    let seated = riding_something && distance(feet, now_pose.position) <= spacing / 2.0 + SEAT_REACH;

    let events = with(|client| {
        let before = client.camera_before.unwrap_or(eye);
        let camera_motion = [eye[0] - before[0], eye[1] - before[1], eye[2] - before[2]];
        let input = Input {
            index: util::int(nbt, draw::INDEX),
            id: util::int(nbt, draw::CARRIAGE),
            camera: eye,
            camera_motion,
            seated,
            motion: [0, 1, 2].map(|i| now_pose.position[i] - before_pose.position[i]),
            leading,
            trailing,
            stalled: false,
        };
        let now = client.ticks;
        let live = client.trains.entry(train).or_insert_with(|| Live { sounds: TrainSounds::default(), handles: Handles::default(), touched: now, riding: false });
        live.touched = now;
        live.riding = seated;
        let events = live.sounds.tick(now, &input);
        sync_train(host, live, now, eye);
        events
    });
    for event in &events {
        carry_out(host, event);
    }
}

/// Once a client tick: the camera's motion, and the sounds of trains whose carriages stopped ticking end.
pub(crate) fn client_tick(host: &dyn mod_api::ClientHost) {
    let camera = host.camera_entity().and_then(|entity| entity.position(host)).map(|p| [p[0], p[1] + 1.62, p[2]]);
    let gone: Vec<Live> = with(|client| {
        client.ticks += 1;
        client.camera_before = client.camera;
        client.camera = camera;
        let now = client.ticks;
        let stale: Vec<u128> = client
            .trains
            .iter()
            .filter(|(_, live)| camera.is_none() || now - live.touched > rules::IDLE_TICKS)
            .map(|(id, _)| *id)
            .collect();
        stale.into_iter().filter_map(|id| client.trains.remove(&id)).collect()
    });
    for mut live in gone {
        stop_all(host, &mut live);
    }
}

/// The server's news of a honk (`HonkPacket.Clientbound.handle`).
fn receive_news(news: HonkNews) {
    with(|client| {
        let now = client.ticks;
        let live = client.trains.entry(news.train).or_insert_with(|| Live { sounds: TrainSounds::default(), handles: Handles::default(), touched: now, riding: false });
        live.touched = now;
        live.sounds.honk.receive(news.is_honk, news.whistle);
    });
}

// --- the honk key (the client) -----------------------------------------------------------------------------------------------------------

struct Key {
    down: bool,
    honk: HonkKey,
}

static KEY: Mutex<Key> = Mutex::new(Key { down: false, honk: HonkKey::new() });

fn playing(host: &dyn Host) -> bool {
    host.client_state().is_some_and(|client| client.screen == NativeScreenKind::Playing)
}

// --- the server ------------------------------------------------------------------------------------------------------------------------------

/// A honk key packet waiting for the next tick: the player, pressed or let go, the game time.
static REQUESTS: Mutex<Vec<(u128, bool, i64)>> = Mutex::new(Vec::new());

/// Honk news to be sent: a number that grows, the dimension, where the train is, the game time and the bytes.
struct News {
    seq: u64,
    dimension: String,
    position: [f64; 3],
    time: i64,
    bytes: Vec<u8>,
}

static NEWS: LazyLock<Mutex<Vec<News>>> = LazyLock::new(Mutex::default);
/// The last news number each player has had.
static SENT: LazyLock<Mutex<HashMap<u128, u64>>> = LazyLock::new(Mutex::default);
static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
/// Each train's arrival walk.
static ARRIVALS: LazyLock<Mutex<HashMap<Uuid, Arrival>>> = LazyLock::new(Mutex::default);

/// Ticks a honk request waits for its player to be found driving.
const REQUEST_LIFE: i64 = 40;
/// News older than this (ticks) is dropped.
const NEWS_LIFE: i64 = 100;
/// How far (blocks) from the train a player is sent the news: nothing is heard further than this.
const NEWS_RANGE: f64 = 160.0;
/// `5 * volume`, the arrival's sounds' own volume (`playSimple`).
const ARRIVAL_VOLUME: f32 = 5.0;
/// `SoundSource.NEUTRAL`.
const NEUTRAL: usize = 6;

/// A carriage's playable blocks as `ArrivalSoundQueue` has them: each keyed by its local coordinate along the assembly
/// direction, in the direction's sign.
fn queue_of(rt: &CarriageRt, offset: i32) -> Queue {
    let step = rt.direction.normal();
    let mut sources = Vec::new();
    for block in &rt.structure.blocks {
        let pitch = block.data.as_ref().map_or(0, |data| util::int(data, "Pitch"));
        let property = |key: &str| block.state.props.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
        if let Some(playable) = rules::playable_of(&block.state.name, &property, pitch) {
            let key = (0..3).map(|i| block.local[i] * step[i]).sum();
            sources.push((key, playable));
        }
    }
    Queue { offset, sources }
}

/// The queues of a train's carriages, front to back.
fn queues_of(train: &create_kinetics::rules::trains::train::Train, carriages: &BTreeMap<(Uuid, i32), CarriageRt>) -> Vec<Queue> {
    let mut offset = 0;
    let mut out = Vec::new();
    for (i, carriage) in train.carriages.iter().enumerate() {
        out.push(carriages.get(&(train.id, carriage.id)).map_or_else(Queue::default, |rt| queue_of(rt, offset)));
        offset += train.carriage_spacing.get(i).copied().unwrap_or(0);
    }
    out
}

fn position_of(train: &create_kinetics::rules::trains::train::Train, carriages: &BTreeMap<(Uuid, i32), CarriageRt>, index: usize) -> Option<[f64; 3]> {
    let carriage = train.carriages.get(index)?;
    carriages.get(&(train.id, carriage.id))?.last_pose.map(|p| p.position)
}

/// The server, once a tick (`trains.rs`): the honk requests of the players driving, and the arrival walks.
pub(super) fn server_tick(
    host: &mut dyn Host,
    carriages: &BTreeMap<(Uuid, i32), CarriageRt>,
    rails: &mut Railways,
    drivers: &HashMap<u128, Uuid>,
    now: i64,
) {
    // The honk.
    let requests: Vec<(u128, bool, i64)> = {
        let mut waiting = lock(&REQUESTS);
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut *waiting)
            .into_iter()
            .filter(|(_, _, at)| now - *at < REQUEST_LIFE)
            .partition(|(player, _, _)| drivers.contains_key(player));
        *waiting = rest;
        mine
    };
    for (player, is_honk, _) in requests {
        let Some(train) = drivers.get(&player).and_then(|id| rails.trains.get(id)) else { continue };
        // `determineHonk`: a train with no whistle has no honk (the client doesn't send one).
        let Some(whistle) = rules::determine_honk(&queues_of(train, carriages)) else { continue };
        let Some(position) = position_of(train, carriages, 0) else { continue };
        let bytes = HonkNews { train: train.id, is_honk, whistle: Some(whistle) }.encode();
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        lock(&NEWS).push(News { seq, dimension: host.dimension().to_owned(), position, time: now, bytes });
    }
    lock(&NEWS).retain(|news| now - news.time <= NEWS_LIFE);

    // The arrival.
    let mut arrivals = lock(&ARRIVALS);
    arrivals.retain(|id, _| rails.trains.contains_key(id));
    for (id, train) in rails.trains.iter_mut() {
        let count = train.carriages.len();
        let state = arrivals.entry(*id).or_default();
        if !state.playing && !train.navigation.announce_arrival {
            continue;
        }
        let front = rules::front_carriage(count, train.speed);
        if state.announce(train.navigation.announce_arrival, train.navigation.distance_to_destination, front, count, train.speed) {
            train.navigation.announce_arrival = false;
        }
        if !state.playing {
            continue;
        }
        let queues = queues_of(train, carriages);
        for (index, playable) in state.tick(&queues, now) {
            let Some((event, volume, pitch)) = rules::sound_of(playable) else { continue };
            let Some(at) = position_of(train, carriages, index) else { continue };
            host.play_sound(&event, at, NEUTRAL, ARRIVAL_VOLUME * volume, pitch);
        }
    }
}

impl Hooks for Sounds {
    // ---- the client ---------------------------------------------------------------------------------------------

    fn key(&self, host: &mut dyn Host, event: &mut KeyEvent<'_>) {
        if host.window() && event.key == SPRINT_KEY {
            lock(&KEY).down = event.pressed;
        }
    }

    /// `TrainHUD.tick`'s honk: while driving, the sprint key honks.
    fn client_tick_post(&self, host: &mut dyn Host, _: &mut ClientTickPostEvent) {
        if !host.window() {
            return;
        }
        let live = playing(&*host);
        let driving = train_controls::controlling();
        let send = {
            let mut key = lock(&KEY);
            if !driving {
                key.honk = HonkKey::new();
                return;
            }
            let down = key.down && live;
            key.honk.tick(down)
        };
        match send {
            HonkSend::Press => {
                let _ = host.net_send_to_server(HONK_CHANNEL, &[1]);
            }
            HonkSend::Release => {
                let _ = host.net_send_to_server(HONK_CHANNEL, &[0]);
            }
            HonkSend::Nothing => {}
        }
    }

    /// The server's news of a honk.
    fn net_from_server(&self, _: &mut dyn Host, event: &mut NetFromServerEvent<'_>) {
        if event.channel != HONK_CHANNEL {
            return;
        }
        if let Some(news) = HonkNews::decode(event.data) {
            receive_news(news);
        }
    }

    // ---- the server ---------------------------------------------------------------------------------------------

    /// A player's honk key: kept for the trains' next tick.
    fn net_from_client(&self, host: &mut dyn Host, event: &mut NetFromClientEvent<'_>) {
        if event.channel != HONK_CHANNEL {
            return;
        }
        let [pressed] = event.data else { return };
        let now = util::game_time(&*host);
        let mut waiting = lock(&REQUESTS);
        if waiting.len() < 64 {
            waiting.push((event.player, *pressed != 0, now));
        }
    }

    /// The honk news near a player, sent from their own tick (`server_players` can be empty in single player).
    fn player_tick(&self, host: &mut dyn Host, _: &mut PlayerTickEvent) {
        let Some(player) = host.acting_player() else { return };
        let dimension = host.dimension();
        let mut out = Vec::new();
        {
            let news = lock(&NEWS);
            if news.is_empty() {
                return;
            }
            let mut sent = lock(&SENT);
            let seen = sent.entry(player.uuid).or_insert(0);
            let had = *seen;
            for item in news.iter().filter(|n| n.seq > had) {
                *seen = (*seen).max(item.seq);
                if item.dimension == dimension && distance(item.position, player.position) <= NEWS_RANGE {
                    out.push(item.bytes.clone());
                }
            }
        }
        for bytes in out {
            let _ = host.net_send_to_player(player.uuid, HONK_CHANNEL, &bytes);
        }
    }
}
