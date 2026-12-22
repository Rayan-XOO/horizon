//! What the chunk senders keep for sending again, and how much of it pays off.
//!
//! Three things are retained across sends: each section's encoded wire bytes and each column's
//! heightmaps (`ChunkEncoder`), and the compressed frame of each large packet body
//! (`conn::SharedFrames`). They share one byte budget here and one admission rule: nothing is kept
//! for later unless two players' views overlap, because only a second recipient (or a resend
//! while the section is unchanged) ever reads it back. `HORIZON_CHUNK_CACHE` changes the policy
//! for measurements and `HORIZON_CHUNK_STATS=<seconds>` logs how each cache did.
//!
//! The counters here are the whole of the instrumentation: relaxed atomics, a few per section
//! or frame, nothing per block.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

/// Milliseconds since the first call: the clock entries are aged by (wraps after 49 days, compared
/// with `wrapping_sub`).
pub fn now_ms() -> u32 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u32
}

/// What turns retention on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gate {
    /// More than one player on the server, whoever they look at (the original rule).
    Guests,
    /// Two players whose views overlap.
    Overlap,
    Always,
    Never,
}

/// How the caches behave. The default is the design; `HORIZON_CHUNK_CACHE` (comma-separated tokens)
/// overrides it for measurements: `legacy`, `nosections`, `noheights`, `noframes`, `second`,
/// `gate=guests|overlap|always|never`, `budget=<MiB>`, `ttl=<s>`, `idle_ttl=<s>`,
/// `frame_ttl=<s>`, `frame_idle_ttl=<ms>`.
#[derive(Clone, Debug)]
pub struct Policy {
    /// The behaviour before the redesign: count-based sweeps, a 32 MiB frame cache, retention
    /// switched wholesale on the number of players.
    pub legacy: bool,
    pub sections: bool,
    pub heights: bool,
    pub frames: bool,
    pub gate: Gate,
    /// A section's wire is kept once it is sent a second time, not at the first.
    pub second_hit: bool,
    /// Bytes the three caches may hold together; none: `BUDGET_BASE` and `BUDGET_PER_PLAYER`
    /// for each player whose view overlaps another's, so that a crowd gets the room its shared
    /// terrain needs and players far apart get none to waste.
    pub budget: Option<usize>,
    /// Retained sections and heightmaps nobody read for this long are dropped while views overlap...
    pub ttl_ms: u32,
    /// ... and for this long while they do not.
    pub idle_ttl_ms: u32,
    /// The same for compressed frames.
    pub frame_ttl_ms: u32,
    pub frame_idle_ttl_ms: u32,
    /// Log the statistics every this many seconds (0: never).
    pub stats_every: u32,
}

impl Policy {
    fn design() -> Self {
        Self {
            legacy: false,
            sections: true,
            heights: true,
            frames: true,
            gate: Gate::Overlap,
            second_hit: false,
            budget: None,
            ttl_ms: 120_000,
            idle_ttl_ms: 10_000,
            frame_ttl_ms: 60_000,
            frame_idle_ttl_ms: 2_000,
            stats_every: 0,
        }
    }

    fn legacy() -> Self {
        Self {
            legacy: true,
            gate: Gate::Guests,
            budget: Some(usize::MAX),
            ttl_ms: u32::MAX,
            idle_ttl_ms: u32::MAX,
            frame_ttl_ms: u32::MAX,
            frame_idle_ttl_ms: u32::MAX,
            ..Self::design()
        }
    }

