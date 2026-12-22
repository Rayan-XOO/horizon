use super::*;

/// The hook points. Each does nothing in Horizon.
impl Game<'_> {
    /// The client picked the block `state` at `pos` for a random display
    /// tick (vanilla's `Block.animateTick`): told after the tick's vanilla
    /// animate ticks, in pick order. `random` is a copy of the client's
    /// animate random as the pick found it. Client-side.
    pub(in crate::game) fn native_block_animate_tick(
        &mut self,
        state: BlockStateId,
        pos: [i32; 3],
        random: &mut LegacyRandom,
    ) {
        self.fire_block_animate_tick(state, pos, random);
    }

    /// Tell `block_animate_tick` listeners the tick's animate picks, in pick
    /// order. Called only when a mod listens; the picks were collected
    /// during `ClientLevel.animateTick`'s selection.
    pub(in crate::game) fn fire_block_animate_picks(
        &mut self,
        picks: Vec<horizon_client::animate_tick::AnimatePick>,
    ) {
        for mut pick in picks {
            self.native_block_animate_tick(pick.state, pick.pos, &mut pick.random);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_core::random::RandomSource;
    use mod_api::{BlockAnimateTickEvent, ClientHost, Hooks, ModEntry};
    use mod_platform::testing::with_mods;
    use std::sync::{Arc, Mutex};

    /// What the mod heard: (pos, the random's first draw) per pick.
    type Log = Arc<Mutex<Vec<([i32; 3], i64)>>>;

    struct Ambient(Log);
    #[mod_api::__subscriptions]
    impl Hooks for Ambient {
        fn block_animate_tick(&self, _: &mut dyn ClientHost, event: &mut BlockAnimateTickEvent<'_>) {
            let draw = event.random.next_long();
            self.0.lock().unwrap().push((event.pos, draw));
        }
    }

    /// Picks reach a listening mod in order, each with its own random copy:
    /// drawing from one pick's copy moves no other pick's.
    #[test]
    #[ignore = "daily"]
    fn block_animate_picks_reach_a_listening_mod_in_order() {
        let log: Log = Arc::default();
        let mods: mod_api::Mods = vec![ModEntry::new("ambient", Box::new(Ambient(log.clone())))].into();
        with_mods(mods, || {
            crate::game::native_entity_refs::tests::with_game(|game| {
                game.options.execution_role = ExecutionRole::Client;
                let air = game.res.facts().air;
                let picks = vec![
                    horizon_client::animate_tick::AnimatePick {
                        state: air,
                        pos: [1, 64, 2],
                        random: LegacyRandom::new(7),
                    },
                    horizon_client::animate_tick::AnimatePick {
                        state: air,
                        pos: [3, 65, 4],
                        random: LegacyRandom::new(7),
                    },
                ];
                game.fire_block_animate_picks(picks);
            });
        });
        let expected = LegacyRandom::new(7).next_long();
        assert_eq!(
            *log.lock().unwrap(),
            [([1, 64, 2], expected), ([3, 65, 4], expected)]
        );
    }
}
