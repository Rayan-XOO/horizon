//! The dig's hit-sound cadence: `ServerPlayerGameMode.tick` plays it while
//! `ticksSpentDestroying % 4 == 0`, counted from the break's first ongoing
//! tick (so 4, 8, 12, ...), not from the start's own sound; the window predicts
//! it because a single player's server sends the digger no 2019/2020 of its own.
use super::block_breaking::{dig_level_event, hit_sound_tick};
use horizon_core::profile::GameProfile;

#[test]
fn the_hit_sound_plays_every_fourth_ongoing_dig_tick_after_the_start() {
    // The start's own sound is `startDestroyBlock`'s, not an ongoing tick.
    let ticks: Vec<u32> = (0..13).filter(|&t| hit_sound_tick(t)).collect();
    assert_eq!(ticks, [4, 8, 12]);
}

#[test]
fn only_the_26_3_server_broadcasts_dig_level_events() {
    let native: Vec<_> = (0..=16)
        .map(|t| dig_level_event(GameProfile::V1_21_11, t))
        .collect();
    assert!(native.iter().all(Option::is_none));
    let pinned: Vec<_> = (1..=9)
        .map(|t| dig_level_event(GameProfile::Pinned, t).unwrap())
        .collect();
    assert_eq!(
        pinned,
        [2019, 2019, 2019, 2020, 2019, 2019, 2019, 2020, 2019]
    );
}
