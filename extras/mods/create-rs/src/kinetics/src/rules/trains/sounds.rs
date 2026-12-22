//! What a train sounds like: `CarriageSounds` (the rolling loops, steam and the manual honk, the client half),
//! `ArrivalSoundQueue` (the bells, note blocks and steam whistles a train plays as it comes into a station, the server
//! half) and the honk (`HonkPacket`, `Train.determineHonk`). No game types; the glue is `machines/train_sounds.rs`.
//!
//! # The client (`CarriageSounds.tick`)
//!
//! Every carriage ticks once a client tick with where its two bogeys are, where the camera is and how fast both move.
//! It works out three smoothed factors (speed, distance, approach: `LerpedFloat.chase` with `Chaser.exp`) and a
//! volume from them. One carriage per train owns the loops (the first one whose entity is there: `main`); every
//! carriage hands it the volume and place it would play at, the loudest wins (`submitSharedSoundVolume`) and the
//! main carriage's three loops (`train`, `train2`, `train3`) follow. The leading carriage also puffs steam
//! (`steam`), and a train that has just stopped lets its steam go (`accumulatedSteamRelease`).
//!
//! # The honk
//!
//! `honkTicks` counts down on the main carriage; while it runs a `whistle_train_manual(_low)` loop plays, fading in and
//! out, with an end sound at 19 and at 5 ticks left. `honkTicks` is set by the server's news (`HonkPacket.Clientbound`).
//!
//! # The arrival sounds (`ArrivalSoundQueue`)
//!
//! A carriage's blocks that can be played (a bell, a note block, a steam whistle) are put in a queue keyed by their place
//! along the train; when a train announces its arrival the queue is walked, two ticks a step, front to back (back to front
//! when reversing), and each block sounds as the walk reaches it.
//!
//! Differences from Java, for the README (everything else follows it): the locations of a carriage's bogeys are worked out
//! from its pose and the bogey spacing (Java reads `leadingAnchor()` and `trailingAnchor()`); `isStalled` is not known
//! to the client (a stalled carriage counts as moving, so a stalled train doesn't ring its steam release); the whistle a
//! honk uses is found by the server and sent in the news (the client's structure has no block entity data);
//! `GameEvent.RESONATE_15` is not sent.

use std::collections::BTreeMap;

use super::vec::Vec3;

// --- maths ------------------------------------------------------------------------------------------------------------------------------

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn len(a: Vec3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `Vec3.normalize`: a vector shorter than 1e-5 is the zero vector.
fn normalize(a: Vec3) -> Vec3 {
    let l = len(a);
    if l < 1.0e-5 { [0.0; 3] } else { [a[0] / l, a[1] / l, a[2] / l] }
}

/// `Mth.clampedLerp(a, b, t)`.
pub fn clamped_lerp(a: f32, b: f32, t: f64) -> f32 {
    if t < 0.0 {
        a
    } else if t > 1.0 {
        b
    } else {
        a + (b - a) * t as f32
    }
}

/// `LerpedFloat.linear()` chasing with `Chaser.exp(max)`: each tick moves `speed` of the way to the target, by at most
/// `max`, and lands on it when within 1 / 4096.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lerped {
    value: f32,
    target: f32,
    speed: f32,
    max: f32,
}

impl Lerped {
    pub fn new() -> Lerped {
        Lerped { value: 0.0, target: 0.0, speed: 0.0, max: f32::MAX }
    }

    /// `chase(target, speed, Chaser.exp(max))` (`Chaser.EXP` is a `max` of `f32::MAX`).
    pub fn chase(&mut self, target: f32, speed: f32, max: f32) {
        self.target = target;
        self.speed = speed;
        self.max = max;
    }

    /// `tickChaser`.
    pub fn tick(&mut self) {
        let diff = self.target - self.value;
        if diff.abs() < 1.0 / 4096.0 {
            self.value = self.target;
        } else {
            self.value += (diff * self.speed).clamp(-self.max, self.max);
        }
    }

    pub fn value(&self) -> f32 {
        self.value
    }
}

// --- the client: loops and events -------------------------------------------------------------------------------------------------------

/// A `LoopingSound`: where it plays and how loud and how high. Java starts each at 0.0001 and pitch 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    pub volume: f32,
    pub pitch: f32,
    pub at: Vec3,
}

impl Default for Loop {
    fn default() -> Loop {
        Loop { volume: 0.0001, pitch: 1.0, at: [0.0; 3] }
    }
}

/// A one-shot sound a carriage's tick asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// `AllSoundEvents.STEAM.playAt`.
    Steam { volume: f32, pitch: f32, at: Vec3 },
    /// `level.playLocalSound(.., SoundSource.NEUTRAL, ..)` of a vanilla event.
    Vanilla { event: &'static str, volume: f32, pitch: f32, at: Vec3 },
    /// `WHISTLE_TRAIN_MANUAL_END` or `_LOW_END` `.playAt`.
    HonkEnd { low: bool, volume: f32, pitch: f32, at: Vec3 },
}

