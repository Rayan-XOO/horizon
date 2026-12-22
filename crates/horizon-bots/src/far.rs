//! `--far D`: a bot asks the server for its far terrain (`horizon:lod`,
//! crates/horizon-client/src/lod_net.rs) as a Horizon client with LOD Distance
//! D does: the tiles of a far-terrain plan around where it stands, nearest
//! first, within the limits the server's offer gives (read in configuration:
//! requests waiting at once and tiles a second; a server that makes no offer
//! gets what it offered before the offer was raised, 8 and 64; `--far-inflight`
//! asks for fewer waiting). It sends a request on the tick and again as soon as
//! a reply makes room, as the client's samplers do. It makes one pass of the
//! plan and says how long it took and the round trips' median and 95th
//! percentile (one waiting at a time: the time of one tile on an idle server);
//! `--far-dump DIR` keeps every tile it got, to compare servers byte for byte.
use horizon_protocol::buf::{Reader, Writer};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    io::Write as _,
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

pub const CHANNEL: &str = "horizon:lod";
/// The limits of a server whose offer the bot didn't read: what servers offered
/// before the offer was raised (`lod_net::IN_FLIGHT` and `PER_SECOND` were these).
const FALLBACK_IN_FLIGHT: usize = 8;
const FALLBACK_PER_SECOND: f64 = 64.0;
/// The most waiting an offer may say (`lod_net::Offer::decode` caps it).
const MAX_IN_FLIGHT: usize = 64;
/// A request with no reply after this is given up.
const TIMEOUT: Duration = Duration::from_secs(30);
/// `--far-follow`: the tiles within this many chunks of the bot are the ones whose wait counts.
const RING_CHUNKS: i64 = 16;
/// `--far-follow`: a move of more than this many blocks in one step is a jump (a /tp), not a walk.
const JUMP_BLOCKS: i32 = 64;
/// `--far-follow`: how long a refused tile that is still wanted waits to be asked again (the client's `RETRY`).
const RETRY: Duration = Duration::from_secs(2);

/// A far tile: `x`, `z` its first block, `stride` blocks a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tile {
    pub x: i32,
    pub z: i32,
    pub stride: i32,
}

/// The leaf tiles of `lod::Plan` (not Reduced) at `camera` for a view of
/// `detail` chunks and far terrain out to `distance` chunks, nearest first:
/// a tile splits while it is nearer than 8 of its sides, or inside the view.
pub fn plan(camera: [i32; 2], detail: i32, distance: u32) -> Vec<Tile> {
    // Roots can extend beyond the wire's i32 coordinates even at a supported distance.
    let camera = camera.map(i64::from);
    let range = i64::from(distance) * 16;
    let mut level = 0;
    while (16 << level) < range {
        level += 1;
    }
    let size = 16 << level;
    let gap = |c: i64, lo: i64, size: i64| (lo - c).max(c - lo - size).max(0);
    let mut leaves = Vec::new();
    let mut stack = Vec::new();
    for z in (camera[1] - range).div_euclid(size)..=(camera[1] + range).div_euclid(size) {
        for x in (camera[0] - range).div_euclid(size)..=(camera[0] + range).div_euclid(size) {
            stack.push((x * size, z * size, level));
        }
    }
    while let Some((x, z, level)) = stack.pop() {
        let size = 16 << level;
        let (dx, dz) = (gap(camera[0], x, size), gap(camera[1], z, size));
        let reach = dx * dx + dz * dz;
        if reach > range * range {
            continue;
        }
        let distance = (reach as f64).sqrt() as i64;
        if level > 0 && (distance < i64::from(detail) * 16 + 16 || distance < size * 8) {
            let half = size / 2;
            for (cx, cz) in [(0, 0), (half, 0), (0, half), (half, half)] {
                stack.push((x + cx, z + cz, level - 1));
            }
        } else {
            let (Ok(x), Ok(z), Ok(stride)) =
                (i32::try_from(x), i32::try_from(z), i32::try_from(size / 16))
            else {
                continue;
            };
            leaves.push((reach, Tile { x, z, stride }));
        }
    }
    leaves.sort();
    leaves.into_iter().map(|(_, tile)| tile).collect()
}

