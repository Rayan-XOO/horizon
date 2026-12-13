//! Scheduling hints for the game's threads and its allocator: the few OS calls
//! that the other crates, which forbid unsafe code, can't make themselves.

pub mod alloc_count;
pub mod allocator_stats;
/// The game window's boot screen, before wgpu's first frame paints over it.
#[cfg(target_os = "windows")]
pub mod boot_paint;
pub mod heap_census;
#[cfg(target_os = "linux")]
pub mod heap_sample;
pub mod jobs;
pub mod process_memory;
#[cfg(target_os = "linux")]
pub mod profile;
#[cfg(target_os = "linux")]
pub mod sampler;
pub mod stack_dump;
/// Alt+Space and a bare Alt never open the window's system menu, as in GLFW.
#[cfg(target_os = "windows")]
pub mod system_menu;
pub mod unwind;
pub mod work;

use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};

/// The worker threads the machine offers this process: `available_parallelism`'s
/// answer (its share of the cores — CPU affinity, a container's quota), resolved
/// once, since it doesn't change under a run and asking again on a later path
/// can only disagree with the pools already started. `HORIZON_WORKER_THREADS`
/// sets it instead, to cap every pool on a machine whose OS reports more cores
/// than a run should take; a value that isn't a positive number is ignored.
/// Each pool keeps its own share of the count (the streaming pool all but one,
/// far decoration a third of it).
pub fn worker_count() -> usize {
    static COUNT: OnceLock<usize> = OnceLock::new();
    *COUNT.get_or_init(|| {
        parse_worker_count(std::env::var("HORIZON_WORKER_THREADS").ok())
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
    })
}

/// `HORIZON_SERIAL_TICK=all`: every [`par_chunks_mut`] keeps its chunks on the
/// calling thread, in order — the serial reference a parallel phase of the
/// tick is checked against, tick by tick (#8158).
pub fn serial_tick_all() -> bool {
    static ALL: OnceLock<bool> = OnceLock::new();
    *ALL.get_or_init(|| {
        std::env::var("HORIZON_SERIAL_TICK").is_ok_and(|v| v.eq_ignore_ascii_case("all"))
    })
}

/// Runs `f` over `items` in chunks of `chunk`, in place. Helper threads take
/// the next chunk as they finish one under a scope, the calling thread working
/// too; a helper the system refuses to start leaves its chunks to the others,
/// and the calling thread does all of it at worst (the region writer's
/// `share_out` shape). A chunk runs on whatever thread takes it, so `f` must
/// not depend on the order; nothing is shared out while one chunk is the
/// whole slice, or while [`serial_tick_all`] holds the tick serial. The
/// thread-locals the tick relies on do not follow a helper: set them in `f`,
/// as `block_contact::in_level` wraps a level's own.
pub fn par_chunks_mut<T: Send>(items: &mut [T], chunk: usize, f: impl Fn(&mut [T]) + Send + Sync) {
    par_chunks_mut_with(items, chunk, f, !serial_tick_all());
}

/// [`par_chunks_mut`] with whether the work is shared out (its test).
pub fn par_chunks_mut_with<T: Send>(
    items: &mut [T],
    chunk: usize,
    f: impl Fn(&mut [T]) + Send + Sync,
    parallel: bool,
) {
    let chunk = chunk.max(1);
    let count = items.len().div_ceil(chunk);
    if !parallel || count < 2 {
        for slice in items.chunks_mut(chunk) {
            f(slice);
        }
        return;
    }
    // A helper takes a chunk whole, so no thread sees another's half of one;
    // the lock is only held while a chunk is taken, never while it runs.
    let pending: std::sync::Mutex<Vec<&mut [T]>> =
        std::sync::Mutex::new(items.chunks_mut(chunk).collect());
    let work = || {
        while let Some(slice) = pending.lock().unwrap_or_else(|e| e.into_inner()).pop() {
            f(slice);
        }
    };
    std::thread::scope(|scope| {
        let helpers = worker_count().saturating_sub(1).clamp(1, count - 1);
        let threads: Vec<_> = (0..helpers)
            .filter_map(|_| std::thread::Builder::new().spawn_scoped(scope, work).ok())
            .collect();
        work();
        for t in threads {
            t.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
        }
    });
}

#[cfg(test)]
mod par_chunks_tests {
    use super::par_chunks_mut_with;

    /// Every item is visited exactly once, in parallel and on the caller
    /// alone: each adds one to itself, whatever thread its chunk ran on.
    #[test]
    fn every_item_runs_once_shared_out_or_not() {
        for parallel in [true, false] {
            let mut items: Vec<usize> = (0..10_000).collect();
            par_chunks_mut_with(
                &mut items,
                16,
                |chunk| {
                    for i in chunk {
                        *i += 1;
                    }
                },
                parallel,
            );
            assert_eq!(items, (1..=10_000).collect::<Vec<_>>(), "{parallel}");
        }
    }

    /// A slice one chunk long never starts a helper, whichever way it is
    /// asked for.
    #[test]
    fn one_chunk_stays_whole() {
        let mut items = vec![0usize; 3];
        par_chunks_mut_with(
            &mut items,
            16,
            |chunk| {
                assert_eq!(chunk.len(), 3);
                for i in chunk {
                    *i = 7;
                }
            },
            true,
        );
        assert_eq!(items, vec![7, 7, 7]);
    }

