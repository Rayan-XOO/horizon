
// Heterogeneous CPU clusters on Android, read from sysfs and /proc/cpuinfo.
//
// little: an efficiency core (Cortex-A53, A55, A510, A520), by CPU part when the
// kernel reports it, else by scheduler capacity under LITTLE_SHARE of the strongest core.
// fast: everything else, including the lower clocked big cores of all-big-core chips.

/// Cortex-A parts that are efficiency cores.
const LITTLE_PARTS: [u32; 4] = [
    0xd03, // Cortex-A53
    0xd05, // Cortex-A55
    0xd46, // Cortex-A510
    0xd80, // Cortex-A520
];

/// One CPU as the kernel describes it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CoreInfo {
    pub cpu: usize,
    pub capacity: Option<u64>,
    pub max_freq: Option<u64>,
    pub part: Option<u32>,
}

fn is_little(core: &CoreInfo, strongest_capacity: Option<u64>) -> bool {
    if let Some(part) = core.part
        && LITTLE_PARTS.contains(&part)
    {
        return true;
    }
    match (core.capacity, strongest_capacity) {
        (Some(cap), Some(best)) if best > 0 => cap * 100 < best * super::LITTLE_SHARE,
        _ => false,
    }
}

/// The efficiency cores, by CPU number. Empty when the chip has none (all-big-core).
pub(crate) fn little_cores(cores: &[CoreInfo]) -> Vec<usize> {
    let strongest = cores.iter().filter_map(|c| c.capacity).max();
    let mut little: Vec<usize> = cores
        .iter()
        .filter(|c| is_little(c, strongest))
        .map(|c| c.cpu)
        .collect();
    little.sort_unstable();
    if little.len() == cores.len() {
        return Vec::new();
    }
    little
}

/// Cores a background / far-terrain thread may use: the efficiency cores when the
/// chip has them (2+6, 4+4, 1+3+4 and so on). All-big-core chips get no restriction.
pub(crate) fn background_cores(cores: &[CoreInfo]) -> Option<Vec<usize>> {
    let little = little_cores(cores);
    if little.is_empty() { None } else { Some(little) }
}

/// Worker threads for chunk pools. fast is the number of non-little cores.
/// On a chip with only one or two big cores and little cores beside them
/// (Helio G81 Ultimate, Helio G99, Snapdragon 695: 2+6), sizing the pool from
/// the big cores alone gave one worker, while six little cores sat idle.
/// Those chips get every core but one: the workers are not pinned, and the
/// render thread's higher priority keeps a big core for it.
pub(crate) fn android_workers(total: usize, fast: Option<usize>, little: usize) -> usize {
    let fast = fast.filter(|&n| n > 0).unwrap_or(total);
    if little > 0 && fast <= 2 {
        return total.saturating_sub(1).max(1);
    }
    total.min(fast).saturating_sub(1).max(1)
}

#[cfg(target_os = "android")]
pub(crate) fn read_cores() -> Vec<CoreInfo> {
    let parts = cpu_parts();
    (0..32)
        .filter_map(|cpu| {
            let base = format!("/sys/devices/system/cpu/cpu{cpu}");
            if !std::path::Path::new(&base).exists() {
                return None;
            }
            let read = |p: String| {
                std::fs::read_to_string(p)
                    .ok()
                    .and_then(|s| s.trim().parse::<u64>().ok())
            };
            Some(CoreInfo {
                cpu,
                capacity: read(format!("{base}/cpu_capacity")),
                max_freq: read(format!("{base}/cpufreq/cpuinfo_max_freq")),
                part: parts.get(&cpu).copied(),
            })
        })
        .collect()
}