    pub fn parse(text: &str) -> Self {
        let mut p = if text.split(',').any(|t| t.trim() == "legacy") {
            Self::legacy()
        } else {
            Self::design()
        };
        for token in text.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            let (key, value) = token.split_once('=').unwrap_or((token, ""));
            let number = value.parse::<u64>().ok();
            match (key, number) {
                ("legacy", _) => {}
                ("nosections", _) => p.sections = false,
                ("noheights", _) => p.heights = false,
                ("noframes", _) => p.frames = false,
                ("second", _) => p.second_hit = true,
                ("gate", _) => {
                    p.gate = match value {
                        "guests" => Gate::Guests,
                        "always" => Gate::Always,
                        "never" => Gate::Never,
                        _ => Gate::Overlap,
                    }
                }
                ("budget", Some(n)) => p.budget = Some((n as usize) << 20),
                ("ttl", Some(n)) => p.ttl_ms = (n * 1000) as u32,
                ("idle_ttl", Some(n)) => p.idle_ttl_ms = (n * 1000) as u32,
                ("frame_ttl", Some(n)) => p.frame_ttl_ms = (n * 1000) as u32,
                ("frame_idle_ttl", Some(n)) => p.frame_idle_ttl_ms = n as u32,
                _ => log::warn!("[chunk-cache] unknown setting {token:?}"),
            }
        }
        p.stats_every = stats_every();
        p
    }

    pub fn get() -> &'static Self {
        static POLICY: OnceLock<Policy> = OnceLock::new();
        POLICY.get_or_init(|| match std::env::var("HORIZON_CHUNK_CACHE") {
            Ok(text) => Self::parse(&text),
            Err(_) => Self::parse(""),
        })
    }
}

/// `HORIZON_CHUNK_STATS`: the seconds between log lines, 30 when it is set to anything else.
fn stats_every() -> u32 {
    std::env::var("HORIZON_CHUNK_STATS")
        .ok()
        .map_or(0, |v| v.parse().unwrap_or(30))
}

/// Until when views overlap, as a `now_ms` time (0: never did): set by the hubs, read by every
/// cache, so a second level or a brief separation cannot flip retention on and off.
static OVERLAP_UNTIL: AtomicU32 = AtomicU32::new(0);
static OVERLAPPED: AtomicBool = AtomicBool::new(false);

/// How long retention outlasts the last overlap of two views.
pub const OVERLAP_HOLD_MS: u32 = 15_000;

/// A hub saw two players' views overlap (or `guests` players, under the original rule) this tick.
pub fn note_overlap() {
    OVERLAP_UNTIL.store(now_ms().wrapping_add(OVERLAP_HOLD_MS) | 1, Relaxed);
    OVERLAPPED.store(true, Relaxed);
}

/// Whether anything sent now may be read again: views overlap now or did a moment ago.
pub fn retaining() -> bool {
    let p = Policy::get();
    match p.gate {
        Gate::Always => true,
        Gate::Never => false,
        _ => {
            OVERLAPPED.load(Relaxed)
                && (OVERLAP_UNTIL.load(Relaxed).wrapping_sub(now_ms()) as i32) > 0
        }
    }
}

/// One area a player is sent: the player, the chunk at its centre and its reach in chunks.
pub type Area = (usize, (i32, i32), i32);

/// Whether two areas of different players overlap: their squares, `reach` chunks around the
/// centres, touch.
pub fn areas_overlap(a: Area, b: Area) -> bool {
    let reach = a.2 + b.2;
    a.0 != b.0 && (a.1.0 - b.1.0).abs() <= reach && (a.1.1 - b.1.1).abs() <= reach
}

/// A rectangle of chunk columns, inclusive: (min x, min z, max x, max z).
pub type Zone = (i32, i32, i32, i32);

/// More zones than this are not worth listing: everything counts as overlapped.
const MAX_ZONES: usize = 256;

/// The columns two or more players are sent together: where two areas of different players
/// overlap, as one rectangle for each such pair (a sweep over the sorted centres). Only what is
/// sent there may be sent again.
pub fn overlap_zones(areas: &mut [Area]) -> Vec<Zone> {
    areas.sort_unstable_by_key(|a| a.1.0);
    let widest = areas.iter().map(|a| a.2).max().unwrap_or(0);
    let mut zones = Vec::new();
    for (i, &a) in areas.iter().enumerate() {
        for &b in areas[i + 1..]
            .iter()
            .take_while(|b| b.1.0 - a.1.0 <= a.2 + widest)
        {
            if !areas_overlap(a, b) {
                continue;
            }
            if zones.len() == MAX_ZONES {
                return vec![(i32::MIN, i32::MIN, i32::MAX, i32::MAX)];
            }
            zones.push((
                (a.1.0 - a.2).max(b.1.0 - b.2),
                (a.1.1 - a.2).max(b.1.1 - b.2),
                (a.1.0 + a.2).min(b.1.0 + b.2),
                (a.1.1 + a.2).min(b.1.1 + b.2),
            ));
        }
    }
    zones
}

