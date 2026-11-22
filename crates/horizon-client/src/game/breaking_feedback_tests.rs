//! The dig's hit-sound cadence: `MultiPlayerGameMode.continueDestroyBlock`
//! plays it while `destroyTicks % 4 == 0`, `destroyTicks` counted from the
//! break's first dig tick; the window predicts it because the server sends
//! the digger no 2019/2020 of its own.
use super::block_breaking::hit_sound_tick;

#[test]
fn the_hit_sound_plays_on_the_first_dig_tick_and_every_fourth() {
    let ticks: Vec<u32> = (0..12).filter(|&t| hit_sound_tick(t)).collect();
    assert_eq!(ticks, [0, 4, 8]);
}
