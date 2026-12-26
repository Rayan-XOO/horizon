//! Android hardware tiering: a phone's first-launch graphics defaults from its GPU
//! (the adapter name wgpu reports) and its physical RAM (`MemTotal` in /proc/meminfo).
//!
//! The GPU tier drives what the GPU pays for (render resolution, anti-aliasing, the
//! shadow cache, dynamic resolution, and the upper bound of the render and LOD distance).
//! The RAM tier caps what memory pays for (texture and LabPBR budgets, render and LOD
//! distance), so a 4 GB phone never runs out of memory even with a decent GPU, while a
//! phone with plenty of RAM and a budget GPU still keeps the budget GPU's settings.
//!
//! Applied only on a first launch (no options.txt yet) whose horizon-graphics.txt, if the
//! launcher wrote one, holds no graphics choice of the player's. See
//! [`graphics_file_is_untouched`].
use crate::graphics::{FrameGeneration, Graphics, Preset};
use crate::settings::Settings;

/// A mobile GPU's performance class, from budget to the newest flagships.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GpuTier {
    Budget,
    MidRange,
    UpperMidRange,
    HighEnd,
    Flagship,
    Ultra,
}

impl GpuTier {
    pub fn name(self) -> &'static str {
        match self {
            GpuTier::Budget => "Budget",
            GpuTier::MidRange => "MidRange",
            GpuTier::UpperMidRange => "UpperMidRange",
            GpuTier::HighEnd => "HighEnd",
            GpuTier::Flagship => "Flagship",
            GpuTier::Ultra => "Ultra",
        }
    }
}

/// Physical RAM class. Thresholds sit between the MemTotal values of neighbouring
/// marketed sizes (a "4 GB" phone reports about 3.6-4.0 GiB, "6 GB" about 5.4-5.7,
/// "8 GB" about 7.0-7.5, "12 GB" about 10.8 and up).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RamTier {
    /// Up to 4.5 GiB: 4 GB phones and less.
    Low,
    /// 4.5 to 6.5 GiB: 6 GB phones.
    Medium,
    /// 6.5 to 9.5 GiB: 8 GB phones.
    High,
    /// Over 9.5 GiB: 12 GB phones and more.
    Ultra,
}

impl RamTier {
    pub fn name(self) -> &'static str {
        match self {
            RamTier::Low => "Low",
            RamTier::Medium => "Medium",
            RamTier::High => "High",
            RamTier::Ultra => "Ultra",
        }
    }

    pub fn of_mib(mib: u64) -> Self {
        if mib == 0 {
            // Unreadable /proc/meminfo: assume the cautious middle.
            RamTier::Medium
        } else if mib <= 4608 {
            RamTier::Low
        } else if mib <= 6656 {
            RamTier::Medium
        } else if mib <= 9728 {
            RamTier::High
        } else {
            RamTier::Ultra
        }
    }
}

/// `MemTotal` of /proc/meminfo in MiB, 0 when unreadable.
pub fn mem_total_mib() -> u64 {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return 0;
    };
    parse_mem_total_mib(&text)
}

pub fn parse_mem_total_mib(text: &str) -> u64 {
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb: u64 = rest
                .split_whitespace()
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            return kb / 1024;
        }
    }
    0
}