pub fn in_zones(zones: &[Zone], (x, z): (i32, i32)) -> bool {
    zones
        .iter()
        .any(|&(x0, z0, x1, z1)| (x0..=x1).contains(&x) && (z0..=z1).contains(&z))
}

/// How many of the players have an area that overlaps another player's (O(n²): for statistics).
pub fn overlapping_players(areas: &[Area]) -> usize {
    let mut players: Vec<usize> = areas
        .iter()
        .filter(|&&a| areas.iter().any(|&b| areas_overlap(a, b)))
        .map(|a| a.0)
        .collect();
    players.sort_unstable();
    players.dedup();
    players.len()
}

/// Reuse distances: how long an entry lived before each read of it, in buckets of
/// <0.1 s, <1 s, <5 s, <30 s, <120 s and longer.
pub const AGES: [u32; 5] = [100, 1_000, 5_000, 30_000, 120_000];

fn bucket(age_ms: u32) -> usize {
    AGES.iter().position(|&a| age_ms < a).unwrap_or(AGES.len())
}

/// One cache's counters.
#[derive(Default)]
pub struct CacheStats {
    pub lookups: AtomicU64,
    pub hits: AtomicU64,
    /// Bytes handed out from the cache instead of being made.
    pub hit_bytes: AtomicU64,
    /// Entries stored, and their bytes.
    pub inserts: AtomicU64,
    pub insert_bytes: AtomicU64,
    /// Time spent making what was stored, and what the hits did not have to spend again.
    pub make_ns: AtomicU64,
    pub saved_ns: AtomicU64,
    /// Entries dropped by the reason: the thing they describe was gone, they aged out or the
    /// budget pushed them out; and how many of those had never been read (wasted), with bytes.
    pub dropped_dead: AtomicU64,
    pub dropped_old: AtomicU64,
    pub dropped_budget: AtomicU64,
    pub dropped_other: AtomicU64,
    pub wasted: AtomicU64,
    pub wasted_bytes: AtomicU64,
    /// Entries and bytes held now, and the most bytes held.
    pub entries: AtomicUsize,
    pub bytes: AtomicUsize,
    pub peak_bytes: AtomicUsize,
    /// Age at each hit.
    pub reuse: [AtomicU64; 6],
}

impl CacheStats {
    pub fn hit(&self, bytes: usize, age_ms: u32, saved_ns: u64) {
        self.hits.fetch_add(1, Relaxed);
        self.hit_bytes.fetch_add(bytes as u64, Relaxed);
        self.saved_ns.fetch_add(saved_ns, Relaxed);
        self.reuse[bucket(age_ms)].fetch_add(1, Relaxed);
    }
    pub fn stored(&self, bytes: usize, make_ns: u64) {
        self.inserts.fetch_add(1, Relaxed);
        self.insert_bytes.fetch_add(bytes as u64, Relaxed);
        self.make_ns.fetch_add(make_ns, Relaxed);
        self.entries.fetch_add(1, Relaxed);
        let now = self.bytes.fetch_add(bytes, Relaxed) + bytes;
        self.peak_bytes.fetch_max(now, Relaxed);
    }
    /// An entry of `bytes` (`hits` read so far) leaves the cache for `why`.
    pub fn dropped(&self, why: Why, bytes: usize, hits: u32) {
        let counter = match why {
            Why::Dead => &self.dropped_dead,
            Why::Old => &self.dropped_old,
            Why::Budget => &self.dropped_budget,
            Why::Other => &self.dropped_other,
        };
        counter.fetch_add(1, Relaxed);
        if hits == 0 {
            self.wasted.fetch_add(1, Relaxed);
            self.wasted_bytes.fetch_add(bytes as u64, Relaxed);
        }
        self.entries.fetch_sub(1, Relaxed);
        self.bytes.fetch_sub(bytes, Relaxed);
    }