    /// Scheduler capacities (`cpu_capacity`) of real chips: little cores are
    /// left out, an all-big-core chip has none to leave out.
    #[test]
    fn little_cores_are_told_apart_by_capacity() {
        let caps = |v: &[u64]| v.iter().copied().enumerate().collect::<Vec<_>>();
        // Dimensity 9300: 4x A720, 3x X4, 1x X4 prime. No little cores.
        assert_eq!(super::non_little(&caps(&[600, 600, 600, 600, 924, 924, 924, 1024])), None);
        // Snapdragon 8 Gen 3: 2x A520, 3x A720 @3.0, 2x A720 @3.15, 1x X4.
        assert_eq!(
            super::non_little(&caps(&[257, 257, 810, 810, 810, 851, 851, 1024])),
            Some(vec![2, 3, 4, 5, 6, 7])
        );
        // Helio G99: 6x A55, 2x A76: the two big ones, as before.
        assert_eq!(super::non_little(&caps(&[284, 284, 284, 284, 284, 284, 1024, 1024])), Some(vec![6, 7]));
        // One kind only.
        assert_eq!(super::non_little(&caps(&[1024, 1024, 1024, 1024])), None);
        assert_eq!(super::non_little(&[]), None);
    }
}

/// The chunk worker pool's automatic size (`jobs::default_threads`, Graphics > Worker
/// threads on Auto): every core but one, as vanilla's `Util.maxAllowedExecutorThreads`,
/// counting on Apple silicon only its performance cores. Its efficiency cores are slower,
/// and workers there kept the render and server threads waiting for a performance core: on
/// a base M4 (4 performance and 6 efficiency cores) a fast flight's p99 frame went from
/// 20 ms with 9 workers to 7 ms with 3 (#11294).
pub fn default_workers() -> usize {
    workers_for(worker_count(), performance_cores)
}

/// [`default_workers`] for `cores` cores, of which `performance` (asked only here, the
/// sysctl) are performance cores where the machine tells them apart (`None` elsewhere):
/// one less than the smaller count, at least 1.
fn workers_for(cores: usize, performance: impl FnOnce() -> Option<usize>) -> usize {
    let fast = performance().filter(|&n| n > 0).unwrap_or(cores);
    cores.min(fast).saturating_sub(1).max(1)
}

/// The machine's performance cores:
/// - on Apple silicon via `hw.perflevel0.physicalcpu`
/// - on Linux by comparing max frequencies in `/sys/devices/system/cpu/cpu*/cpufreq/cpuinfo_max_freq`
///   (Intel Alder Lake, Raptor Lake, Meteor Lake, big.LITTLE ARM)
#[cfg(target_vendor = "apple")]
fn performance_cores() -> Option<usize> {
    let mut count: libc::c_int = 0;
    let mut size = std::mem::size_of::<libc::c_int>();
    // SAFETY: a NUL-terminated name; `count` and `size` are live locals of the size passed.
    let read = unsafe {
        libc::sysctlbyname(
            c"hw.perflevel0.physicalcpu".as_ptr(),
            (&raw mut count).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (read == 0 && count > 0).then_some(count as usize)
}

/// Android phones mix core kinds too (big.LITTLE: a prime core, a few big ones and
/// several little ones). The kernel names each core's top clock in cpufreq; the cores
/// above the slowest kind count, as Apple's performance cores do. `None` where every
/// core is the same kind or cpufreq isn't readable.
#[cfg(target_os = "android")]
fn performance_cores() -> Option<usize> {
    let fast = fast_cpus()?;
    Some(fast.len())
}

#[cfg(target_os = "linux")]
fn performance_cores() -> Option<usize> {
    // Read max frequencies across CPUs from sysfs
    let mut max_freq = 0u64;
    let mut freqs = Vec::new();
    let mut cpu_idx = 0;
    loop {
        let path = format!("/sys/devices/system/cpu/cpu{cpu_idx}/cpufreq/cpuinfo_max_freq");
        match std::fs::read_to_string(path) {
            Ok(content) => {
                if let Ok(freq) = content.trim().parse::<u64>() {
                    max_freq = max_freq.max(freq);
                    freqs.push(freq);
                }
                cpu_idx += 1;
            }
            Err(_) => break,
        }
    }

    if freqs.is_empty() {
        return None;
    }

    // Check if there is frequency disparity indicating asymmetric cores (hybrid architecture)
    let min_freq = *freqs.iter().min()?;
    if min_freq < max_freq {
        // Count performance cores (within 5% of max frequency)
        let threshold = max_freq.saturating_sub(max_freq / 20);
        let p_threads = freqs.iter().filter(|&&f| f >= threshold).count();
        if p_threads > 0 && p_threads < freqs.len() {
            return Some(p_threads);
        }
    }
    None
}

#[cfg(not(any(target_vendor = "apple", target_os = "linux", target_os = "android")))]
fn performance_cores() -> Option<usize> {
    None
}

/// Each core's top clock in kHz (`cpuinfo_max_freq`), by core number.
#[cfg(target_os = "android")]
fn cpu_max_freqs() -> Vec<(usize, u64)> {
    (0..32)
        .filter_map(|cpu| {
            let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpufreq/cpuinfo_max_freq");
            let khz = std::fs::read_to_string(path).ok()?.trim().parse().ok()?;
            Some((cpu, khz))
        })
        .collect()
}

/// Each core's capacity as the kernel's scheduler rates it (`cpu_capacity`, the
/// fastest core is 1024), by core number. Empty where the kernel doesn't say.
#[cfg(target_os = "android")]
fn cpu_capacities() -> Vec<(usize, u64)> {
    (0..32)
        .filter_map(|cpu| {
            let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpu_capacity");
            let cap = std::fs::read_to_string(path).ok()?.trim().parse().ok()?;
            Some((cpu, cap))
        })
        .collect()
}

/// The cores that are not little ones, by scheduler capacity: a core under
/// [`LITTLE_SHARE`] of the strongest is a little core (Cortex-A55, A510, A520).
/// `None` when no core is little: on an all-big-core chip such as Dimensity
/// 9300/9400 (four X4/X925 and four A720) the A720s are big cores too, and
/// counting only the top four by clock kept the whole game on four of eight
/// strong cores.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn non_little(caps: &[(usize, u64)]) -> Option<Vec<usize>> {
    let strongest = caps.iter().map(|c| c.1).max()?;
    let big: Vec<usize> = caps
        .iter()
        .filter(|c| c.1 * 100 >= strongest * LITTLE_SHARE)
        .map(|c| c.0)
        .collect();
    (!big.is_empty() && big.len() < caps.len()).then_some(big)
}

/// Percent of the strongest core's capacity under which a core is a little one.
const LITTLE_SHARE: u64 = 45;

/// The cores faster than the slowest kind, when there is more than one kind:
/// by scheduler capacity where the kernel gives it, else by top clock.
#[cfg(target_os = "android")]
fn fast_cpus() -> Option<Vec<usize>> {
    static FAST: OnceLock<Option<Vec<usize>>> = OnceLock::new();
    FAST.get_or_init(|| {
        let caps = cpu_capacities();
        if caps.len() > 1 && caps.iter().any(|c| c.1 > 0) {
            return non_little(&caps);
        }
        let freqs = cpu_max_freqs();
        let slowest = freqs.iter().map(|f| f.1).min()?;
        let fast: Vec<usize> = freqs.iter().filter(|f| f.1 > slowest).map(|f| f.0).collect();
        (!fast.is_empty()).then_some(fast)
    })
    .clone()
}

/// `Some(n)` when `value` names a positive count (`" 4 "` counts; `"0"`,
/// `"lots"`, a missing variable don't).
fn parse_worker_count(value: Option<String>) -> Option<usize> {
    value?.trim().parse().ok().filter(|&n| n > 0)
}

/// Ask the OS to run the calling thread ahead of the process's other
/// threads, as vanilla's `MinecraftServer.spin` does for its server thread
/// (`Thread.setPriority(8)` when there are more than four processors), so
/// world generation and chunk encoding on every other core don't hold a tick
/// back (the client asks the same for its render thread, so they don't hold
/// a frame back either): user-interactive quality of service on macOS,
/// above-normal priority on Windows. Nothing elsewhere: Linux lets an
/// unprivileged thread lower its priority but not raise it (and the JVM
/// leaves it there too). Whether the OS took it.
pub fn favour_current() -> bool {
    if std::thread::available_parallelism().map_or(1, |n| n.get()) <= 4 {
        return false;
    }
    #[cfg(target_os = "android")]
    if !android_room_for_all() {
        // Two big cores (Helio G85/G88/G99, Snapdragon 6xx/7xx, Exynos 850...): the render,
        // server, network and chunk threads all pinned to them fought over two cores while six
        // little ones idled, and a frame waited behind world generation (40 fps falling to 15
        // once chunks started to load). Only the render thread keeps the big cores there.
        return false;
    }
    favour()
}

/// The render thread: on the fast cores wherever there are fast cores.
pub fn favour_render_thread() -> bool {
    if std::thread::available_parallelism().map_or(1, |n| n.get()) <= 4 {
        return false;
    }
    favour()
}

/// Enough fast cores that every favoured thread (render, server, network, chunk decoders) can
/// stay on them without queueing behind each other.
#[cfg(target_os = "android")]
fn android_room_for_all() -> bool {
    fast_cpus().is_some_and(|fast| fast.len() >= 4)
}

/// How many of the cores are the fast kind, `None` where they are all one kind (for the log).
pub fn fast_core_count() -> Option<usize> {
    #[cfg(target_os = "android")]
    {
        fast_cpus().map(|f| f.len())
    }
    #[cfg(not(target_os = "android"))]
    {
        performance_cores()
    }
}

#[cfg(target_vendor = "apple")]
fn favour() -> bool {
    // SAFETY: sets the calling thread's own QoS class; no pointers.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0) == 0
    }
}