/// What a carriage's tick is told.
#[derive(Clone, Copy, Debug)]
pub struct Input {
    /// The carriage's place in its train (`carriageIndex`).
    pub index: i32,
    /// A number that tells carriages apart (`entity.getId()`).
    pub id: i32,
    /// `camEntity.getEyePosition()`.
    pub camera: Vec3,
    /// `camEntity.getDeltaMovement()`.
    pub camera_motion: Vec3,
    /// `camEntity.getVehicle() instanceof CarriageContraptionEntity`.
    pub seated: bool,
    /// `entity.position() - entity.getPrevPositionVec()`.
    pub motion: Vec3,
    pub leading: Vec3,
    pub trailing: Vec3,
    pub stalled: bool,
}

/// One carriage's `CarriageSounds`.
#[derive(Clone, Debug)]
pub struct CarriageSounds {
    distance: Lerped,
    speed: Lerped,
    approach: Lerped,
    seat: Lerped,
    arrived: bool,
    tick: i32,
    prev_shared_tick: i32,
    pub esque: Loop,
    pub wheel: Loop,
    pub seated: Loop,
}

impl Default for CarriageSounds {
    fn default() -> CarriageSounds {
        CarriageSounds {
            distance: Lerped::new(),
            speed: Lerped::new(),
            approach: Lerped::new(),
            seat: Lerped::new(),
            arrived: true,
            tick: 0,
            prev_shared_tick: 0,
            esque: Loop::default(),
            wheel: Loop::default(),
            seated: Loop::default(),
        }
    }
}

impl CarriageSounds {
    /// `finalizeSharedVolume`.
    fn finalize(&mut self, volume: f32) {
        let crossfade = self.seat.value();
        self.esque.volume = (1.0 - crossfade * 0.65) * volume / 2.0;
        let volume = volume.min(((self.speed.value() - 0.25) / 4.0 + 0.01).max(0.0));
        self.seated.volume = volume * crossfade;
        self.wheel.volume = volume * (1.0 - crossfade) * 1.5;
    }

    /// `submitSharedSoundVolume`: this is the main carriage and another (or itself) offers a volume at a place.
    fn submit(&mut self, at: Vec3, volume: f32) {
        let mut approach = true;
        if self.tick != self.prev_shared_tick {
            self.prev_shared_tick = self.tick;
            approach = false;
        } else if self.wheel.volume > volume {
            return;
        }
        let current = self.esque.at;
        let new = if approach {
            let step = sub(at, current);
            add(current, [step[0] * 0.125, step[1] * 0.125, step[2] * 0.125])
        } else {
            at
        };
        self.esque.at = new;
        self.wheel.at = new;
        self.seated.at = new;
        self.finalize(volume);
    }
}

/// The honk of a train (`honkTicks`, `lowHonk`, `honkPitch`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Honk {
    pub ticks: i32,
    /// `lowHonk`: `None` until a whistle is known, then whether it is a large one.
    pub low: Option<bool>,
    pub pitch: i32,
}

impl Honk {
    /// `HonkPacket.Clientbound.handle`, with the whistle the server found (`Train.determineHonk` caches the first answer).
    pub fn receive(&mut self, is_honk: bool, whistle: Option<(bool, i32)>) {
        if self.low.is_none() {
            if let Some((low, pitch)) = whistle {
                self.low = Some(low);
                self.pitch = pitch;
            }
        }
        self.ticks = if is_honk {
            if self.ticks == 0 { 20 } else { 13 }
        } else if self.ticks > 5 {
            6
        } else {
            0
        };
    }
}

/// The loop of a honk in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HonkLoop {
    pub low: bool,
    pub sound: Loop,
}

/// A train's sounds on a client: its carriages' `CarriageSounds` and what they share.
#[derive(Clone, Debug, Default)]
pub struct TrainSounds {
    carriages: BTreeMap<i32, CarriageSounds>,
    /// Client tick each carriage last ticked.
    seen: BTreeMap<i32, i64>,
    /// `Train.accumulatedSteamRelease`.
    pub steam_release: f32,
    pub honk: Honk,
    pub honk_loop: Option<HonkLoop>,
}

/// Client ticks a carriage may miss and still count as there.
pub const PRESENT_TICKS: i64 = 3;
/// Client ticks without any carriage tick after which a train's sounds are dropped.
pub const IDLE_TICKS: i64 = 10;

impl TrainSounds {
    /// The carriage that owns the loops: the first one whose entity is there.
    fn main(&self, now: i64) -> Option<i32> {
        self.seen.iter().find(|(_, at)| now - **at <= PRESENT_TICKS).map(|(index, _)| *index)
    }

    /// The main carriage's loops (`esque`, `wheel`, `seated`), if there is a main carriage.
    pub fn loops(&self, now: i64) -> Option<(Loop, Loop, Loop)> {
        let main = self.carriages.get(&self.main(now)?)?;
        Some((main.esque, main.wheel, main.seated))
    }

    /// No carriage has ticked for a while: its entities are gone (`onClientRemoval` stops the sounds).
    pub fn is_idle(&self, now: i64) -> bool {
        self.seen.values().all(|at| now - *at > IDLE_TICKS)
    }