    fn json(&self) -> String {
        let g = |a: &AtomicU64| a.load(Relaxed);
        let bytes = self.bytes.load(Relaxed);
        let saved = g(&self.saved_ns);
        format!(
            "{{\"lookups\":{},\"hits\":{},\"hit_bytes\":{},\"inserts\":{},\"insert_bytes\":{},\
             \"make_ms\":{},\"saved_ms\":{},\"entries\":{},\"bytes\":{},\"peak_bytes\":{},\
             \"dropped_dead\":{},\"dropped_old\":{},\"dropped_budget\":{},\"dropped_other\":{},\
             \"wasted\":{},\"wasted_bytes\":{},\"reuse\":[{}],\"saved_us_per_kib\":{:.1}}}",
            g(&self.lookups),
            g(&self.hits),
            g(&self.hit_bytes),
            g(&self.inserts),
            g(&self.insert_bytes),
            g(&self.make_ns) / 1_000_000,
            saved / 1_000_000,
            self.entries.load(Relaxed),
            bytes,
            self.peak_bytes.load(Relaxed),
            g(&self.dropped_dead),
            g(&self.dropped_old),
            g(&self.dropped_budget),
            g(&self.dropped_other),
            g(&self.wasted),
            g(&self.wasted_bytes),
            self.reuse
                .iter()
                .map(|r| r.load(Relaxed).to_string())
                .collect::<Vec<_>>()
                .join(","),
            if bytes == 0 {
                0.0
            } else {
                saved as f64 / 1000.0 / (bytes as f64 / 1024.0)
            },
        )
    }
}

#[derive(Clone, Copy)]
pub enum Why {
    Dead,
    Old,
    Budget,
    Other,
}

#[derive(Default)]
pub struct Stats {
    pub sections: CacheStats,
    pub heights: CacheStats,
    pub frames: CacheStats,
    /// Frames asked for while another thread was making them.
    pub frame_waits: AtomicU64,
    /// Compression: bodies, bytes in, bytes out, nanoseconds.
    pub compressions: AtomicU64,
    pub compress_in: AtomicU64,
    pub compress_out: AtomicU64,
    pub compress_ns: AtomicU64,
    /// Bytes the per-worker terrain caches hold now.
    pub worker_bytes: AtomicUsize,
    /// Batches seen, and how many ran with retention on.
    pub batches: AtomicU64,
    pub batches_retaining: AtomicU64,
    /// Guests seen at the last census, how many had their view overlap another's, queued bytes.
    pub guests: AtomicUsize,
    pub guests_overlapping: AtomicUsize,
    pub queued_bytes: AtomicUsize,
    pub peak_queued_bytes: AtomicUsize,
}

pub fn stats() -> &'static Stats {
    static STATS: OnceLock<Stats> = OnceLock::new();
    STATS.get_or_init(Stats::default)
}

/// The room the caches have when the policy names none: this much, and more for each player whose
/// view overlaps another's (measured: 25 players walking together want the whole of what
/// they share, about 65 MiB, and lose a tenth of a millisecond a tick at a quarter of it).
const BUDGET_BASE: usize = 32 << 20;
const BUDGET_PER_PLAYER: usize = 8 << 20;
const BUDGET_MAX: usize = 256 << 20;

/// Players whose views overlap another's, as of the last tick (`set_overlapping`).
static OVERLAPPING: AtomicUsize = AtomicUsize::new(0);

pub fn set_overlapping(players: usize) {
    OVERLAPPING.store(players, Relaxed);
}

/// The bytes the three caches may hold together now.
pub fn budget() -> usize {
    Policy::get().budget.unwrap_or_else(|| {
        (BUDGET_BASE + BUDGET_PER_PLAYER * OVERLAPPING.load(Relaxed)).min(BUDGET_MAX)
    })
}

/// The bytes the three caches hold together.
pub fn retained_bytes() -> usize {
    let s = stats();
    s.sections.bytes.load(Relaxed) + s.heights.bytes.load(Relaxed) + s.frames.bytes.load(Relaxed)
}

/// The statistics as one JSON object.
pub fn report() -> String {
    let s = stats();
    let g = |a: &AtomicU64| a.load(Relaxed);
    format!(
        "{{\"policy\":\"{:?}\",\"retaining\":{},\"retained_bytes\":{},\"sections\":{},\"heights\":{},\"frames\":{},\
         \"frame_waits\":{},\"compressions\":{},\"compress_in\":{},\"compress_out\":{},\"compress_ms\":{},\
         \"worker_bytes\":{},\"batches\":{},\"batches_retaining\":{},\"guests\":{},\"guests_overlapping\":{},\
         \"queued_bytes\":{},\"peak_queued_bytes\":{}}}",
        Policy::get().gate,
        retaining(),
        retained_bytes(),
        s.sections.json(),
        s.heights.json(),
        s.frames.json(),
        g(&s.frame_waits),
        g(&s.compressions),
        g(&s.compress_in),
        g(&s.compress_out),
        g(&s.compress_ns) / 1_000_000,
        s.worker_bytes.load(Relaxed),
        g(&s.batches),
        g(&s.batches_retaining),
        s.guests.load(Relaxed),
        s.guests_overlapping.load(Relaxed),
        s.queued_bytes.load(Relaxed),
        s.peak_queued_bytes.load(Relaxed),
    )
}

