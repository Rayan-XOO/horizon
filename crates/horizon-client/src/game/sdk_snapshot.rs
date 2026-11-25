//! Player and input state shared by the prebuilt mod entry points.
use crate::game::{Game, shield::OFFHAND_SLOT};
use horizon_client::{first_person::Hand, keybinds, pose::Pose};
use horizon_mod_sdk::{
    game::PlayerState,
    input::{HandState, HandSwing, HandUse},
    render::Hand as SdkHand,
};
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

    pub(super) fn sdk_motion(&self) -> Option<horizon_mod_sdk::game::Motion> {
        let player = self.player.as_ref()?;
        Some(horizon_mod_sdk::game::Motion {
            velocity: [player.velocity.x, player.velocity.y, player.velocity.z],
            fall_distance: player.fall_distance,
            on_ground: player.ground.on_ground,
            in_water: player.fluids.was_touching_water,
            eyes_in_water: player.is_under_water(),
        })
    }

    pub(super) fn sdk_hand_state(&self) -> Option<HandState> {
        self.player.as_ref()?;
        let sdk_hand = |hand| match hand {
            Hand::Main => SdkHand::Main,
            Hand::Off => SdkHand::Off,
        };
        let using = self
            .using
            .zip(self.used_hand())
            .and_then(|((slot, ticks), hand)| {
                let stack = self
                    .use_start
                    .item
                    .as_ref()
                    .or_else(|| self.stack_in(slot))?;
                Some(HandUse {
                    hand: sdk_hand(hand),
                    item_id: stack.item.to_string(),
                    elapsed_ticks: ticks,
                    remaining_ticks: (!self.native_input.owns(self.using))
                        .then(|| self.use_duration.saturating_sub_unsigned(ticks).max(0) as u32),
                })
            });
        Some(HandState {
            main_hand_left: self.settings.main_hand_left,
            equip_height: [self.heights.main, self.heights.off],
            swing: self.swing.current.map(|swing| HandSwing {
                hand: sdk_hand(swing.hand),
                progress: self.swing.animation,
                duration_ticks: swing.duration_ticks.max(0) as u32,
            }),
            using,
        })
    }

    /// The logical state after the devices and gameplay controls have applied their mappings.
    pub(super) fn sdk_action_held(&self, name: &str) -> bool {
        if self.player.is_none()
            || !crate::game::key_codes::gameplay_has_keyboard(
                self.screen,
                self.title.is_some(),
                self.screen_over_playing(),
            )
        {
            return false;
        }
        match name {
            "key.attack" => self.left,
            "key.use" => self.right,
            _ => crate::game::native_hooks::MAPPINGS
                .iter()
                .find(|(mapping, _)| *mapping == name)
                .and_then(|(_, key)| *key)
                .is_some_and(|key| self.movement_key_held(key)),
        }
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
                display_name: p
                    .display_name
                    .map(|c| horizon_client::scoreboard::comp_text(&c).plain()),
            })
            .collect()
    }

    /// `net::server_address`: the address this player connected to, as the
    /// server list holds it. Empty on the single-player world, where the
    /// server thread sets no address, and with no server behind the player.
    pub(in crate::game) fn sdk_server_address(&self) -> String {
        self.remote
            .as_ref()
            .map(|r| r.session.address.clone())
            .unwrap_or_default()
    }

    /// `net::connection`: the live facts of the connection this player is on
    /// (the server's view and simulation distances and whether it enforces
    /// secure chat), from `Remote`. `None` on the window's own server thread or
    /// with no remote connection.
    pub(in crate::game) fn sdk_connection(&self) -> Option<horizon_mod_sdk::net::Connection> {
        let r = self.remote.as_ref()?;
        Some(horizon_mod_sdk::net::Connection {
            view_distance: r.view_distance,
            simulation_distance: r.simulation_distance,
            secure_chat: r.enforces_secure_chat,
        })
    }

    /// `net::boss_bars`: the boss bars the client shows this player, in the
    /// order the server added them, with the progress the HUD draws.
    pub(in crate::game) fn sdk_boss_bars(&self) -> Vec<horizon_mod_sdk::net::BossBar> {
        use horizon_client::bossbar::{COLORS, STYLES};
        let now = horizon_client::boss_overlay::now_millis();
        self.boss_overlay
            .bars(now)
            .into_iter()
            .map(|bar| horizon_mod_sdk::net::BossBar {
                name: bar.name.plain(),
                progress: bar.progress,
                color: COLORS.get(bar.color).copied().unwrap_or("white").to_owned(),
                overlay: STYLES
                    .get(bar.overlay)
                    .copied()
                    .unwrap_or("progress")
                    .to_owned(),
            })
            .collect()
    }

    /// `net::titles`: the title, subtitle and action bar the client draws
    /// this player now, dropping the ones whose time has run out.
    pub(in crate::game) fn sdk_titles(&self) -> horizon_mod_sdk::net::Titles {
        let shown = |text: &Option<horizon_client::text::Text>, time: i32| {
            (time > 0).then(|| text.as_ref().map(|t| t.plain())).flatten()
        };
        horizon_mod_sdk::net::Titles {
            title: shown(&self.titles.title, self.titles.time),
            subtitle: shown(&self.titles.subtitle, self.titles.time),
            action_bar: shown(&self.titles.overlay, self.titles.overlay_time),
        }
    }

    /// `net::server_info`: the permission level the server gave this player,
    /// the difficulty (and whether it is locked) and the world border. `None`
    /// with no world behind the player.
    pub(in crate::game) fn sdk_server_info(&self) -> Option<horizon_mod_sdk::net::ServerInfo> {
        use horizon_mod_sdk::net::{ServerInfo, WorldBorder};
        self.player.as_ref()?;
        let border = &self.border;
        let status = match border.status() {
            horizon_client::worldborder::BorderStatus::Growing => "growing",
            horizon_client::worldborder::BorderStatus::Shrinking => "shrinking",
            horizon_client::worldborder::BorderStatus::Stationary => "stationary",
        };
        Some(ServerInfo {
            permission: self.ui.registries.permission.min(4),
            difficulty: self.ui.difficulty,
            difficulty_locked: self.level.difficulty_locked,
            border: Some(WorldBorder {
                center: border.center(),
                size: border.size(),
                target_size: border.target_size(),
                remaining_ticks: border.remaining_ticks(),
                status: status.to_owned(),
            }),
        })
    }
}