    /// `CarriageSounds.tick` for one carriage, at client tick `now`.
    pub fn tick(&mut self, now: i64, i: &Input) -> Vec<Event> {
        let mut events = Vec::new();
        self.seen.insert(i.index, now);
        let mut me = self.carriages.remove(&i.index).unwrap_or_default();
        me.tick += 1;

        let combined = sub(i.motion, i.camera_motion);
        let motion_len = len(i.motion);

        if me.arrived && motion_len > 0.01_f32 as f64 {
            me.arrived = false;
        }
        if me.arrived && i.index == 0 {
            self.steam_release /= 2.0;
        }
        me.arrived |= i.stalled;
        if i.index == 0 {
            let gain = 0.5_f32.min((motion_len / 10.0).abs() as f32);
            self.steam_release = (self.steam_release + gain).min(10.0);
        }

        let to_first = sub(i.leading, i.camera);
        let to_second = sub(i.trailing, i.camera);
        let (distance1, distance2) = (len(to_first), len(to_second));
        let to_carriage = if distance1 > distance2 { to_second } else { to_first };
        let distance = distance1.min(distance2);
        let at = add(i.camera, to_carriage);
        let dot = dot(normalize(to_carriage), normalize(combined));

        me.speed.chase(motion_len as f32, 0.25, 0.05);
        me.distance.chase(clamped_lerp(100.0, 0.0, (distance - 3.0) / 64.0), 0.25, 50.0);
        me.approach.chase(clamped_lerp(50.0, 200.0, 0.5 * (dot + 1.0)), 0.25, 10.0);
        me.seat.chase(if i.seated { 1.0 } else { 0.0 }, 0.1, f32::MAX);
        me.speed.tick();
        me.distance.tick();
        me.approach.tick();
        me.seat.tick();

        let mut volume = (me.speed.value()).min(me.distance.value() / 100.0).min(me.approach.value() / 300.0 + 0.0125);

        if i.index == 0 {
            let v = volume * (1.0 - me.seat.value() * 0.35) * 0.75;
            if (3 + me.tick) % 4 == 0 {
                let gain = if (me.tick + 7) % 8 == 0 { 0.75 } else { 0.45 };
                events.push(Event::Steam { volume: v * gain, pitch: 1.17, at });
            }
            if me.tick % 16 == 0 {
                events.push(Event::Steam { volume: v * 1.5, pitch: 0.8, at });
            }
        }

        if !me.arrived && me.speed.value() < 0.002 && self.steam_release > 1.0 {
            me.arrived = true;
            let release = self.steam_release / 10.0;
            events.push(Event::Vanilla { event: "minecraft:block.lava.extinguish", volume: 0.25 * release, pitch: 0.78, at });
            events.push(Event::Vanilla { event: "minecraft:block.wooden_trapdoor.close", volume: 0.2 * release, pitch: 1.5, at });
            events.push(Event::Steam { volume: 0.75 * release, pitch: 0.5, at });
        }

        let pitch_modifier = ((i.id.wrapping_mul(10)) % 13) as f32 / 36.0;
        volume = volume.min(me.distance.value() / 800.0);
        let pitch = (me.speed.value() * 2.0 + 0.25).clamp(0.75, 1.95) - pitch_modifier;
        me.esque.pitch = pitch * 1.5;
        volume = volume.min(me.distance.value() / 1000.0);

        // The carriage that owns the loops takes the volume; a carriage that isn't it goes quiet.
        let main = self.main(now).unwrap_or(i.index);
        if main != i.index {
            if let Some(owner) = self.carriages.get_mut(&main) {
                owner.submit(at, volume);
            }
            me.finalize(0.0);
            self.carriages.insert(i.index, me);
            return events;
        }
        me.submit(at, volume);
        self.carriages.insert(i.index, me);

        // The honk.
        if self.honk.ticks == 0 {
            self.honk_loop = None;
            return events;
        }
        self.honk.ticks -= 1;
        let Some(low) = self.honk.low else { return events };
        let pitch = 2.0_f32.powf(self.honk.pitch as f32 / 12.0);
        let ticks = self.honk.ticks;
        if ticks == 5 {
            events.push(Event::HonkEnd { low, volume: 1.0, pitch, at });
        }
        if ticks == 19 {
            events.push(Event::HonkEnd { low, volume: 0.5, pitch, at });
        }
        let fade_out = ((3 - ticks) as f32 / 3.0).clamp(0.0, 1.0);
        let fade_in = ((ticks - 17) as f32 / 3.0).clamp(0.0, 1.0);
        self.honk_loop = Some(HonkLoop { low, sound: Loop { volume: 1.0 - fade_out - fade_in, pitch, at } });
        events
    }
}

// --- the honk's news -------------------------------------------------------------------------------------------------------------------------

/// The news of a honk for the clients (`HonkPacket.Clientbound` and the whistle `determineHonk` finds): the train, whether
/// it starts (`isHonk`) or ends, and the whistle: `(large, pitch)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HonkNews {
    pub train: u128,
    pub is_honk: bool,
    pub whistle: Option<(bool, i32)>,
}

