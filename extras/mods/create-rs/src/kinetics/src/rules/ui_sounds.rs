//! The tick `AllSoundEvents.SCROLL_VALUE` makes on the client's screens: `ValueSettingsScreen`'s hover over its board
//! and `ScrollInput.mouseScrolled`, with no game types. The glue queues what these decide and plays it from the client's
//! tick (a screen hook has no way to play a sound itself): `machines/soundscape.rs`.

use super::value_box_board::Settings;

/// `AllSoundEvents.SCROLL_VALUE.getMainEvent()`.
pub const SCROLL_VALUE: &str = "create:scroll_value";
/// `SimpleSoundInstance.forUI(.., pitch, 0.25F)`: the board's tick is quiet.
pub const HOVER_VOLUME: f32 = 0.25;

/// A sound for the interface (`SimpleSoundInstance.forUI`): which event, how loud and at what pitch.
#[derive(Clone, Debug, PartialEq)]
pub struct UiSound {
    pub event: &'static str,
    pub volume: f32,
    pub pitch: f32,
}

/// `Mth.lerp(delta, start, end)`.
fn lerp(delta: f32, start: f32, end: f32) -> f32 {
    start + delta * (end - start)
}

/// `ValueSettingsScreen.renderWindow`'s pitch: the hovered value's share of the board's maximum, from 1.15 to 1.5.
pub fn hover_pitch(value: i32, max_value: i32) -> f32 {
    lerp(value as f32 / max_value as f32, 1.15, 1.5)
}

/// `ScrollInput.mouseScrolled`'s pitch: `1.5 + 0.1 * (state - min) / (max - min)` (the sound is at full volume).
pub fn scroll_input_pitch(state: i32, min: i32, max: i32) -> f32 {
    1.5 + 0.1 * (state - min) as f32 / (max - min) as f32
}

/// What a `ScrollInput` turned by the wheel sounds like, once for each wheel turn that changes the state.
pub fn scroll_input(state: i32, min: i32, max: i32) -> UiSound {
    UiSound { event: SCROLL_VALUE, volume: 1.0, pitch: scroll_input_pitch(state, min, max) }
}

/// `ValueSettingsScreen`'s `ticksOpen`, `soundCoolDown` and `lastHovered`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoverSound {
    ticks_open: u32,
    cooldown: u8,
    last: Settings,
}

impl Default for HoverSound {
    fn default() -> Self {
        // `new ValueSettings(-1, -1)`.
        Self { ticks_open: 0, cooldown: 0, last: Settings { row: -1, value: -1 } }
    }
}

impl HoverSound {
    /// `ValueSettingsScreen.tick`.
    pub fn tick(&mut self) {
        self.ticks_open += 1;
        self.cooldown = self.cooldown.saturating_sub(1);
    }

    /// One frame of `renderWindow`: the value now under the pointer. A new one makes the tick, at most once a game tick, and
    /// not in the first tick the board is open.
    pub fn hovered(&mut self, closest: Settings, max_value: i32) -> Option<UiSound> {
        if self.ticks_open < 1 {
            return None;
        }
        let mut sound = None;
        if closest != self.last && self.cooldown == 0 {
            sound = Some(UiSound { event: SCROLL_VALUE, volume: HOVER_VOLUME, pitch: hover_pitch(closest.value, max_value) });
            self.cooldown = 1;
        }
        self.last = closest;
        sound
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(value: i32) -> Settings {
        Settings { row: 0, value }
    }

    #[test]
    fn the_pitch_rises_with_the_value() {
        assert!((hover_pitch(0, 100) - 1.15).abs() < 1e-6);
        assert!((hover_pitch(100, 100) - 1.5).abs() < 1e-6);
        assert!((scroll_input_pitch(5, 0, 10) - 1.55).abs() < 1e-6);
        assert_eq!(scroll_input(0, 0, 10).volume, 1.0);
    }

    #[test]
    fn the_board_is_silent_until_a_tick_has_passed_and_ticks_once_a_tick() {
        let mut hover = HoverSound::default();
        assert_eq!(hover.hovered(at(3), 10), None);
        hover.tick();
        // The first hovered value ticks (the last was -1).
        let first = hover.hovered(at(3), 10).expect("a new value");
        assert_eq!((first.event, first.volume), (SCROLL_VALUE, 0.25));
        // Moving on in the same tick is quiet, the one after that is not.
        assert_eq!(hover.hovered(at(4), 10), None);
        hover.tick();
        assert!(hover.hovered(at(5), 10).is_some());
        // The same value again makes no sound.
        hover.tick();
        assert_eq!(hover.hovered(at(5), 10), None);
    }

    #[test]
    fn a_value_passed_over_in_the_cooldown_is_not_made_up_for() {
        let mut hover = HoverSound::default();
        hover.tick();
        assert!(hover.hovered(at(1), 10).is_some());
        assert_eq!(hover.hovered(at(2), 10), None);
        hover.tick();
        // 2 was remembered as last, so staying on it is silent.
        assert_eq!(hover.hovered(at(2), 10), None);
    }
}