/// A server's offer (`lod_net::Offer`): its limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offer {
    pub in_flight: usize,
    pub per_second: f64,
}
impl Offer {
    /// The offer in the `horizon:lod` payload a server sends while configuring:
    /// version 1, the distance, the requests waiting, the tiles a second (each a
    /// varint). None for another version or a payload that isn't one.
    pub fn decode(data: &[u8]) -> Option<Self> {
        let mut r = Reader::new(data);
        let mut next = || r.varint().ok().and_then(|v| u32::try_from(v).ok());
        let (version, distance, in_flight, per_second) = (next()?, next()?, next()?, next()?);
        (version == 1 && r.remaining() == 0 && distance > 0 && in_flight > 0 && per_second > 0)
            .then_some(Self {
                in_flight: (in_flight as usize).min(MAX_IN_FLIGHT),
                per_second: f64::from(per_second),
            })
    }
}

/// A request's payload (`lod_net::Request::encode`).
fn request(id: u32, tile: Tile) -> Vec<u8> {
    let mut w = Writer::new();
    w.varint(id as i32);
    w.i32(tile.x);
    w.i32(tile.z);
    w.varint(tile.stride);
    w.bool(false);
    w.data
}

impl State {
    /// How much later than the least late of them each time packet came, in
    /// milliseconds, sorted: arrivals against an even spacing (the whole
    /// span's mean). This is only the relative variation between arrivals,
    /// not time spent behind far terrain: with fewer than three arrivals an
    /// uneven spacing fits exactly, as an even one would, so none is fit.
    fn game_delay_ms(&self) -> Vec<f64> {
        if self.time_at.len() < 3 {
            return Vec::new();
        }
        let [first, .., last] = self.time_at[..] else {
            return Vec::new();
        };
        let n = self.time_at.len() - 1;
        let period = last.duration_since(first).as_secs_f64() / n as f64;
        let late: Vec<f64> = (self.time_at.iter().enumerate())
            .map(|(i, at)| at.duration_since(first).as_secs_f64() - i as f64 * period)
            .collect();
        let least = late.iter().copied().fold(f64::INFINITY, f64::min);
        let mut late: Vec<f64> = late.iter().map(|l| (l - least) * 1000.0).collect();
        late.sort_by(f64::total_cmp);
        late
    }
}

#[derive(Default)]
struct State {
    /// Tiles still to ask for.
    todo: VecDeque<Tile>,
    waiting: HashMap<u32, (Tile, Instant)>,
    next: u32,
    tokens: f64,
    at: Option<Instant>,
    started: Option<Instant>,
    finished: Option<Duration>,
    /// When the first pass finished: `--far-follow` plans again after it, and its `seconds`
    /// stay that first pass's, not the latest plan's.
    first_finished: Option<Duration>,
    served: u64,
    refused: u64,
    lost: u64,
    /// Times a proxy sent the connection back to configuration, and tiles asked again because of it.
    reconfigured: u64,
    reasked: u64,
    /// The connection is in configuration again: nothing is asked until it is over.
    paused: bool,
    bytes: u64,
    planned: usize,
    /// Round trips in microseconds.
    latency_us: Vec<u64>,
    /// When the server's periodic time packets (one a second, whatever the
    /// traffic) came in while far terrain was asked: their relative arrival
    /// variation (`State::game_delay_ms`).
    time_at: Vec<Instant>,
    /// Requests waiting at once at most: the offer's, or fewer.
    in_flight: usize,
    /// The server's offer, once heard.
    offer: Option<Offer>,
    /// Tiles a second at most, and the bucket's size: the offer's.
    per_second: f64,
    dump: Option<std::io::BufWriter<std::fs::File>>,
    /// A dump couldn't be created or written: it misses tiles the counts include.
    dump_failed: bool,
    /// The plan's view and distance, for `--far-follow` to plan again.
    detail: i32,
    distance: u32,
    /// `--far-follow`: set by the first [`Far::follow`].
    follow: Option<Follow>,
}

/// A /tp (or the first plan): when it was, and the tiles within [`RING_CHUNKS`] of where it put the
/// bot that were not served yet.
struct Jump {
    at: Instant,
    remaining: HashSet<Tile>,
    /// Until the first of them was served, and until the last.
    first: Option<Duration>,
    took: Option<Duration>,
}

/// What `--far-follow` keeps: a client's view of its far terrain as the player moves.
#[derive(Default)]
struct Follow {
    camera: Option<[i32; 2]>,
    /// Tiles served and still in the plan.
    have: HashSet<Tile>,
    /// The plan's tiles around the camera.
    plan: HashSet<Tile>,
    /// Tiles within [`RING_CHUNKS`] of the camera, not served, and since when they were wanted there.
    near: HashMap<Tile, Instant>,
    jumps: Vec<Jump>,
    /// How long each near tile waited from being wanted there to its reply, in microseconds.
    near_wait_us: Vec<u64>,
    /// Tiles served that the plan did not have any more when they came.
    wasted: u64,
    /// When each refused tile is asked for again, if it is still wanted then.
    retry_at: HashMap<Tile, Instant>,
}