/// Lower-cased adapter name without trademark marks, with runs of spaces collapsed.
fn normalize(name: &str) -> String {
    let mut s = name.to_ascii_lowercase();
    for mark in ["(tm)", "(r)", "(c)", "\u{2122}", "\u{ae}"] {
        s = s.replace(mark, " ");
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The number right after `key` in `s` (skipping spaces, '-' and '_'), and the text after it.
fn number_after<'a>(s: &'a str, key: &str) -> Option<(u32, &'a str)> {
    let at = s.find(key)?;
    let rest = s[at + key.len()..].trim_start_matches([' ', '-', '_']);
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    let n = digits.parse().ok()?;
    Some((n, &rest[digits.len()..]))
}

/// Core count written as MC7, MP14 or "MC 7" after the model, if any.
fn core_count(after_model: &str) -> Option<u32> {
    let t = after_model.trim_start_matches([' ', '-', '_']);
    let t = t.strip_prefix("mc").or_else(|| t.strip_prefix("mp"))?;
    let digits: String = t
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

fn adreno_tier(model: u32) -> GpuTier {
    match model {
        830.. => GpuTier::Ultra,
        825..=829 | 750..=799 => GpuTier::Flagship,
        732..=749 => GpuTier::HighEnd,
        722..=731 | 650..=699 => GpuTier::UpperMidRange,
        613..=649 | 700..=721 | 800..=824 => GpuTier::MidRange,
        _ => GpuTier::Budget,
    }
}

fn xclipse_tier(model: u32) -> GpuTier {
    match model {
        950.. => GpuTier::Flagship,
        940..=949 => GpuTier::HighEnd,
        540..=939 => GpuTier::UpperMidRange,
        _ => GpuTier::MidRange,
    }
}

fn maleoon_tier(model: u32) -> GpuTier {
    if model >= 920 {
        GpuTier::HighEnd
    } else {
        GpuTier::UpperMidRange
    }
}

fn mali_tier(s: &str) -> Option<GpuTier> {
    let immortalis = s.contains("immortalis");
    let found = number_after(s, "mali-g")
        .or_else(|| number_after(s, "mali g"))
        .or_else(|| number_after(s, "immortalis-g"))
        .or_else(|| number_after(s, "immortalis g"))
        .or_else(|| number_after(s, "immortalis"));
    let Some((series, after)) = found else {
        if number_after(s, "mali-t").or_else(|| number_after(s, "mali t")).is_some() {
            return Some(GpuTier::Budget);
        }
        if immortalis {
            return Some(GpuTier::HighEnd);
        }
        if s.contains("mali") {
            return Some(GpuTier::MidRange);
        }
        return None;
    };
    let cores = core_count(after);
    if immortalis {
        return Some(match series {
            925.. => GpuTier::Ultra,
            720..=924 => GpuTier::Flagship,
            _ => GpuTier::HighEnd,
        });
    }
    Some(match series {
        1 => GpuTier::Ultra,
        720..=999 => GpuTier::HighEnd,
        715 | 710 | 78 | 77 => GpuTier::UpperMidRange,
        700..=799 => GpuTier::HighEnd,
        615 => {
            if cores.is_some_and(|c| c >= 5) {
                GpuTier::UpperMidRange
            } else {
                GpuTier::MidRange
            }
        }
        610 => {
            if cores.is_some_and(|c| c >= 6) {
                GpuTier::UpperMidRange
            } else {
                GpuTier::MidRange
            }
        }
        68 | 76 | 71 | 72 => GpuTier::MidRange,
        60..=699 => GpuTier::MidRange,
        _ => GpuTier::Budget,
    })
}

fn powervr_tier(s: &str) -> Option<GpuTier> {
    let pvr = s.contains("powervr")
        || s.contains("power vr")
        || s.contains("imagination")
        || s.starts_with("img ")
        || s.contains(" img ")
        || s.contains("bxm")
        || s.contains("dxt");
    if !pvr {
        return None;
    }
    if s.contains("dxt") {
        return Some(GpuTier::Flagship);
    }
    if s.contains("cxt") {
        return Some(GpuTier::UpperMidRange);
    }
    // BXM, GE8xxx and older IMG parts.
    Some(GpuTier::Budget)
}

/// Classifies a wgpu adapter name (`adapter.get_info().name`) into a [`GpuTier`].
/// Unknown mobile GPUs fall back to `MidRange`.
pub fn classify_gpu(name: &str) -> GpuTier {
    let s = normalize(name);
    if let Some((model, _)) = number_after(&s, "adreno") {
        return adreno_tier(model);
    }
    if s.contains("adreno") {
        return GpuTier::MidRange;
    }
    if let Some((model, _)) = number_after(&s, "xclipse") {
        return xclipse_tier(model);
    }
    if s.contains("xclipse") {
        return GpuTier::UpperMidRange;
    }
    if let Some((model, _)) = number_after(&s, "maleoon") {
        return maleoon_tier(model);
    }
    if s.contains("maleoon") {
        return GpuTier::UpperMidRange;
    }
    if let Some(t) = mali_tier(&s) {
        return t;
    }
    if let Some(t) = powervr_tier(&s) {
        return t;
    }
    GpuTier::MidRange
}

/// The defaults one GPU tier asks for, before the RAM caps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpuDefaults {
    pub resolution_scale: u32,
    pub dynamic_resolution: bool,
    pub fxaa: bool,
    pub shadow_cache: bool,
    pub render_distance: i32,
    pub lod_distance: u32,
    pub preset: Preset,
}

pub fn gpu_defaults(tier: GpuTier) -> GpuDefaults {
    let (resolution_scale, fxaa, shadow_cache, render_distance, lod_distance, preset) = match tier {
        GpuTier::Budget => (65, false, false, 6, 0, Preset::MobilePerformance),
        GpuTier::MidRange => (75, false, false, 8, 0, Preset::MobilePerformance),
        GpuTier::UpperMidRange => (85, false, false, 10, 0, Preset::MobileBalanced),
        GpuTier::HighEnd => (90, false, true, 12, 32, Preset::MobileBalanced),
        GpuTier::Flagship => (100, true, true, 12, 64, Preset::MobileBalanced),
        GpuTier::Ultra => (100, true, true, 16, 96, Preset::MobileBalanced),
    };
    GpuDefaults {
        resolution_scale,
        dynamic_resolution: true,
        fxaa,
        shadow_cache,
        render_distance,
        lod_distance,
        preset,
    }
}

/// The ceilings one RAM tier puts on memory-bound settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RamCaps {
    pub texture_budget_mib: u32,
    pub pbr_budget_mib: u32,
    pub render_distance: i32,
    pub lod_distance: u32,
}