impl HonkNews {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = self.train.to_be_bytes().to_vec();
        out.push(u8::from(self.is_honk));
        match self.whistle {
            Some((low, pitch)) => {
                out.push(1 + u8::from(low));
                out.extend(pitch.to_be_bytes());
            }
            None => out.push(0),
        }
        out
    }

    pub fn decode(data: &[u8]) -> Option<HonkNews> {
        let train = u128::from_be_bytes(data.get(..16)?.try_into().ok()?);
        let is_honk = *data.get(16)? != 0;
        let whistle = match *data.get(17)? {
            0 => None,
            kind => Some((kind == 2, i32::from_be_bytes(data.get(18..22)?.try_into().ok()?))),
        };
        Some(HonkNews { train, is_honk, whistle })
    }
}

/// `TrainHUD.tick`'s honk key: the cooldown between packets while the key is held and whether to send the release.
#[derive(Clone, Copy, Debug, Default)]
pub struct HonkKey {
    cooldown: i32,
    used: bool,
}

/// What a client tick of the honk key sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HonkSend {
    Nothing,
    Press,
    Release,
}

impl HonkKey {
    pub const fn new() -> HonkKey {
        HonkKey { cooldown: 0, used: false }
    }

    /// `isSprintKeyPressed && honkPacketCooldown-- <= 0` sends a honk and waits 5 ticks; letting go after a honk sends the end.
    pub fn tick(&mut self, pressed: bool) -> HonkSend {
        if pressed {
            let due = self.cooldown <= 0;
            self.cooldown -= 1;
            if due {
                self.cooldown = 5;
                self.used = true;
                return HonkSend::Press;
            }
            return HonkSend::Nothing;
        }
        if self.used {
            self.cooldown = 0;
            self.used = false;
            return HonkSend::Release;
        }
        HonkSend::Nothing
    }
}

// --- whistles and the arrival queue (the server) ------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhistleSize {
    Small,
    Medium,
    Large,
}

impl WhistleSize {
    pub fn from_name(name: &str) -> Option<WhistleSize> {
        match name {
            "small" => Some(WhistleSize::Small),
            "medium" => Some(WhistleSize::Medium),
            "large" => Some(WhistleSize::Large),
            _ => None,
        }
    }

    /// `(size == SMALL ? 12 : 0) - pitch`: the semitones above the sample.
    pub fn semitones(self, pitch: i32) -> i32 {
        (if self == WhistleSize::Small { 12 } else { 0 }) - pitch
    }
}

/// A block of a carriage that sounds when the train arrives (`ArrivalSoundQueue.isPlayable`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Playable {
    Bell { haunted: bool },
    Note { instrument: String, note: i32 },
    Whistle { size: WhistleSize, pitch: i32 },
}

/// The playable a block is, from its name, a state property reader and (for a whistle) its saved `Pitch`.
pub fn playable_of(name: &str, property: &dyn Fn(&str) -> Option<String>, pitch: i32) -> Option<Playable> {
    match name {
        "minecraft:bell" | "create:peculiar_bell" => Some(Playable::Bell { haunted: false }),
        "create:haunted_bell" => Some(Playable::Bell { haunted: true }),
        "minecraft:note_block" => Some(Playable::Note {
            instrument: property("instrument")?,
            note: property("note")?.parse().ok()?,
        }),
        "create:steam_whistle" => Some(Playable::Whistle { size: WhistleSize::from_name(&property("size")?)?, pitch }),
        _ => None,
    }
}

/// The event a vanilla note block instrument plays (`NoteBlockInstrument.getSoundEvent`); none for a custom head.
pub fn instrument_event(instrument: &str) -> Option<String> {
    Some(match instrument {
        "harp" | "basedrum" | "snare" | "hat" | "bass" | "flute" | "bell" | "guitar" | "chime" | "xylophone" | "iron_xylophone"
        | "cow_bell" | "didgeridoo" | "bit" | "banjo" | "pling" => format!("minecraft:block.note_block.{instrument}"),
        "zombie" | "skeleton" | "creeper" | "wither_skeleton" | "piglin" => format!("minecraft:block.note_block.imitate.{instrument}"),
        "dragon" => "minecraft:block.note_block.imitate.ender_dragon".to_owned(),
        _ => return None,
    })
}

/// `ArrivalSoundQueue.play`: the event, volume and pitch of a playable (the caller plays it `5 * volume` loud on the
/// neutral group at the carriage, as `playSimple` does).
pub fn sound_of(playable: &Playable) -> Option<(String, f32, f32)> {
    Some(match playable {
        Playable::Bell { haunted: true } => ("create:haunted_bell_use".to_owned(), 1.0, 1.0),
        Playable::Bell { haunted: false } => ("minecraft:block.bell.use".to_owned(), 1.0, 1.0),
        Playable::Note { instrument, note } => {
            (instrument_event(instrument)?, 1.0, 2.0_f32.powf((*note - 12) as f32 / 12.0))
        }
        Playable::Whistle { size, pitch } => {
            let event = if *size == WhistleSize::Large { "create:whistle_train_low" } else { "create:whistle_train" };
            (event.to_owned(), 1.0, 2.0_f32.powf(size.semitones(*pitch) as f32 / 12.0))
        }
    })
}

