//! Microbenchmark for `PerlinNoise::add_to_volume` and `add_to_needed` across full and sparse
//! workloads. Set `HORIZON_SIMD=scalar|sse2|sse41|avx2|avx512|auto` to compare specific ISAs.
use horizon_core::{
    noise::{DensityVolume, PerlinNoise},
    random::{LegacyRandom, RandomSource},
};
use horizon_simd::{Isa, SIMD_ENV_VAR};
use std::time::Instant;

fn rand_mask(rng: &mut LegacyRandom, cols: usize, pct: u32) -> Vec<u64> {
    (0..cols)
        .map(|_| {
            let mut m = 0_u64;
            for bit in 0..49 {
                if (rng.next_int_bound(100).unwrap() as u32) < pct {
                    m |= 1_u64 << bit;
                }
            }
            m
        })
        .collect()
}

fn main() {
    let raw_env = std::env::var(SIMD_ENV_VAR).ok();
    let effective = Isa::env_override();
    let supported: Vec<&str> = Isa::supported_list().into_iter().map(Isa::as_str).collect();
    if let Some(ref raw) = raw_env
        && !raw.trim().is_empty()
        && !raw.trim().eq_ignore_ascii_case("auto")
        && effective.is_none()
    {
        eprintln!(
            "warning: {SIMD_ENV_VAR}={raw:?} is unsupported on this CPU (supported: {supported:?}); falling back to auto"
        );
    }
    println!(
        "# {SIMD_ENV_VAR}={} | effective={} | detected={} | supported={supported:?}",
        raw_env.as_deref().unwrap_or("auto"),
        effective.map(Isa::as_str).unwrap_or("auto"),
        Isa::detect().as_str(),
    );
    let noise = PerlinNoise::new(&mut LegacyRandom::new(0x5eed_1234));
    let mut rng = LegacyRandom::new(0xdead_beef);
    let cases: Vec<(&str, DensityVolume, f64, f64, Option<Vec<u64>>, usize)> = vec![
        (
            "full_5x49x5_lowfreq (y=0.015625)",
            DensityVolume::new([5, 49, 5], [-16, -64, 32], [4, 8, 4]).unwrap(),
            0.015_625,
            0.015_625,
            None,
            4_000,
        ),
        (
            "full_5x49x5_midfreq (y=0.125)",
            DensityVolume::new([5, 49, 5], [-16, -64, 32], [4, 8, 4]).unwrap(),
            0.125,
            0.125,
            None,
            4_000,
        ),
        (
            "full_5x49x5_highfreq (y=0.25)",
            DensityVolume::new([5, 49, 5], [-16, -64, 32], [4, 8, 4]).unwrap(),
            0.25,
            0.25,
            None,
            4_000,
        ),
        (
            "full_5x97x5_climate (y=0.5)",
            DensityVolume::new([5, 97, 5], [-16, -64, 32], [4, 4, 4]).unwrap(),
            0.5,
            0.5,
            None,
            2_000,
        ),
        (
            "sparse_10pct_rand_highfreq (y=0.25)",
            DensityVolume::new([5, 49, 5], [-16, -64, 32], [4, 8, 4]).unwrap(),
            0.25,
            0.25,
            Some(rand_mask(&mut rng, 25, 10)),
            4_000,
        ),
        (
            "sparse_25pct_rand_highfreq (y=0.25)",
            DensityVolume::new([5, 49, 5], [-16, -64, 32], [4, 8, 4]).unwrap(),
            0.25,
            0.25,
            Some(rand_mask(&mut rng, 25, 25)),
            4_000,
        ),
        (
            "sparse_50pct_alt_highfreq (y=0.25)",
            DensityVolume::new([5, 49, 5], [-16, -64, 32], [4, 8, 4]).unwrap(),
            0.25,
            0.25,
            Some(vec![0x0001_5555_5555_5555_u64; 25]),
            4_000,
        ),
        (
            "sparse_50pct_band_highfreq (y=0.25)",
            DensityVolume::new([5, 49, 5], [-16, -64, 32], [4, 8, 4]).unwrap(),
            0.25,
            0.25,
            Some(vec![0x0000_000F_FFFF_FC00_u64; 25]),
            4_000,
        ),
        (
            "sparse_50pct_rand_lowfreq (y=0.015625)",
            DensityVolume::new([5, 49, 5], [-16, -64, 32], [4, 8, 4]).unwrap(),
            0.015_625,
            0.015_625,
            Some(rand_mask(&mut rng, 25, 50)),
            4_000,
        ),
        (
            "sparse_75pct_rand_highfreq (y=0.25)",
            DensityVolume::new([5, 49, 5], [-16, -64, 32], [4, 8, 4]).unwrap(),
            0.25,
            0.25,
            Some(rand_mask(&mut rng, 25, 75)),
            4_000,
        ),
        (
            "sparse_50pct_z1_highfreq (5x49x1)",
            DensityVolume::new([5, 49, 1], [-16, -64, 32], [4, 8, 4]).unwrap(),
            0.25,
            0.25,
            Some(vec![0x0001_5555_5555_5555_u64; 5]),
            8_000,
        ),
    ];

    for (label, vol, xzs, ys, mask, iters) in &cases {
        let mut buf = vec![0.0_f32; vol.size()];
        for _ in 0..200 {
            if let Some(m) = mask {
                noise
                    .add_to_needed(&mut buf, *vol, *xzs, *ys, 0.5, m)
                    .unwrap();
            } else {
                noise.add_to_volume(&mut buf, *vol, *xzs, *ys, 0.5).unwrap();
            }
        }
        let t0 = Instant::now();
        for _ in 0..*iters {
            if let Some(m) = mask {
                noise
                    .add_to_needed(&mut buf, *vol, *xzs, *ys, 0.5, m)
                    .unwrap();
            } else {
                noise.add_to_volume(&mut buf, *vol, *xzs, *ys, 0.5).unwrap();
            }
            std::hint::black_box(&buf[0]);
        }
        let ns = t0.elapsed().as_nanos() as f64 / *iters as f64;
        println!("{label:<42}: {ns:8.1} ns/vol");
    }
}