#[cfg(windows)]
fn favour() -> bool {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL,
    };
    // SAFETY: GetCurrentThread's pseudo handle needs no closing.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) != 0 }
}

/// Android lets an app raise its own threads to `THREAD_PRIORITY_DISPLAY` (nice -4),
/// and its scheduler (EAS) already moves a busy thread to a big core. Pinning the
/// thread with `sched_setaffinity` instead was inherited by every thread it spawned
/// (chunk, light and mesh workers), so the whole game ran on the "fast" cores only:
/// 6 of 10 on Exynos 2400 (F3 said "CPU: 6x"), 4 of 8 on Dimensity 9300/9400.
#[cfg(target_os = "android")]
fn favour() -> bool {
    // SAFETY: no pointers; on Linux who = 0 with PRIO_PROCESS is the calling thread.
    unsafe { libc::setpriority(libc::PRIO_PROCESS as _, 0, -4) == 0 }
}

#[cfg(not(any(target_vendor = "apple", windows, target_os = "android")))]
fn favour() -> bool {
    false
}

/// The CPU time the calling thread has used, where only an OS call gives it
/// precisely. Windows counts it exactly only in cycles of the time-stamp
/// counter (`QueryThreadCycleTime`; `GetThreadTimes` moves in scheduler ticks
/// of ~15.6 ms), so the counter's rate is measured once against the wall
/// clock and cycles convert to time. `None` elsewhere: unix callers read
/// `CLOCK_THREAD_CPUTIME_ID` themselves.
#[cfg(all(windows, target_arch = "x86_64"))]
pub fn thread_cpu() -> Option<std::time::Duration> {
    use std::{
        sync::OnceLock,
        time::{Duration, Instant},
    };
    use windows_sys::Win32::System::{
        Threading::GetCurrentThread, WindowsProgramming::QueryThreadCycleTime,
    };
    // Time-stamp counter cycles per nanosecond.
    static RATE: OnceLock<f64> = OnceLock::new();
    let rate = *RATE.get_or_init(|| {
        // SAFETY: RDTSC has no preconditions on x86_64.
        let tsc = || unsafe { core::arch::x86_64::_rdtsc() };
        let (wall, start) = (Instant::now(), tsc());
        std::thread::sleep(Duration::from_millis(20));
        (tsc() - start) as f64 / wall.elapsed().as_nanos() as f64
    });
    let mut cycles = 0;
    // SAFETY: GetCurrentThread's pseudo handle needs no closing; a valid out pointer.
    if unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut cycles) } == 0 {
        return None;
    }
    Some(Duration::from_nanos((cycles as f64 / rate) as u64))
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
pub fn thread_cpu() -> Option<std::time::Duration> {
    None
}