/// The distance in blocks from `camera` to the nearest point of `tile`.
fn gap(tile: Tile, camera: [i32; 2]) -> f64 {
    let size = i64::from(tile.stride) * 16;
    let d = |c: i32, lo: i32| {
        let (c, lo) = (i64::from(c), i64::from(lo));
        (lo - c).max(c - lo - size).max(0) as f64
    };
    d(camera[0], tile.x).hypot(d(camera[1], tile.z))
}

impl State {
    /// `--far-follow`: the bot is at `camera` (blocks). Planned again when it moved a chunk, or a refused tile
    /// is due to be asked again; the tiles it has and is waiting for are not asked for twice.
    fn follow_to(&mut self, camera: [i32; 2], now: Instant) {
        let f = self.follow.get_or_insert_with(Follow::default);
        let chunk = |c: [i32; 2]| c.map(|v| v.div_euclid(16));
        let retry = f.retry_at.values().any(|at| now >= *at);
        if f.camera.map(chunk) == Some(chunk(camera)) && !retry {
            return;
        }
        let jump = f
            .camera
            .is_none_or(|c| (c[0] - camera[0]).abs().max((c[1] - camera[1]).abs()) > JUMP_BLOCKS);
        f.camera = Some(camera);
        // Deadlines come due tile by tile; one still cooling down is not asked for again
        // just because the bot moved (or another tile's deadline came due).
        f.retry_at.retain(|_, at| *at > now);
        let leaves = plan(camera, self.detail, self.distance);
        f.plan = leaves.iter().copied().collect();
        f.have.retain(|tile| f.plan.contains(tile));
        let asked: HashSet<Tile> = self.waiting.values().map(|(tile, _)| *tile).collect();
        let ring = (RING_CHUNKS * 16) as f64;
        let mut near = HashMap::new();
        self.todo.clear();
        for tile in leaves {
            if f.have.contains(&tile) {
                continue;
            }
            if gap(tile, camera) <= ring {
                near.insert(tile, f.near.get(&tile).copied().unwrap_or(now));
            }
            if !asked.contains(&tile) && !f.retry_at.contains_key(&tile) {
                self.todo.push_back(tile);
            }
        }
        f.near = near;
        // Work for this plan is outstanding again: the pass is not finished until it drains
        // (the first pass's time is kept in `first_finished` for the report).
        if !self.todo.is_empty() || !self.waiting.is_empty() {
            self.finished = None;
        }
        if jump && !f.near.is_empty() {
            // This jump supersedes unfinished earlier ones: returning to where one of them
            // went must not complete its ring after the fact.
            for earlier in &mut f.jumps {
                if earlier.took.is_none() {
                    earlier.remaining.clear();
                }
            }
            f.jumps.push(Jump {
                at: now,
                remaining: f.near.keys().copied().collect(),
                first: None,
                took: None,
            });
        }
    }

    /// `--far-follow`: `tile` came, served.
    fn follow_served(&mut self, tile: Tile, now: Instant) {
        let Some(f) = &mut self.follow else {
            return;
        };
        if !f.plan.contains(&tile) {
            f.wasted += 1;
            return;
        }
        f.have.insert(tile);
        if let Some(since) = f.near.remove(&tile) {
            f.near_wait_us
                .push(now.duration_since(since).as_micros() as u64);
        }
        for jump in &mut f.jumps {
            if jump.remaining.remove(&tile) {
                let since = now.duration_since(jump.at);
                jump.first.get_or_insert(since);
                if jump.remaining.is_empty() {
                    jump.took = Some(since);
                }
            }
        }
    }

    /// `--far-follow`: what the tiles near the bot waited, and what was wasted.
    fn follow_report(&self) -> Option<serde_json::Value> {
        let f = self.follow.as_ref()?;
        let ms = |us: &[u64], q: usize| {
            us.get((us.len() * q / 100).min(us.len().saturating_sub(1)))
                .map(|us| *us as f64 / 1000.0)
        };
        let mut waits = f.near_wait_us.clone();
        waits.sort_unstable();
        // Each jump's time until its ring was served, in milliseconds; None when the next jump came first.
        let rings: Vec<Option<f64>> = (f.jumps.iter())
            .map(|j| j.took.map(|d| d.as_secs_f64() * 1000.0))
            .collect();
        // And until the first of its ring's tiles was.
        let firsts: Vec<Option<f64>> = (f.jumps.iter())
            .map(|j| j.first.map(|d| d.as_secs_f64() * 1000.0))
            .collect();
        let mut done: Vec<u64> = (rings.iter().flatten())
            .map(|ms| (ms * 1000.0) as u64)
            .collect();
        done.sort_unstable();
        Some(serde_json::json!({
            "near_waits": waits.len(),
            "near_wait_ms_p50": ms(&waits, 50),
            "near_wait_ms_p95": ms(&waits, 95),
            "near_wait_ms_max": waits.last().map(|us| *us as f64 / 1000.0),
            "jumps": rings.len(),
            "ring_ms": rings,
            "first_ms": firsts,
            "ring_ms_p50": ms(&done, 50),
            "ring_ms_p95": ms(&done, 95),
            "wasted": f.wasted,
        }))
    }
}

