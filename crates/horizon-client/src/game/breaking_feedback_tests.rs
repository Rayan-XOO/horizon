//! The dig's hit-sound cadence: `ServerPlayerGameMode.tick` plays it while
//! `ticksSpentDestroying % 4 == 0`, counted from the break's first ongoing
//! tick (so 4, 8, 12, ...), not from the start's own sound; the window predicts
//! it because a single player's server sends the digger no 2019/2020 of its own.
use super::block_breaking::hit_sound_tick;

#[test]
fn the_hit_sound_plays_every_fourth_ongoing_dig_tick_after_the_start() {
    // The start's own sound is `startDestroyBlock`'s, not an ongoing tick.
    let ticks: Vec<u32> = (0..13).filter(|&t| hit_sound_tick(t)).collect();
    assert_eq!(ticks, [4, 8, 12]);
}