/// Clones the file or the whole folder `from` as `to`, which must not exist, in one call
/// that shares the data (APFS `clonefile`, folders included). `Unsupported` where there is
/// no such call: the caller copies the files itself.
pub fn clone_tree(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    #[cfg(target_vendor = "apple")]
    {
        use std::os::unix::ffi::OsStrExt;
        let path = |p: &std::path::Path| {
            std::ffi::CString::new(p.as_os_str().as_bytes())
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))
        };
        let (from, to) = (path(from)?, path(to)?);
        // SAFETY: both paths are NUL-terminated strings that outlive the call.
        if unsafe { libc::clonefile(from.as_ptr(), to.as_ptr(), 0) } == 0 {
            return Ok(());
        }
        Err(std::io::Error::last_os_error())
    }
    #[cfg(not(target_vendor = "apple"))]
    {
        let _ = (from, to);
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

/// Set once as the game starts, before its helper threads do: they then go
/// behind the server thread and the render thread (`behind_server`).
static HELPERS_BEHIND: AtomicBool = AtomicBool::new(false);

/// How many nice levels a helper thread goes below the process on Linux and Android.
#[cfg(any(target_os = "linux", target_os = "android"))]
const BEHIND: i32 = 10;

/// From now on, the helper threads that call `behind_server` as they start
/// go behind the server thread (a dedicated server's or single player's)
/// and the render thread. Call it before they start.
pub fn put_helpers_behind() {
    HELPERS_BEHIND.store(true, Ordering::Relaxed);
}

/// Called by a helper thread as it starts (world generation, lighting and
/// meshing, a connection's packet writer): work no tick or frame waits for.
/// Once `put_helpers_behind` was called, on Linux and Android, where the server and
/// render threads can't be raised (`favour_current`), the helper lowers
/// itself instead, which an unprivileged thread may: 10 nice levels below
/// the process, or, where nice runs out (a game started under nice 10 or
/// more), the idle class, which runs the thread only when no ordinary thread
/// wants its core. A tick or a frame then gets a core when it starts instead
/// of waiting behind them. Nothing elsewhere. Whether the OS took it.
pub fn behind_server() -> bool {
    HELPERS_BEHIND.load(Ordering::Relaxed) && behind()
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn behind() -> bool {
    // SAFETY: these read and set the calling thread's own nice value or
    // policy (who 0, pid 0 is the calling thread on Linux and Android); `param` lives
    // across the call.
    unsafe {
        let nice = libc::getpriority(libc::PRIO_PROCESS as _, 0);
        if nice + BEHIND <= 19 {
            libc::setpriority(libc::PRIO_PROCESS as _, 0, nice + BEHIND) == 0
        } else {
            let param = libc::sched_param { sched_priority: 0 };
            libc::sched_setscheduler(0, libc::SCHED_IDLE, &param) == 0
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn behind() -> bool {
    false
}

/// Called by a far terrain thread as it starts (sampling, meshing and decorating
/// distant tiles): work the near chunks, the ticks and the frames must never
/// wait behind. On Linux and Android that is `behind_server`. On macOS and
/// Windows, where `behind_server` changes nothing, the thread lowers itself one
/// step: utility quality of service on macOS (background would throttle it to a
/// crawl on battery) and below-normal priority on Windows, so the helpers that
/// mesh and light the chunks around the player go first. Whether the OS took it.
pub fn far_terrain_current() -> bool {
    far()
}

#[cfg(not(any(target_vendor = "apple", windows, target_os = "android")))]
fn far() -> bool {
    behind_server()
}

/// On Android a lower nice value doesn't keep a thread off the fast cores: the scheduler
/// (EAS) places threads by how busy they are, so the far terrain's always-busy threads took
/// the prime and big cores (an S24 FE's Exynos 2400e: "Far terrain" on the prime core half
/// the time) while the render thread, which waits on the GPU part of each frame, ran on the
/// middle cores. With `HORIZON_FAR_CORES=slow` a far thread keeps off the two fastest core
/// clusters where a phone has three or more; the threads it starts inherit that.
#[cfg(target_os = "android")]
fn far() -> bool {
    if std::env::var("HORIZON_FAR_CORES").as_deref() == Ok("slow") {
        off_fastest_clusters();
    }
    behind_server()
}

/// Limits the calling thread to the cores outside the two fastest clusters (by
/// `cpuinfo_max_freq`), where there are three clusters or more. Whether it was set.
#[cfg(target_os = "android")]
fn off_fastest_clusters() -> bool {
    let max: Vec<(usize, u64)> = (0..32)
        .filter_map(|cpu| {
            let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpufreq/cpuinfo_max_freq");
            Some((cpu, std::fs::read_to_string(path).ok()?.trim().parse::<u64>().ok()?))
        })
        .collect();
    let mut clusters: Vec<u64> = max.iter().map(|&(_, f)| f).collect();
    clusters.sort_unstable();
    clusters.dedup();
    if clusters.len() < 3 {
        return false;
    }
    let cutoff = clusters[clusters.len() - 2];
    // SAFETY: a zeroed cpu_set_t is an empty set; CPU_SET writes inside it; the set lives
    // across sched_setaffinity, whose pid 0 is the calling thread.
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        for &(cpu, f) in &max {
            if f < cutoff {
                libc::CPU_SET(cpu, &mut set);
            }
        }
        libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set) == 0
    }
}

#[cfg(target_vendor = "apple")]
fn far() -> bool {
    // SAFETY: sets the calling thread's own QoS class; no pointers.
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0) == 0 }
}

#[cfg(windows)]
fn far() -> bool {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
    };
    // SAFETY: GetCurrentThread's pseudo handle needs no closing.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) != 0 }
}