/// One bot's far terrain.
#[derive(Default)]
pub struct Far(Mutex<State>);

impl Far {
    /// The server's offer, as its payload came in configuration. A pass under way keeps to the new limits
    /// (after a proxy's reconfiguration, see [`Self::reconfiguring`]).
    pub fn offered(&self, data: &[u8]) {
        if let Some(offer) = Offer::decode(data) {
            let mut s = self.0.lock().unwrap();
            s.offer = Some(offer);
            if s.started.is_some() {
                s.in_flight = s.in_flight.clamp(1, offer.in_flight);
                s.per_second = offer.per_second;
                s.tokens = s.tokens.min(s.per_second);
            }
        }
    }

    /// A proxy sent the connection back to configuration: what the old server was asked will never be
    /// answered, so those tiles are asked again of the next one (counted in `reasked`, not lost), and
    /// its offer is not the next server's.
    pub fn reconfiguring(&self) {
        let mut s = self.0.lock().unwrap();
        s.offer = None;
        s.paused = true;
        s.reconfigured += 1;
        if let Some(follow) = s.follow.as_mut() {
            // The next server has none of the tiles this one served: forget them, so staying where
            // it is plans and asks again instead of skipping tiles it no longer has. The counters
            // and measurements already taken stay (they are the report's, not the server's).
            follow.have.clear();
            follow.camera = None;
            follow.near.clear();
            s.finished = None;
        }
        let mut again: Vec<_> = s.waiting.drain().map(|(_, (tile, _))| tile).collect();
        s.reasked += again.len() as u64;
        again.sort();
        for tile in again.into_iter().rev() {
            s.todo.push_front(tile);
        }
    }

    /// Plan the tiles around `at` (blocks), once. `in_flight` asks for no more
    /// waiting than that, within the offer.
    pub fn start(
        &self,
        at: [f64; 3],
        detail: i32,
        distance: u32,
        in_flight: usize,
        dump: Option<PathBuf>,
    ) {
        let mut s = self.0.lock().unwrap();
        if s.started.is_some() {
            return;
        }
        let offer = s.offer.unwrap_or(Offer {
            in_flight: FALLBACK_IN_FLIGHT,
            per_second: FALLBACK_PER_SECOND,
        });
        s.detail = detail;
        s.distance = distance;
        s.in_flight = in_flight.clamp(1, offer.in_flight);
        s.per_second = offer.per_second;
        s.todo = plan(
            [at[0].floor() as i32, at[2].floor() as i32],
            detail,
            distance,
        )
        .into();
        s.planned = s.todo.len();
        s.started = Some(Instant::now());
        s.tokens = s.per_second;
        if let Some(path) = dump {
            match std::fs::File::create(path) {
                Ok(file) => s.dump = Some(std::io::BufWriter::new(file)),
                Err(_) => s.dump_failed = true,
            }
        }
    }

    /// `--far-follow`: the bot is at `at` (blocks) now; the plan follows it (see [`State::follow_to`]).
    pub fn follow(&self, at: [f64; 3]) {
        let mut s = self.0.lock().unwrap();
        if s.started.is_some() {
            s.follow_to([at[0].floor() as i32, at[2].floor() as i32], Instant::now());
        }
    }

    /// A periodic time packet of the game (the server sends one every second)
    /// came in: its arrival during the pass, for the relative variation of
    /// `State::game_delay_ms`.
    pub fn time_packet(&self) {
        let mut s = self.0.lock().unwrap();
        if s.started.is_some() && s.finished.is_none() {
            s.time_at.push(Instant::now());
        }
    }

    /// The connection is configured and play goes on: tiles are asked for again.
    pub fn reconfigured(&self) {
        let mut s = self.0.lock().unwrap();
        if s.offer.is_none() && s.started.is_some() {
            // The next server made no offer (its LOD distance is 0): keep to the fallback limits,
            // never raising what `--far-inflight` asked for below them.
            s.in_flight = s.in_flight.clamp(1, FALLBACK_IN_FLIGHT);
            s.per_second = s.per_second.min(FALLBACK_PER_SECOND);
            s.tokens = s.tokens.min(s.per_second);
        }
        s.paused = false;
    }