/// One carriage's `ArrivalSoundQueue`: where it sits along the train and its playable blocks with their keys
/// (the block's coordinate along the assembly direction, times the direction's sign).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Queue {
    pub offset: i32,
    pub sources: Vec<(i32, Playable)>,
}

impl Queue {
    fn min(&self) -> Option<i32> {
        self.sources.iter().map(|(t, _)| *t).min()
    }

    fn max(&self) -> Option<i32> {
        self.sources.iter().map(|(t, _)| *t).max()
    }

    /// `firstTick`.
    pub fn first_tick(&self) -> Option<i32> {
        self.min().map(|m| m + self.offset)
    }

    /// `lastTick`.
    pub fn last_tick(&self) -> Option<i32> {
        self.max().map(|m| m + self.offset)
    }

    /// `ArrivalSoundQueue.tick`: the playables due at `tick`, and whether the walk goes on.
    pub fn tick(&self, tick: i32, backwards: bool) -> (Vec<&Playable>, bool) {
        let tick = tick - self.offset;
        let keep = match (self.min(), self.max()) {
            (Some(min), Some(max)) => if backwards { tick > min } else { tick < max },
            _ => false,
        };
        let due = self.sources.iter().filter(|(t, _)| *t == tick).map(|(_, p)| p).collect();
        (due, keep)
    }

    /// `getFirstWhistle`: the first whistle in the order the walk would reach it, `(large, semitones)`.
    pub fn first_whistle(&self) -> Option<(bool, i32)> {
        let (first, last) = (self.first_tick()?, self.last_tick()?);
        if first > last {
            return None;
        }
        for i in first..=last {
            for (t, playable) in &self.sources {
                if *t + self.offset != i {
                    continue;
                }
                if let Playable::Whistle { size, pitch } = playable {
                    return Some((*size == WhistleSize::Large, size.semitones(*pitch)));
                }
            }
        }
        None
    }
}

/// `Train.determineHonk`: each carriage's first whistle in turn, the last one found wins.
pub fn determine_honk(queues: &[Queue]) -> Option<(bool, i32)> {
    queues.iter().filter_map(Queue::first_whistle).last()
}

/// A train's arrival walk (`arrivalSoundPlaying`, `arrivalSoundReversed`, `arrivalSoundTicks`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arrival {
    pub playing: bool,
    pub reversed: bool,
    ticks: Option<i32>,
}

impl Arrival {
    /// `CarriageContraptionEntity.tick`, server: the train announces its arrival within 60 blocks of its destination, from
    /// the carriage at the front of its travel. Answers whether the announcement is used up (`announceArrival = false`).
    pub fn announce(&mut self, announce: bool, distance_to_destination: f64, index: usize, count: usize, speed: f64) -> bool {
        let front = if speed < 0.0 { count.saturating_sub(1) } else { 0 };
        if announce && distance_to_destination.abs() < 60.0 && index == front {
            self.playing = true;
            self.reversed = speed < 0.0;
            self.ticks = None;
            return true;
        }
        false
    }

    /// `tickArrivalSound`: one tick of the walk over the carriages' queues (in train order); the carriage index and playable
    /// of everything that sounds. `now` is the game time (Java's `tickCount` parity).
    pub fn tick<'q>(&mut self, queues: &'q [Queue], now: i64) -> Vec<(usize, &'q Playable)> {
        if !self.playing {
            return Vec::new();
        }
        let mut out = Vec::new();
        let ticks = match self.ticks {
            Some(t) => t,
            None => {
                let count = queues.len();
                let mut found = None;
                for step in 0..count {
                    let i = if self.reversed { count - 1 - step } else { step };
                    let tick = if self.reversed { queues[i].last_tick() } else { queues[i].first_tick() };
                    if tick.is_some() {
                        found = tick;
                        break;
                    }
                }
                match found {
                    Some(t) => {
                        self.ticks = Some(t);
                        t
                    }
                    None => {
                        self.playing = false;
                        return out;
                    }
                }
            }
        };
        if now % 2 == 0 {
            return out;
        }
        let mut keep = false;
        for (i, queue) in queues.iter().enumerate() {
            let (due, more) = queue.tick(ticks, self.reversed);
            keep |= more;
            out.extend(due.into_iter().map(|p| (i, p)));
        }
        if !keep {
            self.playing = false;
            return out;
        }
        self.ticks = Some(ticks + if self.reversed { -1 } else { 1 });
        out
    }
}