pub fn ram_caps(tier: RamTier) -> RamCaps {
    let (texture_budget_mib, pbr_budget_mib, render_distance, lod_distance) = match tier {
        RamTier::Low => (64, 16, 6, 0),
        RamTier::Medium => (128, 32, 8, 16),
        RamTier::High => (256, 64, 12, 64),
        RamTier::Ultra => (512, 128, 16, 128),
    };
    RamCaps {
        texture_budget_mib,
        pbr_budget_mib,
        render_distance,
        lod_distance,
    }
}

/// What the combined profile writes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoProfile {
    pub gpu_tier: GpuTier,
    pub ram_tier: RamTier,
    pub resolution_scale: u32,
    pub dynamic_resolution: bool,
    pub fxaa: bool,
    pub shadow_cache: bool,
    pub render_distance: i32,
    pub lod_distance: u32,
    pub texture_budget_mib: u32,
    pub pbr_budget_mib: u32,
    pub preset: Preset,
}

pub fn auto_profile(gpu_name: &str, ram_mib: u64) -> AutoProfile {
    let gpu_tier = classify_gpu(gpu_name);
    let ram_tier = RamTier::of_mib(ram_mib);
    let g = gpu_defaults(gpu_tier);
    let r = ram_caps(ram_tier);
    // The shadow cache keeps shadow maps in memory: only with 8 GB or more.
    let shadow_cache = g.shadow_cache && ram_tier >= RamTier::High;
    AutoProfile {
        gpu_tier,
        ram_tier,
        resolution_scale: g.resolution_scale,
        dynamic_resolution: g.dynamic_resolution,
        fxaa: g.fxaa,
        shadow_cache,
        render_distance: g.render_distance.min(r.render_distance),
        lod_distance: g.lod_distance.min(r.lod_distance),
        texture_budget_mib: r.texture_budget_mib,
        pbr_budget_mib: r.pbr_budget_mib,
        preset: g.preset,
    }
}

/// Writes the profile into first-launch settings. MSAA, TAA and frame generation stay
/// off; the graphics API and every key the profile does not name stay as loaded.
pub fn apply_profile(p: &AutoProfile, s: &mut Settings) {
    s.render_distance = p.render_distance;
    s.simulation_distance = s.simulation_distance.min(p.render_distance.max(5));
    let g: &mut Graphics = &mut s.horizon;
    g.preset = p.preset;
    g.resolution_scale = p.resolution_scale;
    g.dynamic_resolution = p.dynamic_resolution;
    g.fxaa = p.fxaa;
    g.taa = false;
    g.msaa4x = false;
    g.shadow_cache = p.shadow_cache;
    g.frame_generation = FrameGeneration::Off;
    g.lod_distance = p.lod_distance;
    g.texture_budget_mib = p.texture_budget_mib;
    g.pbr_budget_mib = p.pbr_budget_mib;
}

/// Keys in horizon-graphics.txt that are not a graphics choice: the renderer's API (the
/// launcher's Vulkan/OpenGL switch, which the profile keeps) and the start-up markers.
const NEUTRAL_KEYS: [&str; 6] = [
    "graphicsapi",
    "watchdogapi",
    "watchdogdriver",
    "hdrfailedstart",
    "safestart",
    "terrainpipeline",
];