    /// Every tile of the plan asked for and answered.
    pub fn is_finished(&self) -> bool {
        self.0.lock().unwrap().finished.is_some()
    }

    /// The requests to send now (custom payload data).
    pub fn requests(&self) -> Vec<Vec<u8>> {
        let mut s = self.0.lock().unwrap();
        let now = Instant::now();
        if s.started.is_none() || s.paused {
            return Vec::new();
        }
        let elapsed = s.at.map_or(0.0, |at| now.duration_since(at).as_secs_f64());
        s.tokens = (s.tokens + elapsed * s.per_second).min(s.per_second);
        s.at = Some(now);
        let late: Vec<u32> = (s.waiting.iter())
            .filter(|(_, (_, sent))| now.duration_since(*sent) > TIMEOUT)
            .map(|(id, _)| *id)
            .collect();
        for id in late {
            s.waiting.remove(&id);
            s.lost += 1;
        }
        let mut out = Vec::new();
        while s.waiting.len() < s.in_flight && s.tokens >= 1.0 {
            let Some(tile) = s.todo.pop_front() else {
                break;
            };
            s.tokens -= 1.0;
            let id = s.next;
            s.next += 1;
            s.waiting.insert(id, (tile, now));
            out.push(request(id, tile));
        }
        if s.todo.is_empty() && s.waiting.is_empty() && s.finished.is_none() {
            s.finished = s.started.map(|t| t.elapsed());
            if s.first_finished.is_none() {
                s.first_finished = s.finished;
            }
        }
        out
    }

    /// A reply from the server.
    pub fn reply(&self, data: &[u8]) {
        let mut r = Reader::new(data);
        let (Ok(id), Ok(status)) = (r.varint(), r.u8()) else {
            return;
        };
        let mut s = self.0.lock().unwrap();
        let Some((tile, sent)) = s.waiting.remove(&(id as u32)) else {
            return;
        };
        s.latency_us.push(sent.elapsed().as_micros() as u64);
        s.bytes += data.len() as u64;
        if status != 0 {
            s.refused += 1;
            if let Some(follow) = &mut s.follow {
                follow.retry_at.insert(tile, Instant::now() + RETRY);
            }
            return;
        }
        s.served += 1;
        s.follow_served(tile, Instant::now());
        let body = &data[data.len() - r.remaining()..];
        let failed = s.dump.as_mut().is_some_and(|dump| {
            let mut head = Vec::with_capacity(16);
            for v in [tile.x, tile.z, tile.stride, body.len() as i32] {
                head.extend_from_slice(&v.to_le_bytes());
            }
            dump.write_all(&head)
                .and_then(|()| dump.write_all(body))
                .is_err()
        });
        s.dump_failed |= failed;
    }