#[cfg(target_os = "android")]
fn cpu_parts() -> std::collections::HashMap<usize, u32> {
    let mut map = std::collections::HashMap::new();
    let Ok(text) = std::fs::read_to_string("/proc/cpuinfo") else {
        return map;
    };
    let mut current: Option<usize> = None;
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if k == "processor" {
            current = v.parse().ok();
        } else if k == "CPU part"
            && let Some(cpu) = current
            && let Ok(part) = u32::from_str_radix(v.trim_start_matches("0x"), 16)
        {
            map.insert(cpu, part);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cores(spec: &[(u64, u64, u32)]) -> Vec<CoreInfo> {
        spec.iter()
            .enumerate()
            .map(|(cpu, &(capacity, max_freq, part))| CoreInfo {
                cpu,
                capacity: Some(capacity),
                max_freq: Some(max_freq),
                part: Some(part),
            })
            .collect()
    }

    const A55: u32 = 0xd05;
    const A510: u32 = 0xd46;
    const A520: u32 = 0xd80;
    const A75: u32 = 0xd0a;
    const A76: u32 = 0xd0b;
    const A710: u32 = 0xd47;
    const A720: u32 = 0xd81;
    const A725: u32 = 0xd87;
    const X4: u32 = 0xd82;

    #[test]
    fn helio_g81_ultimate_keeps_background_on_the_six_a55() {
        let mut spec = vec![(280, 1_800_000, A55); 6];
        spec.extend([(900, 2_000_000, A75); 2]);
        let c = cores(&spec);
        assert_eq!(little_cores(&c), vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(background_cores(&c), Some(vec![0, 1, 2, 3, 4, 5]));
        assert_eq!(android_workers(8, Some(2), 6), 7);
    }

    #[test]
    fn helio_g99_two_plus_six() {
        let mut spec = vec![(284, 2_000_000, A55); 6];
        spec.extend([(1024, 2_200_000, A76); 2]);
        let c = cores(&spec);
        assert_eq!(background_cores(&c), Some(vec![0, 1, 2, 3, 4, 5]));
        assert_eq!(android_workers(8, Some(2), 6), 7);
    }

    #[test]
    fn snapdragon_7_gen_1_one_plus_three_plus_four() {
        let mut spec = vec![(330, 1_804_800, A510); 4];
        spec.extend([(951, 2_361_600, A710); 3]);
        spec.push((1024, 2_400_000, A710));
        let c = cores(&spec);
        assert_eq!(background_cores(&c), Some(vec![0, 1, 2, 3]));
        assert_eq!(android_workers(8, Some(4), 4), 3);
    }

    #[test]
    fn snapdragon_8_gen_3_one_plus_five_plus_two() {
        let mut spec = vec![(257, 2_270_000, A520); 2];
        spec.extend([(810, 2_960_000, A720); 3]);
        spec.extend([(851, 3_150_000, A720); 2]);
        spec.push((1024, 3_300_000, X4));
        let c = cores(&spec);
        assert_eq!(background_cores(&c), Some(vec![0, 1]));
    }

    #[test]
    fn snapdragon_8_elite_all_big_is_unrestricted() {
        let mut spec = vec![(700, 3_530_000, 0x001); 6];
        spec.extend([(1024, 4_320_000, 0x001); 2]);
        let c = cores(&spec);
        assert!(little_cores(&c).is_empty());
        assert_eq!(background_cores(&c), None);
    }

    #[test]
    fn dimensity_9300_all_big_is_unrestricted() {
        let mut spec = vec![(600, 2_000_000, A720); 4];
        spec.extend([(924, 2_850_000, X4); 3]);
        spec.push((1024, 3_250_000, X4));
        let c = cores(&spec);
        assert_eq!(background_cores(&c), None);
    }

    #[test]
    fn dimensity_8400_all_big_is_unrestricted() {
        let spec = vec![(800, 2_000_000, A725); 8];
        let c = cores(&spec);
        assert_eq!(background_cores(&c), None);
    }

    #[test]
    fn exynos_2400e_uses_its_four_little_cores() {
        let mut spec = vec![(300, 1_950_000, A520); 4];
        spec.extend([(800, 2_590_000, A720); 3]);
        spec.extend([(850, 2_900_000, A720); 2]);
        spec.push((1024, 3_110_000, X4));
        let c = cores(&spec);
        assert_eq!(background_cores(&c), Some(vec![0, 1, 2, 3]));
    }

    #[test]
    fn tensor_g3_uses_its_four_little_cores() {
        let mut spec = vec![(280, 1_700_000, A510); 4];
        spec.extend([(760, 2_370_000, 0xd46 + 1); 4]);
        spec.push((1024, 2_910_000, X4));
        let c = cores(&spec);
        assert_eq!(background_cores(&c), Some(vec![0, 1, 2, 3]));
    }

    #[test]
    fn xring_o1_uses_its_two_little_cores() {
        let mut spec = vec![(260, 1_800_000, A520); 2];
        spec.extend([(700, 2_400_000, A725); 4]);
        spec.extend([(820, 3_000_000, A725); 2]);
        spec.extend([(1024, 3_400_000, 0xd85); 2]);
        let c = cores(&spec);
        assert_eq!(background_cores(&c), Some(vec![0, 1]));
    }

    #[test]
    fn uniform_cpus_are_unrestricted() {
        let c = cores(&[(1024, 2_000_000, A76); 4]);
        assert_eq!(background_cores(&c), None);
        assert_eq!(android_workers(4, None, 0), 3);
    }
}
