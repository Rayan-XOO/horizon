//! Player and input state shared by the prebuilt mod entry points.
use crate::game::{Game, shield::OFFHAND_SLOT};
use horizon_client::{keybinds, pose::Pose};
use horizon_mod_sdk::game::PlayerState;
use horizon_native_abi::player_flags as flag;

impl Game<'_> {
    pub(in crate::game) fn mod_player_flags(&self) -> Option<u32> {
        let player = self.player.as_ref()?;
        let rowing = self
            .riding
            .and_then(|id| self.boats.iter().find(|b| b.id == id));
        let flags = [
            (flag::SWIMMING, player.swimming),
            (flag::SLEEPING, self.sleeping.is_some() || player.sleeping),
            (flag::OFFHAND, self.offhand.is_some()),
            (flag::IN_WATER, player.fluids.was_touching_water),
            (
                flag::FALLING,
                !player.ground.on_ground
                    && !player.flying
                    && !player.spectator
                    && self.riding.is_none()
                    && player.velocity.y < 0.0,
            ),
            (flag::FALL_FLYING, player.fall_flying),
            (flag::SNEAKING, player.shift_key_down),
            (flag::SPRINTING, player.sprinting),
            (
                flag::CRAWLING,
                player.pose == Pose::Swimming && !player.swimming,
            ),
            (flag::RIDING, self.riding.is_some()),
            (flag::ROWING_LEFT, rowing.is_some_and(|b| b.paddle_state(0))),
            (
                flag::ROWING_RIGHT,
                rowing.is_some_and(|b| b.paddle_state(1)),
            ),
        ];
        Some(
            flags
                .into_iter()
                .filter_map(|(bit, set)| set.then_some(bit))
                .fold(0, |a, b| a | b),
        )
    }

    pub(in crate::game) fn mod_time_since_rest(&self) -> Option<u32> {
        self.player.as_ref()?;
        let stats = self.stats.values.get("minecraft:custom")?;
        u32::try_from(*stats.get("minecraft:time_since_rest")?).ok()
    }

    pub(super) fn mod_refresh_stats(&self) {
        // The client normally only requests statistics when opening the stats
        // screen. Ask at most once every five seconds while a mod can read them.
        if self.player.is_some() && self.remote.is_some() && self.ticks.is_multiple_of(100) {
            use horizon_protocol::packets::play::{ClientCommand, Serverbound};
            self.send(Serverbound::ClientCommand(ClientCommand { action: 1 }));
        }
    }

    pub(super) fn sdk_player_state(&self) -> Option<PlayerState> {
        let flags = self.mod_player_flags()?;
        let is = |flag| flags & flag != 0;
        Some(PlayerState {
            swimming: is(flag::SWIMMING),
            sleeping: is(flag::SLEEPING),
            in_water: is(flag::IN_WATER),
            falling: is(flag::FALLING),
            fall_flying: is(flag::FALL_FLYING),
            sneaking: is(flag::SNEAKING),
            sprinting: is(flag::SPRINTING),
            crawling: is(flag::CRAWLING),
            riding: is(flag::RIDING),
            rowing: [is(flag::ROWING_LEFT), is(flag::ROWING_RIGHT)],
            offhand: self.mod_held(OFFHAND_SLOT).map(super::held),
            time_since_rest: self.mod_time_since_rest(),
            attack_strength: self.attack_strength_scale(),
        })
    }

    pub(super) fn sdk_held_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self
            .physical_keys
            .iter()
            .chain(self.keys.iter())
            .filter_map(|&k| keybinds::key_name(k).map(str::to_owned))
            .chain(
                self.physical_buttons
                    .iter()
                    .map(|&button| keybinds::mouse_name(button)),
            )
            .collect();
        if self.left {
            keys.push("key.mouse.left".into());
        }
        if self.right {
            keys.push("key.mouse.right".into());
        }
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// `net::players`: the server's tab list as the client holds it.
    pub(in crate::game) fn sdk_players(&self) -> Vec<horizon_mod_sdk::net::Player> {
        let Some(remote) = self.remote.as_ref() else {
            return Vec::new();
        };
        remote
            .tab_player_list()
            .into_iter()
            .map(|(p, me)| horizon_mod_sdk::net::Player {
                uuid: p.uuid,
                name: p.name,
                game_mode: p.game_mode,
                latency: p.latency,
                me,
            })
            .collect()
    }
}