    pub fn report(&self) -> serde_json::Value {
        let mut s = self.0.lock().unwrap();
        // The dump ends here: a reply read after the report would be in the dump and not in its counts.
        if let Some(mut dump) = s.dump.take()
            && dump.flush().is_err()
        {
            s.dump_failed = true;
        }
        s.latency_us.sort_unstable();
        // Milliseconds, to a microsecond.
        let p = |q: usize| {
            s.latency_us
                .get((s.latency_us.len() * q / 100).min(s.latency_us.len().saturating_sub(1)))
                .map(|us| *us as f64 / 1000.0)
        };
        let delay = s.game_delay_ms();
        let delay_p =
            |q: usize| delay.get((delay.len() * q / 100).min(delay.len().saturating_sub(1)));
        serde_json::json!({
            "planned": s.planned,
            "served": s.served,
            "refused": s.refused,
            "lost": s.lost,
            "reconfigured": s.reconfigured,
            "reasked": s.reasked,
            "bytes": s.bytes,
            "seconds": s.first_finished.map(|d| d.as_secs_f64()),
            "latency_ms_p50": p(50),
            "latency_ms_p95": p(95),
            "game_delay_ms_p95": delay_p(95),
            "game_delay_ms_max": delay.last(),
            "dump_failed": s.dump_failed,
            "follow": s.follow_report(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plan_covers_the_distance_once_coarser_farther_out() {
        let tiles = plan([8, 8], 4, 256);
        // Nearest first, finest there.
        assert_eq!(tiles[0].stride, 1);
        // No two tiles overlap.
        for (i, a) in tiles.iter().enumerate() {
            for b in &tiles[i + 1..] {
                let (sa, sb) = (a.stride * 16, b.stride * 16);
                let apart =
                    a.x + sa <= b.x || b.x + sb <= a.x || a.z + sa <= b.z || b.z + sb <= a.z;
                assert!(apart, "{a:?} {b:?}");
            }
        }
        assert!(tiles.iter().all(|t| t.stride <= 256));
    }

    #[test]
    fn the_farthest_plan_a_server_offers_is_finite() {
        let tiles = plan([0, 0], 4, 1024);
        assert!(!tiles.is_empty());
        assert!(tiles.iter().all(|t| t.stride <= 1024));
    }

    #[test]
    fn edge_cameras_keep_the_nearest_tile_and_never_wrap_requests() {
        for (camera, nearest) in [
            ([i32::MIN, i32::MAX], [i32::MIN, i32::MAX - 15]),
            ([i32::MAX, i32::MIN], [i32::MAX - 15, i32::MIN]),
            ([i32::MIN, i32::MIN], [i32::MIN, i32::MIN]),
            ([i32::MAX, i32::MAX], [i32::MAX - 15, i32::MAX - 15]),
        ] {
            let tiles = plan(camera, 4, 1024);
            assert_eq!(
                tiles.first(),
                Some(&Tile {
                    x: nearest[0],
                    z: nearest[1],
                    stride: 1,
                })
            );
            for tile in tiles {
                let size = i64::from(tile.stride) * 16;
                // The nearest point of each emitted tile stays within the requested circle.
                let [x, z] = [tile.x, tile.z].map(i64::from);
                let [cx, cz] = camera.map(i64::from);
                let dx = cx - cx.clamp(x, x + size);
                let dz = cz - cz.clamp(z, z + size);
                assert!(dx * dx + dz * dz <= 16384_i64.pow(2), "{camera:?} {tile:?}");
            }
        }
    }

    #[test]
    fn the_bot_keeps_to_the_limits_the_server_offered() {
        // The offer's payload as `lod_net::Offer::encode` writes it: version 1,
        // a distance of 256, 32 waiting, 256 a second (one byte per varint,
        // except the 2-byte varints of 256 each).
        let offer = [1, 0x80, 0x02, 32, 0x80, 0x02];
        assert_eq!(
            Offer::decode(&offer),
            Some(Offer {
                in_flight: 32,
                per_second: 256.0
            })
        );
        // Another version, trailing bytes or a zero limit is no offer.
        assert_eq!(Offer::decode(&[2, 64, 8, 64]), None);
        assert_eq!(Offer::decode(&[1, 64, 8, 64, 0]), None);
        assert_eq!(Offer::decode(&[1, 64, 0, 64]), None);
        let far = Far::default();
        far.offered(&offer);
        far.start([8.0, 64.0, 8.0], 4, 256, usize::MAX, None);
        // Every slot the offer gives is asked at once, no more (the first second's
        // tokens are plenty); a bot asking for fewer keeps to that.
        assert_eq!(far.requests().len(), 32);
        let fewer = Far::default();
        fewer.offered(&offer);
        fewer.start([8.0, 64.0, 8.0], 4, 256, 3, None);
        assert_eq!(fewer.requests().len(), 3);
        // A server that offered nothing gets what servers offered before.
        let none = Far::default();
        none.start([8.0, 64.0, 8.0], 4, 256, usize::MAX, None);
        assert_eq!(none.requests().len(), 8);
    }

    /// The (id, tile) of each request payload.
    fn asked(data: Vec<Vec<u8>>) -> Vec<(u32, Tile)> {
        data.iter()
            .map(|d| {
                let mut r = Reader::new(d);
                let id = r.varint().unwrap() as u32;
                let tile = Tile {
                    x: r.i32().unwrap(),
                    z: r.i32().unwrap(),
                    stride: r.varint().unwrap(),
                };
                (id, tile)
            })
            .collect()
    }

    #[test]
    fn a_following_bot_asks_for_the_plan_where_it_is_now_and_counts_what_it_wasted() {
        let far = Far::default();
        // An offer of 4 waiting and 20,000 a second: the replies here come at once.
        far.offered(&[1, 64, 4, 0xA0, 0x9C, 0x01]);
        far.start([8.0, 64.0, 8.0], 4, 64, 4, None);
        far.follow([8.0, 64.0, 8.0]);
        let mut waiting = std::collections::VecDeque::from(asked(far.requests()));
        assert_eq!(waiting.len(), 4);
        // Teleported 100,000 blocks away with four requests of the old plan still out.
        far.follow([100_008.0, 64.0, 8.0]);
        let mut first_after = None;
        for _ in 0..5000 {
            let Some((id, _)) = waiting.pop_front() else {
                break;
            };
            let mut reply = Writer::new();
            reply.varint(id as i32);
            reply.u8(0);
            far.reply(&reply.data);
            let batch = asked(far.requests());
            first_after = first_after.or(batch.first().map(|(_, tile)| *tile));
            waiting.extend(batch);
            if far.report()["follow"]["ring_ms"][1].is_number() {
                break;
            }
        }
        // The first tile asked for after the move is the one under the bot, not the old plan's next.
        assert_eq!(
            first_after,
            Some(Tile {
                x: 100_000,
                z: 0,
                stride: 1
            })
        );
        let follow = far.report()["follow"].clone();
        // The four old requests were answered after the move: served, and wasted.
        assert_eq!(follow["wasted"], 4);
        // Two rings: the first one never finished, the one after the jump did.
        assert_eq!(follow["jumps"], 2);
        assert!(
            follow["ring_ms"][0].is_null() && follow["ring_ms"][1].is_number(),
            "{follow}"
        );
        assert!(follow["near_waits"].as_u64().unwrap() > 0);
    }

    /// Reply served to everything waiting, asking for more as slots free, until none is left;
    /// the tiles asked for along the way (the ones already waiting first).
    fn serve_out(far: &Far, waiting: &mut VecDeque<(u32, Tile)>) -> Vec<Tile> {
        let mut asked_tiles = Vec::new();
        for _ in 0..10_000 {
            let Some((id, tile)) = waiting.pop_front() else {
                return asked_tiles;
            };
            asked_tiles.push(tile);
            let mut reply = Writer::new();
            reply.varint(id as i32);
            reply.u8(0);
            far.reply(&reply.data);
            waiting.extend(asked(far.requests()));
        }
        panic!("still asking after 10,000 tiles");
    }

    #[test]
    fn a_refused_tile_is_not_asked_again_when_the_bot_moves_within_its_retry() {
        let far = Far::default();
        far.offered(&[1, 64, 4, 0xA0, 0x9C, 0x01]);
        far.start([8.0, 64.0, 8.0], 4, 64, 4, None);
        far.follow([8.0, 64.0, 8.0]);
        let mut waiting = VecDeque::from(asked(far.requests()));
        let (id, refused_tile) = waiting.pop_front().unwrap();
        let mut reply = Writer::new();
        reply.varint(id as i32);
        reply.u8(1);
        far.reply(&reply.data);
        // A chunk over, well within the refused tile's wait: the new plan is asked for at
        // once, but the refused tile is not among them.
        far.follow([24.0, 64.0, 8.0]);
        let asked_tiles = serve_out(&far, &mut waiting);
        assert!(
            !asked_tiles.is_empty(),
            "the new plan's tiles are asked for"
        );
        assert!(!asked_tiles.contains(&refused_tile), "{refused_tile:?}");
    }

    #[test]
    fn returning_to_a_superseded_jump_does_not_complete_its_ring() {
        let far = Far::default();
        far.offered(&[1, 64, 4, 0xA0, 0x9C, 0x01]);
        far.start([8.0, 64.0, 8.0], 4, 64, 4, None);
        far.follow([8.0, 64.0, 8.0]);
        let mut waiting = VecDeque::from(asked(far.requests()));
        // Away before the first jump's ring completed, and that plan served out there.
        far.follow([100_008.0, 64.0, 8.0]);
        serve_out(&far, &mut waiting);
        // Back where the first jump went, and its tiles served again.
        far.follow([8.0, 64.0, 8.0]);
        waiting.extend(asked(far.requests()));
        serve_out(&far, &mut waiting);
        let follow = far.report()["follow"].clone();
        assert_eq!(follow["jumps"], 3);
        // The first jump's ring is still unfinished (the next jump came first); the
        // returning jump's completed.
        assert!(
            follow["ring_ms"][0].is_null() && follow["ring_ms"][2].is_number(),
            "{follow}"
        );
    }

    #[test]
    fn a_following_bot_is_unfinished_again_once_a_new_plan_is_queued() {
        let far = Far::default();
        far.offered(&[1, 64, 4, 0xA0, 0x9C, 0x01]);
        far.start([8.0, 64.0, 8.0], 4, 64, 4, None);
        far.follow([8.0, 64.0, 8.0]);
        let mut waiting = VecDeque::from(asked(far.requests()));
        serve_out(&far, &mut waiting);
        assert!(far.is_finished());
        let seconds = far.report()["seconds"].clone();
        far.follow([100_008.0, 64.0, 8.0]);
        assert!(!far.is_finished());
        waiting.extend(asked(far.requests()));
        serve_out(&far, &mut waiting);
        assert!(far.is_finished());
        // The report's seconds stay the first pass's.
        assert_eq!(far.report()["seconds"], seconds);
    }

    #[test]
    fn a_following_bot_asks_again_at_the_same_place_after_a_reconfiguration() {
        let far = Far::default();
        far.offered(&[1, 64, 4, 0xA0, 0x9C, 0x01]);
        far.start([8.0, 64.0, 8.0], 4, 64, 4, None);
        far.follow([8.0, 64.0, 8.0]);
        let mut waiting = VecDeque::from(asked(far.requests()));
        let first_served = serve_out(&far, &mut waiting);
        assert!(!first_served.is_empty());
        assert!(far.is_finished());
        // The connection goes back to configuration and returns at the same place: the next
        // server has none of these tiles, so they are asked for again, not skipped as had.
        far.reconfiguring();
        assert!(!far.is_finished());
        far.offered(&[1, 64, 4, 0xA0, 0x9C, 0x01]);
        far.reconfigured();
        far.follow([8.0, 64.0, 8.0]);
        waiting.extend(asked(far.requests()));
        let asked_again = serve_out(&far, &mut waiting);
        assert!(
            asked_again.contains(&first_served[0]),
            "the tile served by the old server is asked of the next one again"
        );
        assert!(far.is_finished());
    }

    #[test]
    fn a_reconfiguration_without_an_offer_keeps_to_the_fallback_limits() {
        let far = Far::default();
        // An offer of 32 waiting and 256 a second.
        far.offered(&[1, 64, 32, 0x80, 0x02]);
        far.start([8.0, 64.0, 8.0], 4, 64, usize::MAX, None);
        assert_eq!(asked(far.requests()).len(), 32);
        far.reconfiguring();
        // No offer from the next server: the fallback (8 waiting) applies, not the old offer's 32.
        far.reconfigured();
        assert_eq!(asked(far.requests()).len(), 8);
    }

    #[test]
    fn a_proxys_reconfiguration_asks_the_unanswered_tiles_of_the_next_server_again() {
        let far = Far::default();
        far.offered(&[1, 64, 4, 64]);
        far.start([8.0, 64.0, 8.0], 4, 64, usize::MAX, None);
        let first = asked(far.requests());
        assert_eq!(first.len(), 4);
        // One is answered (refused: a status of 1), three are with the old server.
        far.reply(&[first[0].0 as u8, 1]);
        far.reconfiguring();
        // The next server offers 2 waiting: the three come back before any tile not asked yet, two
        // at a time, and none is counted lost.
        // Nothing is asked while the connection is in configuration.
        assert!(far.requests().is_empty());
        far.offered(&[1, 64, 2, 64]);
        far.reconfigured();
        let again = asked(far.requests());
        assert_eq!(again.len(), 2);
        let mut waiting: Vec<Tile> = first[1..].iter().map(|(_, tile)| *tile).collect();
        waiting.sort();
        assert!(again.iter().all(|(_, tile)| waiting.contains(tile)));
        let report = far.report();
        assert_eq!(
            (report["reconfigured"].as_u64(), report["reasked"].as_u64()),
            (Some(1), Some(3))
        );
        assert_eq!(report["lost"].as_u64(), Some(0));
    }

    #[test]
    fn fewer_than_three_time_packets_report_no_relative_variation() {
        // Two arrivals fit an even spacing exactly whatever the gap, so they
        // say nothing: the report's delay fields are null, not 0.0.
        let mut state = State::default();
        let at = Instant::now();
        state.time_at = vec![at, at + Duration::from_millis(1400)];
        assert!(state.game_delay_ms().is_empty());
        state.time_at.push(at + Duration::from_millis(2800));
        assert_eq!(state.game_delay_ms().len(), 3);
    }

    #[test]
    fn a_dump_that_cannot_be_written_is_reported_and_the_counts_stay() {
        let far = Far::default();
        // A directory can't be created as a file, on every system.
        far.start(
            [8.0, 64.0, 8.0],
            4,
            8,
            FALLBACK_IN_FLIGHT,
            Some(std::env::temp_dir()),
        );
        assert!(!far.requests().is_empty());
        // Request 0 served (status 0), with a three-byte body.
        far.reply(&[0, 0, 1, 2, 3]);
        let report = far.report();
        assert_eq!(report["served"], 1);
        assert_eq!(report["dump_failed"], true);
    }
}