/// For a far terrain thread that `far_terrain_current` lowered: behind the
/// near terrain while it loads (`behind`), and back to the default once it
/// is in. Kept at utility quality of service for good, macOS ran the far
/// terrain on the efficiency cores long after the near chunks were in, and
/// it took minutes to settle. On Linux and Android an unprivileged thread
/// can't raise its priority again: it stays behind (`behind_server`), as it
/// always has there, and this changes nothing. Whether the OS took it.
#[cfg(any(target_vendor = "apple", windows))]
pub fn far_terrain_behind(behind: bool) -> bool {
    // Both set the class or priority outright: calling again is harmless.
    if behind { far() } else { far_back() }
}

#[cfg(not(any(target_vendor = "apple", windows)))]
pub fn far_terrain_behind(_behind: bool) -> bool {
    false
}

#[cfg(target_vendor = "apple")]
fn far_back() -> bool {
    // SAFETY: sets the calling thread's own QoS class; no pointers.
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_DEFAULT, 0) == 0 }
}

#[cfg(windows)]
fn far_back() -> bool {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_NORMAL,
    };
    // SAFETY: GetCurrentThread's pseudo handle needs no closing.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_NORMAL) != 0 }
}

/// Run the calling thread only on a core nothing else wants: work that may
/// take seconds and that nothing waits for yet (the stronghold rings while a
/// world opens). The idle class on Linux, background quality of service on
/// macOS, idle priority on Windows. Whether the OS took it.
pub fn idle_current() -> bool {
    idle()
}

#[cfg(target_os = "linux")]
fn idle() -> bool {
    let param = libc::sched_param { sched_priority: 0 };
    // SAFETY: sets the calling thread's own policy (pid 0); `param` lives
    // across the call.
    unsafe { libc::sched_setscheduler(0, libc::SCHED_IDLE, &param) == 0 }
}

#[cfg(target_vendor = "apple")]
fn idle() -> bool {
    // SAFETY: sets the calling thread's own QoS class; no pointers.
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_BACKGROUND, 0) == 0 }
}

#[cfg(windows)]
fn idle() -> bool {
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_IDLE,
    };
    // SAFETY: GetCurrentThread's pseudo handle needs no closing.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_IDLE) != 0 }
}

#[cfg(not(any(target_os = "linux", target_vendor = "apple", windows)))]
fn idle() -> bool {
    false
}

/// How many stop requests (Ctrl-C, SIGTERM, SIGHUP) arrived since `catch_stop_signals`.
pub fn stop_requests() -> u32 {
    STOP_REQUESTS.load(std::sync::atomic::Ordering::SeqCst)
}

static STOP_REQUESTS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Count stop requests from outside instead of dying on them: vanilla's "Client Shutdown Thread"
/// (`Main.java`) halts the integrated server when the JVM shuts down, and the JVM does that on
/// these signals, so a killed game still saves. The caller's event loop turns the first request
/// into a normal quit; a second one (the save is stuck) ends the process at once.
#[cfg(any(target_vendor = "apple", target_os = "linux", target_os = "android"))]
pub fn catch_stop_signals() {
    extern "C" fn handle(_: libc::c_int) {
        if STOP_REQUESTS.fetch_add(1, Ordering::SeqCst) >= 1 {
            // SAFETY: _exit is async-signal-safe; 130 is the shell's code for a Ctrl-C death.
            unsafe { libc::_exit(130) }
        }
    }
    let handler = handle as extern "C" fn(libc::c_int);
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: the handler only touches an atomic and calls _exit, both async-signal-safe.
        unsafe {
            // A signal ignored from the start stays ignored, as the JVM leaves it (`nohup`'s SIGHUP:
            // a server started that way outlives its terminal).
            if libc::signal(signal, handler as libc::sighandler_t) == libc::SIG_IGN {
                libc::signal(signal, libc::SIG_IGN);
            }
        }
    }
}

/// Windows and the other systems keep their default: a closed window is a `CloseRequested`.
#[cfg(not(any(target_vendor = "apple", target_os = "linux", target_os = "android")))]
pub fn catch_stop_signals() {}

/// The game's global allocator (`#[global_allocator]` in its `main.rs`).
/// World generation, meshing and the tick allocate and free small blocks on
/// every worker at once; the system heaps serialise them (Windows' heap was
/// 16% of a chunk's generation time), mimalloc keeps a heap per thread.
/// On Linux it samples allocations while a capture runs (`heap_sample`).
#[cfg(target_os = "linux")]
pub type Allocator = heap_sample::SamplingAllocator;
#[cfg(not(target_os = "linux"))]
pub type Allocator = mimalloc::MiMalloc;
/// The game's mimalloc allocator.
pub const ALLOCATOR: Allocator = Allocator {};

/// The game's global allocator: the census, else counting mimalloc, else [`Allocator`].
#[cfg(feature = "alloc-census")]
pub type GameAllocator = heap_census::CensusAllocator;
#[cfg(all(feature = "alloc-count", not(feature = "alloc-census")))]
pub type GameAllocator = alloc_count::CountingAllocator;
#[cfg(not(feature = "alloc-count"))]
pub type GameAllocator = Allocator;
/// The value of [`GameAllocator`].
pub const GAME_ALLOCATOR: GameAllocator = GameAllocator {};

/// The global allocator of a build with the `alloc-census` feature: live
/// heap bytes by startup step and thread, for `horizon-ctl memory`.
pub use heap_census::CensusAllocator;
/// Whether this build counts the heap by tag (feature `alloc-census`).
pub const HEAP_CENSUS: bool = cfg!(feature = "alloc-census");
/// Tag the calling thread's allocations `name` while the guard lives, in a
/// build that counts the heap ([`HEAP_CENSUS`]); nothing otherwise.
#[inline]
pub fn heap_tag(name: &'static str) -> Option<heap_census::Tag> {
    HEAP_CENSUS.then(|| heap_census::tag(name))
}

