//! A line in the log every few seconds while a world is open (Android): frames per second, the
//! average and worst frame, the chunks waiting to be meshed and drawn, the memory the game holds,
//! and how hot the phone runs (the system's thermal status, the battery's temperature, the
//! clocks the cores run at). A report of a game that slows down after a while then shows why:
//! the phone throttling, chunks piling up, or memory growing.
use std::time::{Duration, Instant};

/// How often a line is written.
const EVERY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct PerfLog {
    since: Option<Instant>,
    frames: u32,
    total: Duration,
    worst: Duration,
    /// Frames the renderer drew since the start, up to [`STARTED`].
    drawn: u32,
    /// The window's CPU time of drawn frames (ms, without the wait for the GPU) and their count.
    cpu_ms: f32,
    cpu_frames: u32,
    /// The window's GPU time (ms, the timer queries) and the frames it covers.
    gpu_ms: f32,
    gpu_frames: u32,
}

/// Frames drawn after which the launch counts as a good one (safe start's counter clears).
const STARTED: u32 = 120;

impl PerfLog {
    /// A drawn frame's CPU time and, where the GPU timer read it, GPU time, in ms.
    pub(super) fn times(&mut self, cpu: f32, gpu: Option<f32>) {
        self.cpu_ms += cpu;
        self.cpu_frames += 1;
        if let Some(gpu) = gpu {
            self.gpu_ms += gpu;
            self.gpu_frames += 1;
        }
    }

    /// The window's average CPU and GPU time per drawn frame, as `cpu 6.1 ms gpu 9.8 ms`.
    fn split(&self) -> String {
        let avg = |ms: f32, n: u32| if n == 0 { "?".to_owned() } else { format!("{:.1} ms", ms / n as f32) };
        format!("cpu {} gpu {}", avg(self.cpu_ms, self.cpu_frames), avg(self.gpu_ms, self.gpu_frames))
    }

    /// One frame of `elapsed`; `Some` with the window's numbers when a line is due.
    fn frame(&mut self, elapsed: Duration) -> Option<(f32, f32, f32, String)> {
        let now = Instant::now();
        let since = *self.since.get_or_insert(now);
        self.frames += 1;
        self.total += elapsed;
        self.worst = self.worst.max(elapsed);
        let span = now.duration_since(since);
        if span < EVERY {
            return None;
        }
        let fps = self.frames as f32 / span.as_secs_f32();
        let avg = self.total.as_secs_f32() * 1000.0 / self.frames.max(1) as f32;
        let worst = self.worst.as_secs_f32() * 1000.0;
        let split = self.split();
        *self = Self { since: Some(now), drawn: self.drawn, ..Self::default() };
        Some((fps, avg, worst, split))
    }
}

/// The game's resident memory in MiB (`/proc/self/statm`).
fn resident_mib() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: u64 = text.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * 4096 / (1024 * 1024))
}

/// Each core's current clock in MHz, the slowest and the fastest (`scaling_cur_freq`).
fn core_clocks() -> Option<(u64, u64)> {
    let clocks: Vec<u64> = (0..16)
        .filter_map(|cpu| {
            let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpufreq/scaling_cur_freq");
            std::fs::read_to_string(path).ok()?.trim().parse::<u64>().ok()
        })
        .map(|khz| khz / 1000)
        .collect();
    Some((*clocks.iter().min()?, *clocks.iter().max()?))
}

/// The renderer has drawn for a while: the launch-attempt file android_main.rs left
/// (HORIZON_LAUNCH_PENDING) goes, so the failed-launch count for safe start begins at 0 again.
fn launch_succeeded() {
    if let Some(pending) = std::env::var_os("HORIZON_LAUNCH_PENDING") {
        if std::fs::remove_file(&pending).is_ok() {
            log::info!("Horizon: started fine, failed-launch count reset");
        }
    }
}

impl super::Game<'_> {
    /// Once a frame, with the time since the last one.
    pub(super) fn perf_log_frame(&mut self, elapsed: Duration) {
        if self.perf_log.drawn < STARTED && self.renderer.is_some() {
            self.perf_log.drawn += 1;
            if self.perf_log.drawn == STARTED {
                launch_succeeded();
            }
        }
        if !cfg!(target_os = "android") || self.player.is_none() {
            return;
        }
        let Some((fps, avg, worst, split)) = self.perf_log.frame(elapsed) else {
            return;
        };
        let drawn = self.renderer.as_ref().map_or(0, |r| r.drawn_sections);
        let memory = resident_mib().map_or("?".to_owned(), |m| format!("{m} MiB"));
        let clocks = core_clocks().map_or("?".to_owned(), |(lo, hi)| format!("{lo}-{hi} MHz"));
        #[cfg(target_os = "android")]
        let (thermal, battery) = super::android_ime::thermal();
        #[cfg(not(target_os = "android"))]
        let (thermal, battery) = (-1, -1);
        let thermal = match thermal {
            0 => "none",
            1 => "light",
            2 => "moderate",
            3 => "severe",
            4 => "critical",
            5 => "emergency",
            6 => "shutdown",
            _ => "?",
        };
        let battery = if battery >= 0 { format!("{:.1} C", battery as f32 / 10.0) } else { "?".to_owned() };
        log::info!(
            "Horizon perf: {fps:.1} fps, frame {avg:.1} ms avg {worst:.0} ms worst ({split}), far tiles to upload {}, chunks to mesh {}, sections drawn {drawn}, render distance {}, memory {memory}, thermal {thermal}, battery {battery}, cores {clocks}",
            self.renderer.as_ref().map_or(0, |r| r.lods_pending()),
            self.streaming.pending(),
            self.settings.render_distance,
        );
        self.memory_guard();
    }

    /// Android kills a game that holds too much memory without a word (the crash report reads
    /// "signal 0"). Short of memory, the render distance steps down, 4 chunks a time, to 8.
    fn memory_guard(&mut self) {
        let Some((total, available)) = system_memory_mib() else {
            return;
        };
        let held = resident_mib().unwrap_or(0);
        let short = available * 100 < total * 12 || held * 100 > total * 50;
        if short {
            horizon_threads::release_free_memory();
        }
        // A 3 GB phone may go down to 4 chunks; one with more stops at 8.
        let floor = if total < 3584 { 4 } else { 8 };
        if !short || self.settings.render_distance <= floor {
            return;
        }
        let to = (self.settings.render_distance - 4).max(floor);
        log::warn!(
            "Horizon: memory short ({held} MiB held, {available} of {total} MiB free), render distance {} -> {to}",
            self.settings.render_distance
        );
        self.settings.render_distance = to;
        self.apply_settings();
        self.system_message(horizon_client::text::Text::translate(
            "horizon.memory.render_distance",
            &[horizon_client::text::Text::literal(to.to_string())],
        ));
    }
}

/// The phone's memory and what is free of it, in MiB (`/proc/meminfo`).
fn system_memory_mib() -> Option<(u64, u64)> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb = |key: &str| -> Option<u64> {
        let line = text.lines().find(|l| l.starts_with(key))?;
        line[key.len()..].split_whitespace().next()?.parse().ok()
    };
    Some((kb("MemTotal:")? / 1024, kb("MemAvailable:")? / 1024))
}