/// Whether horizon-graphics.txt (`text`, None when the file does not exist) holds no
/// graphics choice of the player's. A file with only the API choice is untouched.
pub fn graphics_file_is_untouched(text: Option<&str>) -> bool {
    let Some(text) = text else { return true };
    text.lines().all(|line| {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return true;
        }
        match line.split_once(':') {
            Some((key, _)) => NEUTRAL_KEYS.contains(&key.trim().to_ascii_lowercase().as_str()),
            None => true,
        }
    })
}

/// Picks and applies the first-launch profile for `gpu_name`, logging the detection once.
pub fn apply_first_launch(gpu_name: &str, s: &mut Settings) -> AutoProfile {
    let ram_mib = mem_total_mib();
    let p = auto_profile(gpu_name, ram_mib);
    // Under 3.5 GiB `Settings::load` already applied the low-memory settings
    // (`fit_low_memory`); they stay.
    if ram_mib != 0 && ram_mib < 3584 {
        log::info!(
            "Horizon: Android hardware tier: gpu \"{}\" -> {}, RAM {} MiB -> {}; keeping the low-memory settings",
            gpu_name,
            p.gpu_tier.name(),
            ram_mib,
            p.ram_tier.name()
        );
        return p;
    }
    log::info!(
        "Horizon: Android hardware tier: gpu \"{}\" -> {}, RAM {} MiB -> {}; first-launch defaults: preset {}, resolutionScale {}, dynamicResolution {}, renderDistance {}, lodDistance {}, textureBudgetMiB {}, pbrBudgetMiB {}, shadowCache {}, fxaa {}",
        gpu_name,
        p.gpu_tier.name(),
        ram_mib,
        p.ram_tier.name(),
        p.preset.name(),
        p.resolution_scale,
        p.dynamic_resolution,
        p.render_distance,
        p.lod_distance,
        p.texture_budget_mib,
        p.pbr_budget_mib,
        p.shadow_cache,
        p.fxaa
    );
    apply_profile(&p, s);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adreno_catalog() {
        use GpuTier::*;
        let cases = [
            ("Adreno (TM) 840", Ultra),
            ("Adreno (TM) 830", Ultra),
            ("Adreno (TM) 825", Flagship),
            ("Adreno (TM) 750", Flagship),
            ("Adreno (TM) 740", HighEnd),
            ("Adreno (TM) 735", HighEnd),
            ("Adreno (TM) 732", HighEnd),
            ("Adreno (TM) 730", UpperMidRange),
            ("Adreno (TM) 725", UpperMidRange),
            ("Adreno (TM) 722", UpperMidRange),
            ("Adreno (TM) 660", UpperMidRange),
            ("Adreno (TM) 650", UpperMidRange),
            ("Adreno (TM) 810", MidRange),
            ("Adreno (TM) 720", MidRange),
            ("Adreno (TM) 710", MidRange),
            ("Qualcomm Adreno (TM) 644", MidRange),
            ("Adreno (TM) 642L", MidRange),
            ("Adreno (TM) 640", MidRange),
            ("Adreno (TM) 620", MidRange),
            ("Adreno (TM) 619", MidRange),
            ("Adreno (TM) 618", MidRange),
            ("Adreno (TM) 612", Budget),
            ("Adreno (TM) 610", Budget),
            ("Adreno (TM) 540", Budget),
            ("Adreno (TM) 506", Budget),
            ("adreno 644", MidRange),
            ("ADRENO (TM) 830", Ultra),
        ];
        for (name, tier) in cases {
            assert_eq!(classify_gpu(name), tier, "{name}");
        }
    }

    #[test]
    fn mali_immortalis_catalog() {
        use GpuTier::*;
        let cases = [
            ("Mali-G1 Ultra MC12", Ultra),
            ("ARM Mali-G1-Ultra MC12", Ultra),
            ("Immortalis-G925 MC16", Ultra),
            ("Immortalis-G925 MC12", Ultra),
            ("Immortalis-G720 MC12", Flagship),
            ("Immortalis-G715 MC11", HighEnd),
            ("Mali-G720 MC7", HighEnd),
            ("Mali-G720 MC8", HighEnd),
            ("Mali-G715 MC7", UpperMidRange),
            ("Mali-G715-Immortalis MC11", HighEnd),
            ("Mali-G710 MP7", UpperMidRange),
            ("Mali-G710 MC10", UpperMidRange),
            ("ARM Mali-G78 MP14", UpperMidRange),
            ("Mali-G78 MP20", UpperMidRange),
            ("Mali-G77 MP11", UpperMidRange),
            ("Mali-G77 MC9", UpperMidRange),
            ("Mali-G615 MC6", UpperMidRange),
            ("Mali-G615 MC2", MidRange),
            ("Mali-G615", MidRange),
            ("Mali-G610 MC6", UpperMidRange),
            ("Mali-G610 MC4", MidRange),
            ("Mali-G610", MidRange),
            ("Mali-G68 MP5", MidRange),
            ("Mali-G68 MC4", MidRange),
            ("Mali-G76 MC4", MidRange),
            ("Mali-G76 MP16", MidRange),
            ("Mali-G57 MC2", Budget),
            ("Mali-G52 MC2", Budget),
            ("Mali-G52 MC1", Budget),
            ("Mali-G51 MP4", Budget),
            ("Mali-G31 MP2", Budget),
            ("Mali-T880 MP4", Budget),
            ("Mali-T720", Budget),
        ];
        for (name, tier) in cases {
            assert_eq!(classify_gpu(name), tier, "{name}");
        }
    }

    #[test]
    fn xclipse_maleoon_powervr_catalog() {
        use GpuTier::*;
        let cases = [
            ("Samsung Xclipse 950", Flagship),
            ("Samsung Xclipse 940", HighEnd),
            ("Xclipse 920", UpperMidRange),
            ("ANGLE (Samsung Xclipse 540) on Vulkan 1.3", UpperMidRange),
            ("Samsung Xclipse 530", MidRange),
            ("Maleoon 910", UpperMidRange),
            ("Maleoon 920", HighEnd),
            ("IMG BXM-8-256", Budget),
            ("PowerVR B-Series BXM-8-256", Budget),
            ("Imagination Technologies PowerVR GE8320", Budget),
            ("PowerVR DXT-48-1536", Flagship),
            ("IMG DXT-48-1536", Flagship),
        ];
        for (name, tier) in cases {
            assert_eq!(classify_gpu(name), tier, "{name}");
        }
    }

    #[test]
    fn unknown_fallbacks() {
        use GpuTier::*;
        assert_eq!(classify_gpu(""), MidRange);
        assert_eq!(classify_gpu("Some Future GPU"), MidRange);
        assert_eq!(classify_gpu("Adreno (TM) 860"), Ultra);
        assert_eq!(classify_gpu("Adreno (TM) 735"), HighEnd);
        assert_eq!(classify_gpu("Mali-G725 MC6"), HighEnd);
        assert_eq!(classify_gpu("Mali-G54"), Budget);
        assert_eq!(classify_gpu("Mali-G62"), MidRange);
    }

    #[test]
    fn ram_tiers() {
        // MemTotal in MiB as phones report it.
        assert_eq!(RamTier::of_mib(2700), RamTier::Low);
        assert_eq!(RamTier::of_mib(3700), RamTier::Low); // 4 GB
        assert_eq!(RamTier::of_mib(5600), RamTier::Medium); // 6 GB
        assert_eq!(RamTier::of_mib(7270), RamTier::High); // 8 GB, Xiaomi 13 Lite ~7.1 GiB
        assert_eq!(RamTier::of_mib(11000), RamTier::Ultra); // 12 GB
        assert_eq!(RamTier::of_mib(15000), RamTier::Ultra); // 16 GB
        assert_eq!(RamTier::of_mib(0), RamTier::Medium);
        assert_eq!(
            parse_mem_total_mib("MemTotal:        7444480 kB\nMemFree: 1 kB\n"),
            7270
        );
    }

    fn check(
        gpu: &str,
        ram_mib: u64,
        gpu_tier: GpuTier,
        ram_tier: RamTier,
        scale: u32,
        rd: i32,
        lod: u32,
        tex: u32,
    ) {
        let p = auto_profile(gpu, ram_mib);
        assert_eq!((p.gpu_tier, p.ram_tier), (gpu_tier, ram_tier), "{gpu}");
        assert_eq!(
            (
                p.resolution_scale,
                p.render_distance,
                p.lod_distance,
                p.texture_budget_mib
            ),
            (scale, rd, lod, tex),
            "{gpu} {ram_mib}"
        );
    }

    #[test]
    fn device_combinations() {
        // Helio G81 Ultimate, Mali-G52 MC2, 4 GB: budget GPU and low RAM.
        check("Mali-G52 MC2", 3700, GpuTier::Budget, RamTier::Low, 65, 6, 0, 64);
        // Same GPU with 8 GB: stays on budget GPU settings, gets the 8 GB budgets.
        check("Mali-G52 MC2", 7400, GpuTier::Budget, RamTier::High, 65, 6, 0, 256);
        // Xiaomi 13 Lite, Adreno 644, 7.1 GiB.
        check("Adreno (TM) 644", 7270, GpuTier::MidRange, RamTier::High, 75, 8, 0, 256);
        // Galaxy S24 FE, Xclipse 940, 8 GB.
        check("Samsung Xclipse 940", 7400, GpuTier::HighEnd, RamTier::High, 90, 12, 32, 256);
        // Xiaomi 15, Adreno 830, 12 GB.
        check("Adreno (TM) 830", 11200, GpuTier::Ultra, RamTier::Ultra, 100, 16, 96, 512);
        // Pixel 10, PowerVR DXT-48-1536, 16 GB.
        check("PowerVR DXT-48-1536", 15000, GpuTier::Flagship, RamTier::Ultra, 100, 12, 64, 512);
        // A strong GPU in a 4 GB or 6 GB phone is capped by RAM.
        check("Adreno (TM) 830", 3800, GpuTier::Ultra, RamTier::Low, 100, 6, 0, 64);
        check("Immortalis-G925 MC12", 5600, GpuTier::Ultra, RamTier::Medium, 100, 8, 16, 128);
    }

    #[test]
    fn shadow_cache_needs_8gb() {
        assert!(!auto_profile("Adreno (TM) 830", 5600).shadow_cache);
        assert!(auto_profile("Adreno (TM) 830", 7400).shadow_cache);
        assert!(!auto_profile("Adreno (TM) 644", 11200).shadow_cache);
    }

    #[test]
    fn profile_applies_and_keeps_api() {
        let mut s = Settings::default();
        s.horizon.api = crate::graphics::GraphicsApi::OpenGl;
        let p = auto_profile("Mali-G52 MC2", 3700);
        apply_profile(&p, &mut s);
        assert_eq!(s.render_distance, 6);
        assert_eq!(s.horizon.resolution_scale, 65);
        assert!(s.horizon.dynamic_resolution);
        assert_eq!(s.horizon.texture_budget_mib, 64);
        assert_eq!(s.horizon.pbr_budget_mib, 16);
        assert!(!s.horizon.msaa4x && !s.horizon.taa);
        assert_eq!(s.horizon.frame_generation, FrameGeneration::Off);
        assert_eq!(s.horizon.api, crate::graphics::GraphicsApi::OpenGl);
        assert_eq!(s.horizon.preset, Preset::MobilePerformance);
        // Saved and read back unchanged.
        let back = Graphics::parse(&s.horizon.serialize());
        assert_eq!(back.texture_budget_mib, 64);
        assert_eq!(back.resolution_scale, 65);
    }

    #[test]
    fn untouched_graphics_file() {
        assert!(graphics_file_is_untouched(None));
        assert!(graphics_file_is_untouched(Some("")));
        assert!(graphics_file_is_untouched(Some("graphicsApi:opengl\n")));
        assert!(graphics_file_is_untouched(Some(
            "graphicsApi:vulkan\nterrainPipeline:auto\n"
        )));
        assert!(!graphics_file_is_untouched(Some(
            "graphicsApi:opengl\nresolutionScale:80\n"
        )));
        assert!(!graphics_file_is_untouched(Some("preset:mobile_balanced\n")));
        assert!(!graphics_file_is_untouched(Some(
            "graphicsApi:opengl\nlodDistance:0\n"
        )));
    }

    /// Prints the full matrix for the report (`cargo test ... -- --nocapture matrix`).
    #[test]
    fn matrix() {
        for g in [
            GpuTier::Budget,
            GpuTier::MidRange,
            GpuTier::UpperMidRange,
            GpuTier::HighEnd,
            GpuTier::Flagship,
            GpuTier::Ultra,
        ] {
            let d = gpu_defaults(g);
            println!(
                "GPU {:<14} scale {:>3} dynres {} fxaa {:<5} shadow {:<5} rd {:>2} lod {:>3} preset {}",
                g.name(),
                d.resolution_scale,
                d.dynamic_resolution,
                d.fxaa,
                d.shadow_cache,
                d.render_distance,
                d.lod_distance,
                d.preset.name()
            );
        }
        for r in [RamTier::Low, RamTier::Medium, RamTier::High, RamTier::Ultra] {
            let c = ram_caps(r);
            println!(
                "RAM {:<14} tex {:>3} pbr {:>3} rd<= {:>2} lod<= {:>3}",
                r.name(),
                c.texture_budget_mib,
                c.pbr_budget_mib,
                c.render_distance,
                c.lod_distance
            );
        }
    }
}