/// `mi_option_purge_delay` in mimalloc.h (index 15 in v2 and v3); the bindings
/// don't name it.
const PURGE_DELAY: libmimalloc_sys::mi_option_t = 15;

/// Set the allocator up, first thing in `main`: free pages go back to the OS
/// at once instead of a second later. With mimalloc's delay the game held a
/// quarter more memory than with the system heap; without it a few percent,
/// and generation keeps most of its speed-up.
pub fn configure_allocator() {
    // SAFETY: sets one integer option, which mimalloc reads at each purge.
    unsafe {
        libmimalloc_sys::mi_option_set(PURGE_DELAY, 0);
    }
}

/// The bytes the allocator has committed now and at its peak (mimalloc's
/// process info), for `horizon-ctl memory`.
pub fn allocator_commit() -> (usize, usize) {
    let mut info = [0usize; 8];
    let [
        elapsed,
        user,
        system,
        rss,
        peak_rss,
        commit,
        peak_commit,
        faults,
    ] = &mut info;
    // SAFETY: writes eight integers through pointers to them.
    unsafe {
        libmimalloc_sys::mi_process_info(
            elapsed,
            user,
            system,
            rss,
            peak_rss,
            commit,
            peak_commit,
            faults,
        );
    }
    (info[5], info[6])
}

/// Give back to the OS the memory the allocator holds free, after something
/// large was dropped: mimalloc's free pages, then the system heap's, which
/// native libraries still use: glibc keeps freed pages in the arena of the
/// thread that allocated them, and macOS in its zones until memory runs short.
pub fn release_free_memory() {
    // SAFETY: frees only pages no allocation uses (this thread's heap, shared arenas).
    unsafe {
        libmimalloc_sys::mi_collect(true);
    }
    release();
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn release() {
    // SAFETY: returns free heap pages of every arena to the OS; no live
    // allocation moves.
    unsafe {
        libc::malloc_trim(0);
    }
}

#[cfg(target_vendor = "apple")]
fn release() {
    unsafe extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
    }
    // SAFETY: a null zone means every zone and a goal of 0 as much as it can;
    // it frees only pages no allocation uses.
    unsafe {
        malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
    }
}

/// Android's heap (scudo) kept what a big load freed: the parse peaks of the worldgen bundle
/// and the resources stayed with the game, and a 3 GB phone (Galaxy S6) swapped the rest of
/// it out until Android killed it.
#[cfg(target_os = "android")]
fn release() {
    unsafe extern "C" {
        fn mallopt(param: libc::c_int, value: libc::c_int) -> libc::c_int;
    }
    // M_PURGE_ALL (-104, Android 14) also empties scudo's caches; older systems know
    // M_PURGE (-101) only. Both return 1 when done.
    // SAFETY: mallopt takes two ints and only tunes or purges the heap.
    unsafe {
        if mallopt(-104, 0) != 1 {
            mallopt(-101, 0);
        }
    }
}

#[cfg(not(any(
    all(target_os = "linux", target_env = "gnu"),
    target_vendor = "apple",
    target_os = "android"
)))]
fn release() {}

/// The REPARSE_DATA_BUFFER of a mount point naming `name` (UTF-16, `\??\` prefixed). The length
/// fields are 16 bits: a name too long for them is an error, so the caller copies instead.
#[cfg(windows)]
fn mount_point_buffer(name: &[u16]) -> std::io::Result<Vec<u8>> {
    const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
    let too_long = || std::io::Error::from(std::io::ErrorKind::InvalidInput);
    let name_bytes = u16::try_from(name.len() * 2).map_err(|_| too_long())?;
    // Substitute name, its NUL, then an empty print name and its NUL.
    let print_offset = name_bytes.checked_add(2).ok_or_else(too_long)?;
    let data_len = name_bytes.checked_add(12).ok_or_else(too_long)?;
    let mut buffer = Vec::with_capacity(16 + name.len() * 2 + 4);
    buffer.extend(IO_REPARSE_TAG_MOUNT_POINT.to_le_bytes());
    buffer.extend(data_len.to_le_bytes());
    buffer.extend(0u16.to_le_bytes());
    buffer.extend(0u16.to_le_bytes());
    buffer.extend(name_bytes.to_le_bytes());
    buffer.extend(print_offset.to_le_bytes());
    buffer.extend(0u16.to_le_bytes());
    buffer.extend(name.iter().flat_map(|c| c.to_le_bytes()));
    buffer.extend([0; 4]);
    Ok(buffer)
}