/// Where a carriage's two bogey anchors are (`leadingAnchor`, `trailingAnchor`), from its position, yaw and pitch
/// (`alignEntity`'s angles inverted) and the distance between its bogeys: half of it either way along the carriage.
pub fn bogey_anchors(position: Vec3, yaw: f32, pitch: f32, spacing: f64) -> (Vec3, Vec3) {
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    let along = [-yaw.cos() * pitch.cos(), -pitch.sin(), -yaw.sin() * pitch.cos()];
    let half = spacing / 2.0;
    let at = |s: f64| [position[0] + along[0] * s, position[1] + along[1] * s, position[2] + along[2] * s];
    (at(half), at(-half))
}

/// The carriage that starts the arrival walk: the one at the front of the train's travel.
pub fn front_carriage(count: usize, speed: f64) -> usize {
    if speed < 0.0 { count.saturating_sub(1) } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_anchors_are_where_the_pose_was_made_from() {
        use super::super::carriage_pose::align;
        for (lead, trail) in [([10.0, 5.0, 3.0], [6.0, 5.0, 3.0]), ([0.0, 6.0, 8.0], [0.0, 4.0, 4.0]), ([-5.0, 2.0, -9.0], [-2.0, 2.0, -5.0])] {
            let mid = [0, 1, 2].map(|k| (lead[k] + trail[k]) / 2.0);
            let pose = align(mid, [lead, trail]);
            let spacing = len(sub(lead, trail));
            let (a, b) = bogey_anchors(pose.position, pose.yaw, pose.pitch, spacing);
            for k in 0..3 {
                assert!((a[k] - lead[k]).abs() < 1e-3 && (b[k] - trail[k]).abs() < 1e-3, "{a:?} {b:?} for {lead:?} {trail:?}");
            }
        }
    }

    #[test]
    fn the_front_carriage_follows_the_direction_of_travel() {
        assert_eq!(front_carriage(4, 1.0), 0);
        assert_eq!(front_carriage(4, -1.0), 3);
        assert_eq!(front_carriage(4, 0.0), 0);
    }

    fn input(index: i32) -> Input {
        Input {
            index,
            id: 3,
            camera: [0.0, 0.0, 0.0],
            camera_motion: [0.0; 3],
            seated: false,
            motion: [0.0; 3],
            leading: [10.0, 0.0, 0.0],
            trailing: [14.0, 0.0, 0.0],
            stalled: false,
        }
    }

    #[test]
    fn the_chaser_closes_a_share_of_the_gap_and_lands() {
        let mut l = Lerped::new();
        l.chase(1.0, 0.25, f32::MAX);
        l.tick();
        assert!((l.value() - 0.25).abs() < 1e-6);
        let mut capped = Lerped::new();
        capped.chase(100.0, 0.25, 0.05);
        capped.tick();
        assert!((capped.value() - 0.05).abs() < 1e-6);
        let mut near = Lerped::new();
        near.chase(0.0001, 0.25, f32::MAX);
        near.tick();
        assert_eq!(near.value(), 0.0001);
    }

    #[test]
    fn a_standing_train_is_silent() {
        let mut t = TrainSounds::default();
        for now in 0..40 {
            t.tick(now, &input(0));
        }
        let (esque, wheel, seated) = t.loops(40).unwrap();
        assert!(esque.volume < 0.001 && wheel.volume < 0.001 && seated.volume < 0.001);
    }

    #[test]
    fn a_moving_train_rolls_louder_the_faster_it_goes() {
        let run = |speed: f64| {
            let mut t = TrainSounds::default();
            for now in 0..120 {
                let mut i = input(0);
                i.motion = [speed, 0.0, 0.0];
                i.camera_motion = [0.0; 3];
                t.tick(now, &i);
            }
            t.loops(120).unwrap()
        };
        let slow = run(0.3);
        let fast = run(0.9);
        assert!(slow.1.volume > 0.0);
        assert!(fast.1.volume > slow.1.volume, "{fast:?} {slow:?}");
        // The rumble rises in pitch with speed.
        assert!(fast.0.pitch > slow.0.pitch);
    }

    #[test]
    fn riding_crossfades_from_the_wheels_to_the_muffled_loop() {
        let mut t = TrainSounds::default();
        for now in 0..200 {
            let mut i = input(0);
            i.motion = [0.5, 0.0, 0.0];
            i.leading = [1.0, 0.0, 0.0];
            i.trailing = [-1.0, 0.0, 0.0];
            i.seated = true;
            t.tick(now, &i);
        }
        let (_, wheel, seated) = t.loops(200).unwrap();
        assert!(seated.volume > wheel.volume * 5.0, "{wheel:?} {seated:?}");
    }

    #[test]
    fn far_away_is_silent_and_close_is_loud() {
        let at = |x: f64| {
            let mut t = TrainSounds::default();
            for now in 0..120 {
                let mut i = input(0);
                i.motion = [0.5, 0.0, 0.0];
                i.leading = [x, 0.0, 0.0];
                i.trailing = [x + 4.0, 0.0, 0.0];
                t.tick(now, &i);
            }
            t.loops(120).unwrap().1.volume
        };
        assert!(at(10.0) > at(40.0));
        assert!(at(100.0) < 0.001);
    }

    #[test]
    fn the_first_carriage_owns_the_loops_and_the_others_add_to_them() {
        let mut t = TrainSounds::default();
        for now in 0..120 {
            let mut a = input(0);
            a.motion = [0.5, 0.0, 0.0];
            a.leading = [60.0, 0.0, 0.0];
            a.trailing = [64.0, 0.0, 0.0];
            let mut b = input(1);
            b.motion = [0.5, 0.0, 0.0];
            b.leading = [6.0, 0.0, 0.0];
            b.trailing = [10.0, 0.0, 0.0];
            t.tick(now, &a);
            t.tick(now, &b);
        }
        let (_, wheel, _) = t.loops(120).unwrap();
        // The near second carriage lifts the loop that carriage 0 owns (it is only 6 blocks away) and pulls it toward itself.
        assert!(wheel.volume > 0.05, "{wheel:?}");
        assert!(wheel.at[0] < 59.0, "{wheel:?}");
    }

    #[test]
    fn the_leading_carriage_puffs_steam_and_a_stop_lets_it_go() {
        let mut t = TrainSounds::default();
        let mut steam = 0;
        for now in 0..80 {
            let mut i = input(0);
            i.motion = [0.5, 0.0, 0.0];
            steam += t.tick(now, &i).iter().filter(|e| matches!(e, Event::Steam { .. })).count();
        }
        assert!(steam >= 20, "{steam}");
        // It stops: one release of three sounds, once.
        let mut released = Vec::new();
        for now in 80..200 {
            released.extend(t.tick(now, &input(0)));
        }
        let vanilla = released.iter().filter(|e| matches!(e, Event::Vanilla { .. })).count();
        assert_eq!(vanilla, 2);
        // Only the leading carriage puffs.
        let mut other = TrainSounds::default();
        let mut puffs = 0;
        for now in 0..80 {
            let mut i = input(1);
            i.motion = [0.5, 0.0, 0.0];
            puffs += other.tick(now, &i).len();
        }
        assert_eq!(puffs, 0);
    }

    #[test]
    fn a_honk_fades_in_holds_and_ends_with_two_end_sounds() {
        let mut t = TrainSounds::default();
        t.honk.receive(true, Some((false, 3)));
        assert_eq!(t.honk.ticks, 20);
        let mut ends = Vec::new();
        let mut volumes = Vec::new();
        for now in 0..30 {
            let mut i = input(0);
            i.motion = [0.2, 0.0, 0.0];
            for e in t.tick(now, &i) {
                if let Event::HonkEnd { volume, pitch, .. } = e {
                    ends.push((t.honk.ticks, volume, pitch));
                }
            }
            if let Some(l) = t.honk_loop {
                volumes.push(l.sound.volume);
            }
        }
        assert_eq!(ends.iter().map(|e| (e.0, e.1)).collect::<Vec<_>>(), vec![(19, 0.5), (5, 1.0)]);
        assert!((ends[0].2 - 2.0_f32.powf(0.25)).abs() < 1e-5);
        assert_eq!(volumes.len(), 20);
        // Quiet at both ends, full in the middle.
        assert!(volumes[0] < 0.4);
        assert_eq!(volumes[4], 1.0);
        assert!(*volumes.last().unwrap() < 0.4);
        assert!(t.honk_loop.is_none());
    }

    #[test]
    fn a_honk_with_no_whistle_makes_no_sound() {
        let mut t = TrainSounds::default();
        t.honk.receive(true, None);
        for now in 0..30 {
            t.tick(now, &input(0));
            assert!(t.honk_loop.is_none());
        }
    }

    #[test]
    fn honk_news_set_and_cut_the_honk() {
        let mut h = Honk::default();
        h.receive(true, None);
        assert_eq!(h.ticks, 20);
        h.receive(true, None);
        assert_eq!(h.ticks, 13);
        h.ticks = 10;
        h.receive(false, None);
        assert_eq!(h.ticks, 6);
        h.ticks = 4;
        h.receive(false, None);
        assert_eq!(h.ticks, 0);
        // The first whistle sticks.
        h.receive(true, Some((true, 5)));
        h.receive(true, Some((false, 9)));
        assert_eq!((h.low, h.pitch), (Some(true), 5));
    }

    #[test]
    fn honk_news_round_trip() {
        for news in [
            HonkNews { train: 0x0123_4567_89ab_cdef_0123_4567_89ab_cdef, is_honk: true, whistle: Some((true, -7)) },
            HonkNews { train: 1, is_honk: false, whistle: Some((false, 12)) },
            HonkNews { train: 2, is_honk: true, whistle: None },
        ] {
            assert_eq!(HonkNews::decode(&news.encode()), Some(news));
        }
        assert_eq!(HonkNews::decode(&[0; 5]), None);
    }

    #[test]
    fn the_honk_key_sends_every_five_ticks_and_the_end_once() {
        let mut key = HonkKey::default();
        let sent: Vec<HonkSend> = (0..12).map(|_| key.tick(true)).collect();
        let presses: Vec<usize> = sent.iter().enumerate().filter(|(_, s)| **s == HonkSend::Press).map(|(i, _)| i).collect();
        assert_eq!(presses, vec![0, 6]);
        assert_eq!(key.tick(false), HonkSend::Release);
        assert_eq!(key.tick(false), HonkSend::Nothing);
        // A fresh press sends at once.
        assert_eq!(key.tick(true), HonkSend::Press);
    }

    fn whistle(size: WhistleSize, pitch: i32) -> Playable {
        Playable::Whistle { size, pitch }
    }

    #[test]
    fn a_whistle_is_found_in_walk_order_and_its_pitch_follows_the_size() {
        let queue = Queue {
            offset: 1,
            sources: vec![(3, whistle(WhistleSize::Small, 4)), (-2, whistle(WhistleSize::Large, 6)), (0, Playable::Bell { haunted: false })],
        };
        // The walk reaches the one at -2 first: a large whistle, 0 - 6.
        assert_eq!(queue.first_whistle(), Some((true, -6)));
        let small = Queue { offset: 0, sources: vec![(1, whistle(WhistleSize::Small, 4))] };
        assert_eq!(small.first_whistle(), Some((false, 8)));
        assert_eq!(Queue::default().first_whistle(), None);
        // Several carriages: the last one with a whistle decides.
        assert_eq!(determine_honk(&[queue.clone(), Queue::default(), small]), Some((false, 8)));
        assert_eq!(determine_honk(&[Queue::default()]), None);
    }

    #[test]
    fn playables_are_read_from_blocks() {
        let none = |_: &str| None;
        assert_eq!(playable_of("minecraft:bell", &none, 0), Some(Playable::Bell { haunted: false }));
        assert_eq!(playable_of("create:haunted_bell", &none, 0), Some(Playable::Bell { haunted: true }));
        assert_eq!(playable_of("minecraft:stone", &none, 0), None);
        let note = |k: &str| match k {
            "instrument" => Some("harp".to_owned()),
            "note" => Some("24".to_owned()),
            _ => None,
        };
        let p = playable_of("minecraft:note_block", &note, 0).unwrap();
        let (event, volume, pitch) = sound_of(&p).unwrap();
        assert_eq!((event.as_str(), volume, pitch), ("minecraft:block.note_block.harp", 1.0, 2.0));
        let size = |k: &str| (k == "size").then(|| "large".to_owned());
        let w = playable_of("create:steam_whistle", &size, 0).unwrap();
        assert_eq!(sound_of(&w).unwrap().0, "create:whistle_train_low");
        let small = |k: &str| (k == "size").then(|| "small".to_owned());
        let w = playable_of("create:steam_whistle", &small, 0).unwrap();
        let (event, _, pitch) = sound_of(&w).unwrap();
        assert_eq!(event, "create:whistle_train");
        assert!((pitch - 2.0).abs() < 1e-6);
        assert_eq!(instrument_event("custom_head"), None);
        assert_eq!(instrument_event("dragon").unwrap(), "minecraft:block.note_block.imitate.ender_dragon");
    }

    fn rings(n: i32) -> Queue {
        Queue { offset: n, sources: vec![(0, Playable::Bell { haunted: false }), (2, Playable::Bell { haunted: true })] }
    }

    #[test]
    fn the_arrival_walk_plays_each_source_two_ticks_apart_and_ends() {
        let queues = vec![rings(0), rings(4)];
        let mut walk = Arrival::default();
        // Far away, or not the front carriage: nothing.
        assert!(!walk.announce(true, 80.0, 0, 2, 1.0));
        assert!(!walk.announce(true, 20.0, 1, 2, 1.0));
        assert!(walk.announce(true, 20.0, 0, 2, 1.0));
        let mut played = Vec::new();
        for now in 0..40 {
            for (carriage, p) in walk.tick(&queues, now) {
                played.push((now, carriage, matches!(p, Playable::Bell { haunted: true })));
            }
        }
        // Keys 0, 2 on carriage 0 and 4, 6 on carriage 1: on the odd game ticks, one walk step each.
        assert_eq!(played.iter().map(|p| p.1).collect::<Vec<_>>(), vec![0, 0, 1, 1]);
        assert!(played.iter().all(|p| p.0 % 2 == 1));
        assert!(!walk.playing);
    }

    #[test]
    fn a_reversing_train_walks_from_the_back() {
        let queues = vec![rings(0), rings(4)];
        let mut walk = Arrival::default();
        assert!(!walk.announce(true, 20.0, 0, 2, -1.0));
        assert!(walk.announce(true, 20.0, 1, 2, -1.0));
        let mut order = Vec::new();
        for now in 0..40 {
            order.extend(walk.tick(&queues, now).into_iter().map(|(c, _)| c));
        }
        assert_eq!(order, vec![1, 1, 0, 0]);
    }

    #[test]
    fn a_train_with_nothing_to_play_stops_at_once() {
        let mut walk = Arrival::default();
        walk.announce(true, 10.0, 0, 1, 1.0);
        assert!(walk.tick(&[Queue::default()], 1).is_empty());
        assert!(!walk.playing);
    }
}