/// Log the statistics when `HORIZON_CHUNK_STATS` asks, at most every that many seconds.
pub fn log_if_due() {
    let every = Policy::get().stats_every;
    if every == 0 {
        return;
    }
    static LAST: AtomicU32 = AtomicU32::new(0);
    let now = now_ms();
    let last = LAST.load(Relaxed);
    if now.wrapping_sub(last) >= every * 1000
        && LAST.compare_exchange(last, now, Relaxed, Relaxed).is_ok()
    {
        log::info!("[chunk-cache] {}", report());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_overlap_when_their_squares_touch() {
        // Reach 10 each: centres up to 20 chunks apart share an edge column.
        assert!(areas_overlap((0, (0, 0), 10), (1, (20, 20), 10)));
        assert!(!areas_overlap((0, (0, 0), 10), (1, (21, 0), 10)));
        assert!(!areas_overlap((0, (0, 0), 10), (1, (0, -21), 10)));
        // A player's own areas do not count.
        assert!(!areas_overlap((3, (0, 0), 10), (3, (1, 1), 10)));
    }

    #[test]
    fn zones_are_the_columns_two_players_share() {
        let far = |i: usize| (i, (i as i32 * 1000, i as i32 * 1000), 10);
        let mut areas: Vec<_> = (0..20).map(far).collect();
        assert!(overlap_zones(&mut areas).is_empty());
        assert_eq!(overlapping_players(&areas), 0);
        areas.push((99, (7 * 1000 + 15, 7 * 1000 - 20), 10));
        let zones = overlap_zones(&mut areas);
        assert_eq!(overlapping_players(&areas), 2);
        // Player 7 sees x 6990..=7010 (chunks), player 99 sees 7005..=7025, z 6990..=7010 and 6970..=6990.
        assert_eq!(zones, [(7005, 6990, 7010, 6990)]);
        assert!(in_zones(&zones, (7005, 6990)) && in_zones(&zones, (7010, 6990)));
        assert!(!in_zones(&zones, (7004, 6990)) && !in_zones(&zones, (7005, 6991)));
        // Different reaches: the sweep uses the widest.
        let zones = overlap_zones(&mut [(0, (0, 0), 2), (1, (40, 0), 38), (2, (500, 0), 2)]);
        assert_eq!(zones, [(2, -2, 2, 2)]);
        assert!(overlap_zones(&mut [(0, (0, 0), 2), (1, (100, 0), 2)]).is_empty());
        // One player's two areas, side by side, share nothing with each other.
        assert!(overlap_zones(&mut [(0, (0, 0), 5), (0, (3, 0), 5)]).is_empty());
    }

    #[test]
    fn policy_tokens_override_the_design() {
        let p = Policy::parse("noframes,gate=guests,budget=8,second");
        assert!(!p.frames && p.sections && p.second_hit);
        assert_eq!((p.gate, p.budget), (Gate::Guests, Some(8 << 20)));
        let legacy = Policy::parse("legacy");
        assert!(legacy.legacy && legacy.gate == Gate::Guests && legacy.budget == Some(usize::MAX));
    }

    #[test]
    fn the_budget_grows_with_the_players_who_share_terrain() {
        if Policy::get().budget.is_some() {
            return;
        }
        set_overlapping(0);
        assert_eq!(budget(), 32 << 20);
        set_overlapping(25);
        assert_eq!(budget(), 232 << 20);
        set_overlapping(500);
        assert_eq!(budget(), 256 << 20);
        set_overlapping(0);
    }

    #[test]
    fn reuse_ages_fall_in_their_buckets() {
        assert_eq!(bucket(0), 0);
        assert_eq!(bucket(999), 1);
        assert_eq!(bucket(4_999), 2);
        assert_eq!(bucket(119_999), 4);
        assert_eq!(bucket(u32::MAX), 5);
    }
}