/// A directory junction, which Windows creates without privileges (a directory symlink needs
/// developer mode): the resource pack overlay links its untouched directories with them.
#[cfg(windows)]
pub fn junction(target: &std::path::Path, at: &std::path::Path) -> std::io::Result<()> {
    // What `mklink /J` does, without its ~100 ms `cmd` process per directory: an empty
    // directory given a mount point reparse point (REPARSE_DATA_BUFFER) naming the target.
    use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle};
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const FSCTL_SET_REPARSE_POINT: u32 = 0x0009_00A4;
    let target = std::path::absolute(target)?;
    let target = target.as_os_str().to_string_lossy();
    let target = target.strip_prefix(r"\\?\").unwrap_or(&target);
    let name: Vec<u16> = std::ffi::OsStr::new(&format!(r"\??\{target}"))
        .encode_wide()
        .collect();
    let buffer = mount_point_buffer(&name)?;
    std::fs::create_dir(at)?;
    let set = std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(at)
        .and_then(|dir| {
            let mut returned = 0;
            // SAFETY: a live directory handle, and `buffer` outlives the call.
            let ok = unsafe {
                windows_sys::Win32::System::IO::DeviceIoControl(
                    dir.as_raw_handle(),
                    FSCTL_SET_REPARSE_POINT,
                    buffer.as_ptr().cast(),
                    buffer.len() as u32,
                    std::ptr::null_mut(),
                    0,
                    &mut returned,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    if set.is_err() {
        let _ = std::fs::remove_dir(at);
    }
    set
}

/// Keep this process's standard handles out of the processes it starts. Windows hands a child
/// every inheritable handle of its parent, not only the three standard handles it is given
/// (CreateProcessW with bInheritHandles, as `std::process::Command` starts it). horizon-ctl's own
/// standard handles are inheritable when its caller gave it pipes (a script that reads its output,
/// an MCP client), so the game it launches would hold the caller's pipe open for its whole life and
/// the caller, waiting for the end of horizon-ctl's output, would wait until the game quits. A
/// child given `Stdio::inherit()` still gets them: `Command` duplicates the handles it passes.
/// Unix needs none of this: a child's 0-2 are replaced and the rest are close-on-exec.
#[cfg(windows)]
pub fn keep_stdio_from_children() {
    use windows_sys::Win32::Foundation::{
        HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, SetHandleInformation,
    };
    use windows_sys::Win32::System::Console::{
        GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };
    for which in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
        // SAFETY: GetStdHandle has no preconditions; SetHandleInformation only gets a handle this
        // process holds, and when it fails (no console, a pseudo-handle) the handle stays as it was.
        unsafe {
            let handle = GetStdHandle(which);
            if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
                SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// Without `HORIZON_WORKER_THREADS`, the count is the machine's.
    #[test]
    fn worker_count_defaults_to_the_machine() {
        if std::env::var_os("HORIZON_WORKER_THREADS").is_some() {
            return;
        }
        let machine = std::thread::available_parallelism().map_or(1, |n| n.get());
        assert_eq!(super::worker_count(), machine);
    }

    /// The pool leaves a core, counting only the performance cores where the machine has them.
    #[test]
    fn default_workers_count_performance_cores() {
        use super::workers_for;
        // Apple silicon: base M4 (4 + 6), M1 (4 + 4), M4 Pro (10 + 4).
        assert_eq!(workers_for(10, || Some(4)), 3);
        assert_eq!(workers_for(8, || Some(4)), 3);
        assert_eq!(workers_for(14, || Some(10)), 9);
        // HORIZON_WORKER_THREADS below the performance cores still caps the pool.
        assert_eq!(workers_for(4, || Some(10)), 3);
        // Everywhere else (and a sysctl that answers nothing): every core but one, as before.
        assert_eq!(workers_for(12, || None), 11);
        assert_eq!(workers_for(14, || Some(0)), 13);
        // Never fewer than one worker.
        assert_eq!(workers_for(1, || None), 1);
        assert_eq!(workers_for(2, || Some(1)), 1);
    }

    /// Platforms without asymmetric core detection (Windows, etc.) are unchanged: the count is the one the pool always had.
    #[test]
    fn default_workers_are_unchanged_on_uniform_systems() {
        let before = super::worker_count().saturating_sub(1).max(1);
        if cfg!(any(target_vendor = "apple", target_os = "linux")) {
            assert!((1..=before).contains(&super::default_workers()));
        } else {
            assert_eq!(super::performance_cores(), None);
            assert_eq!(super::default_workers(), before);
        }
    }

    /// Only a positive number overrides the machine's count.
    #[test]
    fn worker_count_override_parses() {
        for (value, parsed) in [
            (None, None),
            (Some("4"), Some(4)),
            (Some(" 4 "), Some(4)),
            (Some("0"), None),
            (Some("-2"), None),
            (Some("lots"), None),
            (Some(""), None),
        ] {
            assert_eq!(super::parse_worker_count(value.map(String::from)), parsed);
        }
    }

    /// After it, this process's standard output is no longer handed to the processes it starts.
    #[cfg(windows)]
    #[test]
    fn standard_handles_stay_out_of_children() {
        use windows_sys::Win32::Foundation::{
            GetHandleInformation, HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE,
        };
        use windows_sys::Win32::System::Console::{GetStdHandle, STD_OUTPUT_HANDLE};
        super::keep_stdio_from_children();
        // SAFETY: reads the flags of this process's own standard output handle.
        unsafe {
            let handle = GetStdHandle(STD_OUTPUT_HANDLE);
            let mut flags = 0;
            if !handle.is_null()
                && handle != INVALID_HANDLE_VALUE
                && GetHandleInformation(handle, &mut flags) != 0
            {
                assert_eq!(flags & HANDLE_FLAG_INHERIT, 0);
            }
        }
    }

    /// The hint holds on the platforms that take it.
    #[test]
    fn favouring_a_thread_takes_where_the_os_allows_it() {
        let took = std::thread::spawn(super::favour).join().unwrap();
        assert_eq!(took, cfg!(any(target_vendor = "apple", windows)));
        #[cfg(target_vendor = "apple")]
        std::thread::spawn(|| {
            assert!(super::favour());
            let mut class = libc::qos_class_t::QOS_CLASS_UNSPECIFIED;
            let mut relative = 0;
            // SAFETY: reads the calling thread's own QoS class into locals.
            let read = unsafe {
                libc::pthread_get_qos_class_np(libc::pthread_self(), &mut class, &mut relative)
            };
            assert_eq!(read, 0);
            assert!(matches!(
                class,
                libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE
            ));
        })
        .join()
        .unwrap();
    }

    /// A helper goes behind only once a dedicated server asks for it, and
    /// then, on Linux and Android, 10 nice levels below the process or in the idle class.
    #[test]
    fn helpers_go_behind_only_when_asked() {
        assert!(!std::thread::spawn(super::behind_server).join().unwrap());
        super::put_helpers_behind();
        #[cfg(any(target_os = "linux", target_os = "android"))]
        std::thread::spawn(|| {
            // SAFETY: reads the calling thread's own nice value.
            let before = unsafe { libc::getpriority(libc::PRIO_PROCESS as _, 0) };
            assert!(super::behind_server());
            // SAFETY: reads the calling thread's own nice value and policy.
            let (after, policy) = unsafe {
                (
                    libc::getpriority(libc::PRIO_PROCESS as _, 0),
                    libc::sched_getscheduler(0),
                )
            };
            if before + super::BEHIND <= 19 {
                assert_eq!(after, before + super::BEHIND);
            } else {
                assert_eq!(policy, libc::SCHED_IDLE);
            }
        })
        .join()
        .unwrap();
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        assert!(!std::thread::spawn(super::behind_server).join().unwrap());
    }

    /// The idle hint holds on the three platforms.
    #[test]
    fn idling_a_thread_takes() {
        let took = std::thread::spawn(super::idle_current).join().unwrap();
        assert_eq!(
            took,
            cfg!(any(target_os = "linux", target_vendor = "apple", windows))
        );
        #[cfg(target_os = "linux")]
        std::thread::spawn(|| {
            assert!(super::idle_current());
            // SAFETY: reads the calling thread's own policy.
            assert_eq!(unsafe { libc::sched_getscheduler(0) }, libc::SCHED_IDLE);
        })
        .join()
        .unwrap();
    }

    /// The option set is the purge delay: mimalloc v3's default for it is
    /// 1000 ms, and it is 0 once configured.
    #[test]
    fn configuring_the_allocator_purges_at_once() {
        // SAFETY: reads and sets one integer option.
        let get = || unsafe { libmimalloc_sys::mi_option_get(super::PURGE_DELAY) };
        if std::env::var_os("MIMALLOC_PURGE_DELAY").is_none() {
            assert_eq!(get(), 1000);
        }
        super::configure_allocator();
        assert_eq!(get(), 0);
    }
}

#[cfg(all(test, windows))]
mod junction_tests {
    #[test]
    fn mount_point_buffer_layout() {
        let name: Vec<u16> = r"\??\C:\a".encode_utf16().collect();
        let bytes = u16::try_from(name.len() * 2).unwrap();
        let buffer = super::mount_point_buffer(&name).unwrap();
        assert_eq!(buffer[..4], 0xA000_0003u32.to_le_bytes());
        assert_eq!(buffer[4..6], (bytes + 12).to_le_bytes());
        assert_eq!(buffer[8..10], 0u16.to_le_bytes());
        assert_eq!(buffer[10..12], bytes.to_le_bytes());
        assert_eq!(buffer[12..14], (bytes + 2).to_le_bytes());
        assert_eq!(buffer.len(), 16 + usize::from(bytes) + 4);
        // Past the 8-byte header, the length field counts the rest of the buffer.
        assert_eq!(usize::from(bytes) + 12, buffer.len() - 8);
    }

    #[test]
    fn names_too_long_for_the_length_fields_are_errors() {
        // 32764 units is 65528 bytes: the name fits, its length field sums do not.
        let name = vec![b'a' as u16; 32_764];
        assert!(super::mount_point_buffer(&name).is_err());
        assert!(super::mount_point_buffer(&vec![0; 32_768]).is_err());
        assert!(super::mount_point_buffer(&[0; 100]).is_ok());
    }
}

/// Android's performance hints (ADPF, API 33+): the render thread tells the system how
/// long each frame took against a target, so the CPU governor picks clocks for the game
/// before a frame runs late instead of after. A hint, never a cap: frames still run as
/// fast as they can. Nothing elsewhere, or where the API isn't there.
pub fn frame_hint(frame: std::time::Duration) {
    #[cfg(target_os = "android")]
    adpf::report(frame);
    #[cfg(not(target_os = "android"))]
    let _ = frame;
}

#[cfg(target_os = "android")]
mod adpf {
    use std::sync::OnceLock;

    /// 120 frames a second: the target the clocks are chosen for.
    const TARGET_NS: i64 = 8_333_333;

    type GetManager = unsafe extern "C" fn() -> *mut libc::c_void;
    type CreateSession =
        unsafe extern "C" fn(*mut libc::c_void, *const i32, usize, i64) -> *mut libc::c_void;
    type Report = unsafe extern "C" fn(*mut libc::c_void, i64) -> libc::c_int;

    struct Session {
        session: usize,
        report: Report,
        tid: i32,
    }

    fn session() -> Option<&'static Session> {
        static SESSION: OnceLock<Option<Session>> = OnceLock::new();
        SESSION
            .get_or_init(|| {
                // SAFETY: dlopen/dlsym with NUL-terminated names; the symbols, when there,
                // have the NDK's signatures above; the thread id array lives across the call.
                unsafe {
                    let lib = libc::dlopen(c"libandroid.so".as_ptr(), libc::RTLD_NOW);
                    if lib.is_null() {
                        return None;
                    }
                    let get = libc::dlsym(lib, c"APerformanceHint_getManager".as_ptr());
                    let create = libc::dlsym(lib, c"APerformanceHint_createSession".as_ptr());
                    let report =
                        libc::dlsym(lib, c"APerformanceHint_reportActualWorkDuration".as_ptr());
                    if get.is_null() || create.is_null() || report.is_null() {
                        return None;
                    }
                    let get: GetManager = std::mem::transmute(get);
                    let create: CreateSession = std::mem::transmute(create);
                    let manager = get();
                    if manager.is_null() {
                        return None;
                    }
                    let tid = libc::gettid();
                    let session = create(manager, &tid, 1, TARGET_NS);
                    (!session.is_null()).then(|| Session {
                        session: session as usize,
                        report: std::mem::transmute::<*mut libc::c_void, Report>(report),
                        tid,
                    })
                }
            })
            .as_ref()
    }

    pub(super) fn report(frame: std::time::Duration) {
        let Some(s) = session() else {
            return;
        };
        // SAFETY: gettid has no arguments.
        if unsafe { libc::gettid() } != s.tid {
            return;
        }
        let ns = i64::try_from(frame.as_nanos()).unwrap_or(i64::MAX).max(1);
        // SAFETY: a session this module created, never closed.
        unsafe { (s.report)(s.session as *mut libc::c_void, ns) };
    }
}

