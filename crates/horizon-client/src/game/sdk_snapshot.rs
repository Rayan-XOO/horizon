//! Player and input state shared by the prebuilt mod entry points.
use crate::game::{Game, native_claimed_items::NativeHeldItem, shield::OFFHAND_SLOT};
use horizon_client::{first_person::Hand, keybinds, pose::Pose};
use horizon_mod_sdk::{
    game::{BoatRowing, PlayerState, SleepState},
    input::{HandFrame, HandState, HandSwing, HandUse},
    render::Hand as SdkHand,
};
use horizon_native_abi::player_flags as flag;
use winit::{event::MouseButton, keyboard::KeyCode};

impl Game<'_> {
    pub(in crate::game) fn mod_player_flags(&self) -> Option<u32> {
        let player = self.player.as_ref()?;
        let rowing = self.sdk_ridden_boat();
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

    /// `world::time_since_rest`: the player's `time_since_rest` statistic the
    /// mod may read in any callback. `None` outside a world or before the
    /// statistic is known.
    pub(in crate::game) fn sdk_time_since_rest(&self) -> Option<u32> {
        self.mod_time_since_rest()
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

    fn sdk_ridden_boat(&self) -> Option<&crate::game::boats::Boat> {
        let id = self.riding?;
        self.boats.iter().find(|boat| boat.id == id)
    }

    pub(super) fn sdk_boat_rowing(&self) -> Option<BoatRowing> {
        self.player.as_ref()?;
        let boat = self.sdk_ridden_boat()?;
        let partial_tick = self.clock.fraction() as f32;
        Some(BoatRowing {
            boat_id: boat.id,
            phase: [0, 1].map(|side| {
                boat.paddle_state(side)
                    .then(|| boat.rowing_time(side, partial_tick))
            }),
        })
    }

    pub(super) fn sdk_sleep_state(&self) -> Option<SleepState> {
        self.player.as_ref()?;
        let state = match (self.sleeping, self.sleep_timer) {
            (Some(bed), ticks) => SleepState::Sleeping {
                bed,
                elapsed_ticks: ticks.min(100),
            },
            (None, ticks @ 100..=109) => SleepState::Waking {
                elapsed_ticks: ticks - 100,
            },
            (None, _) => SleepState::Awake,
        };
        Some(state)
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

    pub(super) fn sdk_hand_frame(&self) -> Option<HandFrame> {
        self.player.as_ref()?;
        let (equip_height, swing_progress) =
            self.first_person_hand_animation(self.clock.camera_fraction() as f32);
        let items = std::array::from_fn(|hand| {
            let (slot, stack) = &self.visible_hands[hand];
            let slot = if hand == 0 { *slot } else { OFFHAND_SLOT };
            stack
                .as_ref()
                .map(|stack| super::held(NativeHeldItem::from_stack(slot, stack)))
        });
        Some(HandFrame {
            equip_height,
            swing_progress,
            items,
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
        held_key_names(
            &self.physical_keys,
            &self.keys,
            &self.physical_buttons,
            self.left,
            self.right,
        )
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

    /// `net::tab_players`: the tab list exactly as the overlay draws it now
    /// (`PlayerTabOverlay.getPlayerInfos` order: a higher list order first,
    /// spectators last, then team name, then profile name ignoring case, at
    /// most 80 rows), hidden players skipped. Empty while the list is down and
    /// with no server, like the overlay. Each row says whether its name shows
    /// in the drawing colour and whether its head is a spectator's.
    pub(in crate::game) fn sdk_tab_players(&self) -> Vec<horizon_mod_sdk::net::TabPlayer> {
        use horizon_client::scoreboard as sb;
        let Some(remote) = self.remote.as_ref() else {
            return Vec::new();
        };
        if !self.tab_list.is_visible() {
            return Vec::new();
        }
        // The list draws every listed entry; `listed` is the server's seen set,
        // so an entry the server removed is not in it and does not show.
        let players: Vec<_> = remote
            .tab_player_list()
            .into_iter()
            .map(|(p, _)| p)
            .collect();
        let board = &self.score.board;
        let me = remote.profile();
        horizon_client::tab_list::sorted_players(&players, board)
            .into_iter()
            .map(|p| {
                let drawn = horizon_client::tab_list::name_for_display(p, board);
                let team = board.players_team(&p.name);
                horizon_mod_sdk::net::TabPlayer {
                    uuid: p.uuid,
                    name: p.name.clone(),
                    display_name: p.display_name.as_ref().map(|c| sb::comp_text(c).plain()),
                    drawn_name: drawn.plain(),
                    team: team.map(|t| t.name.clone()),
                    game_mode: p.game_mode,
                    latency: p.latency,
                    me: p.uuid == me,
                    spectator: p.game_mode == 3,
                    list_order: p.list_order,
                }
            })
            .collect()
    }

    /// `net::tab_rows`: each row of the drawn tab list with the score column
    /// and the ping icon the overlay draws (`PlayerTabOverlay.render`: the
    /// row's `list` objective score, text or hearts, and its ping sprite for
    /// a known latency), so a mod that hides `VanillaLayer::TabList` can draw
    /// the same rows back. Same rows and order as `sdk_tab_players`.
    pub(in crate::game) fn sdk_tab_rows(&self) -> Vec<horizon_mod_sdk::net::TabRow> {
        let players = self.sdk_tab_players();
        if players.is_empty() {
            return Vec::new();
        }
        let board = &self.score.board;
        let objective = board.display_objective(horizon_client::scoreboard::SLOT_LIST);
        let online_mode = self.remote.as_ref().is_some_and(|r| r.online_mode);
        // The per-profile "show hat" the overlay passes to `PlayerFaceExtractor`
        // (`PlayerInfo.modelCustomisation`), keyed by uuid so each row draws the
        // same hat the vanilla list would.
        let hats: std::collections::HashMap<u128, bool> = self
            .remote
            .as_ref()
            .map(|r| {
                r.tab_player_list()
                    .into_iter()
                    .map(|(p, _)| (p.uuid, p.show_hat))
                    .collect()
            })
            .unwrap_or_default();
        let skins: std::collections::HashMap<u128, String> = self
            .remote
            .as_ref()
            .map(|r| r.skins.clone())
            .unwrap_or_default();
        let faces = self.remote.is_some();
        tab_rows_from(players, board, objective, online_mode, faces, &skins, &hats)
    }

    /// `net::player_skin`: the head sprite of one listed profile, read from
    /// the client's resolved skins even when the tab list is not drawn.
    pub(in crate::game) fn sdk_player_skin(&self, uuid: u128) -> String {
        player_skin_from(self.remote.as_ref().map(|r| &r.skins), uuid)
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

    /// `net::channels`: the plugin channels the server registered on this
    /// connection (`minecraft:register`/`minecraft:unregister`), in
    /// registration order. Empty on the single-player world and with no server
    /// behind the player.
    pub(in crate::game) fn sdk_channels(&self) -> Vec<String> {
        self.remote
            .as_ref()
            .map(|r| r.channels.clone())
            .unwrap_or_default()
    }

    /// `net::latency_history`: the ping samples the F3+3 chart logs, oldest
    /// first. Empty on the single-player world and with no samples yet.
    pub(in crate::game) fn sdk_latency_history(&self) -> Vec<i32> {
        self.debug_charts
            .ping
            .values()
            .map(|ms| i32::try_from(ms).unwrap_or(if ms < 0 { i32::MIN } else { i32::MAX }))
            .collect()
    }

    /// `net::server_players`: the players on this server, as the server
    /// holds them. Empty in a client window, where there is no host.
    pub(in crate::game) fn sdk_server_players(&self) -> Vec<horizon_mod_sdk::net::ServerPlayer> {
        let players = self.native_server_players();
        let rows: Vec<_> = players
            .iter()
            .map(|p| {
                (
                    p.uuid,
                    p.name.as_str(),
                    p.latency,
                    p.game_mode,
                    p.dimension.as_str(),
                    p.permission,
                )
            })
            .collect();
        server_player_rows(&rows)
    }

    /// `net::server_list_name`: the tab-list name a server mod set for one
    /// connected player, as plain text. None when they are offline or have
    /// no name set.
    pub(in crate::game) fn sdk_server_list_name(&self, player: u128) -> Option<String> {
        self.lan.as_ref()?.hub.sdk_list_name(player)
    }

    /// `net::server_nickname`: the nickname a server mod set for one connected
    /// player, as plain text. None when they are offline or have no nickname.
    pub(in crate::game) fn sdk_server_nickname(&self, player: u128) -> Option<String> {
        self.lan.as_ref()?.hub.sdk_nickname(player)
    }

    /// `net::server_display_name`: the chat display name a server mod set for
    /// one connected player, as plain text. None when they are offline or
    /// have no name set.
    pub(in crate::game) fn sdk_server_display_name(&self, player: u128) -> Option<String> {
        self.lan.as_ref()?.hub.sdk_display_name(player)
    }

    /// `net::server_list_latency`: the ping override a server mod set for one
    /// connected player's tab row. None when they are offline or no override
    /// was set.
    pub(in crate::game) fn sdk_server_list_latency(&self, player: u128) -> Option<i32> {
        self.lan.as_ref()?.hub.sdk_list_latency(player)
    }

    /// `net::server_list_order`: the tab-row order a server mod set for one
    /// connected player. None when they are offline or no order was set.
    pub(in crate::game) fn sdk_server_list_order(&self, player: u128) -> Option<i32> {
        self.lan.as_ref()?.hub.sdk_list_order(player)
    }

    /// The three server-half name lookups share one host answer. The display
    /// name must be routed here too or the SDK read always sees `None`.
    pub(super) fn is_server_name_read(lookup: u32) -> bool {
        lookup == horizon_mod_sdk::net::SERVER_LIST_NAME_READ
            || lookup == horizon_mod_sdk::net::SERVER_NICKNAME_READ
            || lookup == horizon_mod_sdk::net::SERVER_DISPLAY_NAME_READ
    }

    /// The server-side tab name, nickname or chat name a server mod set for
    /// one connected player, as plain text, chosen by the SDK lookup that
    /// asked for it.
    pub(in crate::game) fn sdk_server_name(&self, lookup: u32, player: u128) -> Option<String> {
        if lookup == horizon_mod_sdk::net::SERVER_LIST_NAME_READ {
            self.sdk_server_list_name(player)
        } else if lookup == horizon_mod_sdk::net::SERVER_DISPLAY_NAME_READ {
            self.sdk_server_display_name(player)
        } else {
            self.sdk_server_nickname(player)
        }
    }

    /// `net::player_client`: what one connected player's client told the server
    /// about itself. None in a client window and for a player who is not on.
    pub(in crate::game) fn sdk_player_client(
        &self,
        player: u128,
    ) -> Option<horizon_mod_sdk::net::PlayerClient> {
        self.native_player_client(player)
            .as_ref()
            .map(player_client_row)
    }

    /// `net::server_player_state`: one connected player's live body state
    /// (health, food, saturation, experience, movement flags). None in a
    /// client window and for a player who is not placed yet.
    pub(in crate::game) fn sdk_server_player_state(
        &self,
        player: u128,
    ) -> Option<horizon_mod_sdk::net::PlayerState> {
        let host = self.lan.as_ref()?;
        let g = host.hub.guests.iter().find(|g| g.placed && g.uuid == player)?;
        Some(player_state_row(g))
    }

    /// `net::entities`: the entities the server has added to this client level
    /// and still tracks, by id, with the type and position the server last
    /// sent. Empty on the single-player world (no remote) and with no server
    /// behind the player.
    pub(in crate::game) fn sdk_entities(&self) -> Vec<horizon_mod_sdk::net::Entity> {
        let Some(remote) = self.remote.as_ref() else {
            return Vec::new();
        };
        remote
            .tracked_entities()
            .into_iter()
            .map(|(id, kind, position, name)| horizon_mod_sdk::net::Entity {
                id,
                kind: kind.to_owned(),
                position,
                name: name.map(str::to_owned),
            })
            .collect()
    }

    /// The original, name-less `net::entities` answer, for a wire v1 mod that
    /// only knows `ENTITIES_READ`: `(id, kind, position)` without the custom
    /// name the newer lookup carries.
    pub(in crate::game) fn sdk_entities_v1(&self) -> Vec<(i32, String, [f64; 3])> {
        let Some(remote) = self.remote.as_ref() else {
            return Vec::new();
        };
        remote
            .tracked_entities()
            .into_iter()
            .map(|(id, kind, position, _name)| (id, kind.to_owned(), position))
            .collect()
    }

    /// `net::server_links`: the links the server published on this connection
    /// (`connection.serverLinks()`), in the order it sent them, the same list
    /// the pause menu's "Server Links..." screen offers. Each label is drawn
    /// like the menu draws it, and the URL already passed the game's own check
    /// (`trusted`). Empty on the single-player world and with no server behind
    /// the player.
    pub(in crate::game) fn sdk_server_links(&self) -> Vec<horizon_mod_sdk::net::ServerLink> {
        server_link_rows(self.server_links())
    }

    /// `net::chat_rows`: the lines the chat box shows now, oldest first, only
    /// the messages the Chat option lets show (`visibleMessagesFilter`), each
    /// as plain text with where it came from (`GuiMessageSource`). A mod that
    /// hides `VanillaLayer::Chat` reads these to draw the same lines back.
    /// Empty while the Chat option's visibility is `Hidden`, which draws no
    /// chat layer at all.
    pub(in crate::game) fn sdk_chat_rows(&self) -> Vec<horizon_mod_sdk::net::ChatRow> {
        use horizon_mod_sdk::net::{ChatRow, ChatSource};
        if !self.chat_abilities().receive_system_messages {
            return Vec::new();
        }
        self.ui
            .chat
            .shown_messages(100)
            .into_iter()
            .map(|(text, source)| ChatRow {
                text,
                source: match source {
                    horizon_client::chat::ChatSource::Player => ChatSource::Player,
                    horizon_client::chat::ChatSource::Server => ChatSource::Server,
                    horizon_client::chat::ChatSource::Client => ChatSource::Client,
                },
            })
            .collect()
    }

    /// `net::hud_layers`: which vanilla HUD layers this frame draws, read from
    /// the same switches the HUD itself tests each frame (F1, the chat
    /// visibility option, the GUI scale's health bar) plus the per-frame hides
    /// `hud::hide_layer` puts on top. The list order matches `VanillaLayer`.
    pub(in crate::game) fn sdk_hud_layers(&self) -> Vec<horizon_mod_sdk::hud::VanillaLayer> {
        use horizon_mod_sdk::hud::VanillaLayer;
        VanillaLayer::ALL
            .into_iter()
            .filter(|layer| self.vanilla_layer_drawn(*layer))
            .filter(|layer| !self.sdk_layer_hidden(layer.id()))
            .collect()
    }

    /// Whether the vanilla HUD itself would draw `layer` this frame, from the
    /// same switches `render` tests: F1 (`Options.hideGui`) takes every layer,
    /// a spectator keeps only the boss bar, the chat option decides the chat,
    /// and a layer with nothing to show (no bars, no objective, no title, the
    /// hotbar/health while a screen hides the HUD) is not listed either.
    fn vanilla_layer_drawn(&self, layer: horizon_mod_sdk::hud::VanillaLayer) -> bool {
        use horizon_mod_sdk::hud::VanillaLayer;
        if self.ui.hide_gui || self.player.is_none() {
            return false;
        }
        let spectator = self.mode_id() == 3;
        if spectator && layer != VanillaLayer::BossOverlay {
            return false;
        }
        match layer {
            VanillaLayer::BossOverlay => !self
                .boss_overlay
                .bars(horizon_client::boss_overlay::now_millis())
                .is_empty(),
            VanillaLayer::Chat => self.chat_abilities().receive_system_messages,
            VanillaLayer::Crosshair => self.camera_type.first_person(),
            VanillaLayer::Effects => !self.potions.effects.list.is_empty(),
            VanillaLayer::Hotbar => true,
            VanillaLayer::PlayerHealth => !self.creative,
            VanillaLayer::ScoreboardSidebar => self.sidebar_objective().is_some(),
            VanillaLayer::TabList => self.tab_list.is_visible(),
            VanillaLayer::Title => self.titles.time > 0,
        }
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

    /// `net::send_state`: the live answer to the send gates the tick snapshot
    /// used before. A mod calling `net::send` or `chat::tell` from `Mod::frame`
    /// gets the state of this frame, not the title screen's last snapshot.
    pub(in crate::game) fn sdk_send_state(&self) -> horizon_mod_sdk::net::SendState {
        let server = if self.options.dedicated.is_some() {
            horizon_mod_sdk::Server::Dedicated
        } else if self.serving.is_some() || self.integrated.is_some() || self.remote.is_some() {
            horizon_mod_sdk::Server::Integrated
        } else {
            horizon_mod_sdk::Server::None
        };
        horizon_mod_sdk::net::SendState {
            server,
            mod_net: self.remote.as_ref().is_some_and(|r| r.mod_net),
        }
    }

    /// `net::serverbound_ready`: the play-state test the native packet sender
    /// uses, so a mod does not queue a packet the host would drop while the
    /// connection joins or reconfigures.
    pub(in crate::game) fn sdk_serverbound_ready(&self) -> bool {
        self.remote
            .as_ref()
            .is_some_and(|r| r.joined && r.reconfiguring.is_none())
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
            (time > 0)
                .then(|| text.as_ref().map(|t| t.plain()))
                .flatten()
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

    /// `game::stats`: one value of the player's statistics by type and key
    /// (`minecraft:custom`/`jump`, the ids `/scoreboard` and the stats screen
    /// use), or `None` when that statistic was never counted. With no world
    /// behind the player every statistic reads as `None`.
    pub(in crate::game) fn sdk_stat(&self, kind: &str, key: &str) -> Option<i32> {
        self.player.as_ref()?;
        // Both ids are kept namespaced; a bare `custom` or `jump` means the
        // `minecraft:` one, as `/scoreboard` and the stats screen read them.
        let namespaced = |id: &str| -> String {
            if id.contains(':') {
                id.to_owned()
            } else {
                format!("minecraft:{id}")
            }
        };
        self.stats
            .values
            .get(&namespaced(kind))
            .and_then(|row| row.get(&namespaced(key)))
            .copied()
    }

    /// `game::weather`: the player's level weather as the server sets it
    /// (`Level.isRaining`, `getRainLevel`, `getThunderLevel`). The levels are
    /// converged at the drawn target; `None` with no player behind the client.
    pub(in crate::game) fn sdk_weather(&self) -> Option<horizon_mod_sdk::game::Weather> {
        self.player.as_ref()?;
        let (rain, thunder) = self.weather_levels(1.0);
        let has_weather = self.can_have_weather();
        Some(horizon_mod_sdk::game::Weather {
            raining: has_weather && self.world.weather.raining,
            thundering: has_weather && self.world.weather.thundering,
            rain,
            thunder,
        })
    }
}

/// The pause menu's links as `net::server_links` reports them: the same order,
/// the label the menu draws and the URL after the game's own check.
fn server_link_rows(
    links: &[horizon_protocol::packets::configuration::ServerLink],
) -> Vec<horizon_mod_sdk::net::ServerLink> {
    links
        .iter()
        .map(|link| {
            let (label, kind) = crate::game::server_links::link_label_plain(link);
            horizon_mod_sdk::net::ServerLink {
                label,
                kind,
                url: link.link.clone(),
            }
        })
        .collect()
}

/// The resolved skin sprite for a listed profile, or the vanilla default for
/// its uuid while the texture is still on its way (or with no server at all).
fn player_skin_from(skins: Option<&std::collections::HashMap<u128, String>>, uuid: u128) -> String {
    skins
        .and_then(|s| s.get(&uuid))
        .cloned()
        .unwrap_or_else(|| horizon_client::tab_list::default_skin(uuid).to_owned())
}

/// `net::tab_rows`: the drawn tab list rebuilt from the rows `sdk_tab_players`
/// already sorted. Each row carries the score column (`sdk_tab_score`), the
/// ping icon for its latency, and, when heads are drawn, the face and the
/// per-profile hat the vanilla list passes to `PlayerFaceExtractor`
/// (`PlayerInfo.modelCustomisation`; a profile that never set it keeps the
/// hat, vanilla's default). `skins` maps a player's uuid to its downloaded
/// skin; a player without one draws the default skin for its uuid.
#[allow(clippy::too_many_arguments)]
fn tab_rows_from(
    players: Vec<horizon_mod_sdk::net::TabPlayer>,
    board: &horizon_client::scoreboard::Scoreboard,
    objective: Option<&horizon_client::scoreboard::Objective>,
    online_mode: bool,
    faces: bool,
    skins: &std::collections::HashMap<u128, String>,
    hats: &std::collections::HashMap<u128, bool>,
) -> Vec<horizon_mod_sdk::net::TabRow> {
    players
        .into_iter()
        .map(|p| {
            let face = faces.then(|| {
                skins
                    .get(&p.uuid)
                    .cloned()
                    .unwrap_or_else(|| horizon_client::tab_list::default_skin(p.uuid).to_owned())
            });
            let score =
                crate::game::scoreboard::sdk_tab_score(board, objective, &p.name, p.spectator);
            horizon_mod_sdk::net::TabRow {
                uuid: p.uuid,
                drawn_name: p.drawn_name,
                spectator: p.spectator,
                latency: p.latency,
                ping_icon: p.latency > 0,
                ping_sprite: horizon_client::tab_list::ping_sprite(p.latency).to_owned(),
                head: online_mode && face.is_some(),
                face,
                hat: hats.get(&p.uuid).copied().unwrap_or(true),
                score,
            }
        })
        .collect()
}

/// The server's player rows, in the order the host lists them. Kept apart
/// from `Game` so the fields a mod reads are checked without a server.
fn server_player_rows(
    rows: &[(u128, &str, i32, i32, &str, u8)],
) -> Vec<horizon_mod_sdk::net::ServerPlayer> {
    rows.iter()
        .map(|&(uuid, name, latency, game_mode, dimension, permission)| {
            horizon_mod_sdk::net::ServerPlayer {
                uuid,
                name: name.to_owned(),
                latency,
                game_mode,
                dimension: dimension.to_owned(),
                permission,
            }
        })
        .collect()
}

/// One connected player's live body state, kept apart from `Game` so the
/// fields a mod sees are checked without a running hub and share the
/// blocking rule the native hook already applies.
fn player_state_row(g: &horizon_client::lan::guest::Guest) -> horizon_mod_sdk::net::PlayerState {
    let using_item = g.living_flags & 1 != 0;
    let using_slot = if g.living_flags & 2 != 0 {
        OFFHAND_SLOT
    } else {
        g.selected
    };
    let blocking = using_item
        && g.inventory
            .get(using_slot)
            .and_then(|s| s.as_ref())
            .is_some_and(|s| &*s.item == "minecraft:shield");
    horizon_mod_sdk::net::PlayerState {
        health: g.health,
        food: g.food,
        saturation: g.saturation,
        xp_level: g.xp_level,
        xp_progress: g.xp_progress,
        sprinting: g.sprinting,
        sneaking: g.sneaking,
        gliding: g.fall_flying,
        on_ground: g.on_ground,
        using_item,
        blocking,
    }
}

/// The client facts a server half reads, kept apart from `Game` so the fields
/// a mod sees are checked without a running hub.
fn player_client_row(
    info: &crate::mod_api::NativeClientInfo,
) -> horizon_mod_sdk::net::PlayerClient {
    horizon_mod_sdk::net::PlayerClient {
        brand: info.brand.clone(),
        language: info.language.clone(),
        view_distance: info.view_distance,
        chat_visibility: info.chat_visibility,
        main_hand: info.main_hand,
        particle_status: info.particle_status,
        sent_chunks: info.sent_chunks,
        wire_bytes: info.wire_bytes,
    }
}

fn held_key_names<'a>(
    physical_keys: impl IntoIterator<Item = &'a KeyCode>,
    keys: impl IntoIterator<Item = &'a KeyCode>,
    physical_buttons: impl IntoIterator<Item = &'a MouseButton>,
    left: bool,
    right: bool,
) -> Vec<String> {
    let mut names: Vec<String> = physical_keys
        .into_iter()
        .chain(keys)
        .filter_map(|&key| keybinds::key_name(key).map(str::to_owned))
        .chain(
            physical_buttons
                .into_iter()
                .map(|&button| keybinds::mouse_name(button)),
        )
        .collect();
    if left {
        names.push("key.mouse.left".into());
    }
    if right {
        names.push("key.mouse.right".into());
    }
    names.sort_unstable();
    names.dedup();
    names
}

#[cfg(test)]
mod server_player_tests {
    #[test]
    fn server_players_keep_the_uuid_ping_mode_and_dimension() {
        let rows = super::server_player_rows(&[
            (0x1234, "Alice", 42, 1, "minecraft:overworld", 4),
            (0xabcd, "Bob", -1, 3, "minecraft:the_end", 0),
        ]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].uuid, 0x1234);
        assert_eq!(rows[0].name, "Alice");
        assert_eq!(rows[0].latency, 42);
        assert_eq!(rows[0].game_mode, 1);
        assert_eq!(rows[0].dimension, "minecraft:overworld");
        assert_eq!(rows[0].permission, 4);
        assert_eq!(rows[1].uuid, 0xabcd);
        assert_eq!(rows[1].latency, -1);
        assert_eq!(rows[1].game_mode, 3);
        assert_eq!(rows[1].dimension, "minecraft:the_end");
        assert!(super::server_player_rows(&[]).is_empty());
    }
}

#[cfg(test)]
mod player_client_tests {
    use crate::mod_api::NativeClientInfo;

    #[test]
    fn player_client_rows_carry_the_brand_settings_and_wire_counts() {
        let info = NativeClientInfo {
            brand: "fabric".into(),
            language: "en_us".into(),
            view_distance: 12,
            chat_visibility: 1,
            main_hand: 1,
            particle_status: 2,
            sent_chunks: 441,
            wire_bytes: Some((1234, 5678)),
        };
        let row = super::player_client_row(&info);
        assert_eq!(row.brand, "fabric");
        assert_eq!(row.language, "en_us");
        assert_eq!(row.view_distance, 12);
        assert_eq!(row.chat_visibility, 1);
        assert_eq!(row.main_hand, 1);
        assert_eq!(row.particle_status, 2);
        assert_eq!(row.sent_chunks, 441);
        assert_eq!(row.wire_bytes, Some((1234, 5678)));
    }
}

#[cfg(test)]
mod player_skin_tests {
    use std::collections::HashMap;

    /// The downloaded skin wins for its uuid; every other profile, including
    /// one read with no connection at all, gets the vanilla default skin.
    #[test]
    fn a_resolved_skin_wins_and_other_profiles_get_their_default() {
        let mut skins = HashMap::new();
        skins.insert(0x1234u128, "entity/player/slim/ari".to_owned());
        assert_eq!(
            super::player_skin_from(Some(&skins), 0x1234),
            "entity/player/slim/ari"
        );
        assert_eq!(
            super::player_skin_from(Some(&skins), 0xabcd),
            "entity/player/slim/sunny"
        );
        assert_eq!(
            super::player_skin_from(None, 0x1234),
            "entity/player/wide/sunny"
        );
    }
}

#[cfg(test)]
mod tab_rows_tests {
    use horizon_client::scoreboard::Scoreboard;
    use horizon_mod_sdk::net::TabPlayer;

    fn row(uuid: u128, name: &str, latency: i32) -> TabPlayer {
        TabPlayer {
            uuid,
            name: name.into(),
            display_name: None,
            drawn_name: name.into(),
            team: None,
            game_mode: 0,
            latency,
            me: false,
            spectator: false,
            list_order: 0,
        }
    }

    /// A row draws the same hat the vanilla list would: a profile that hid its
    /// hat shows none, one that never set it keeps the default hat, and a
    /// hidden head still reports its hat for when heads come back.
    #[test]
    fn tab_rows_keep_each_profiles_hat_and_default_to_hidden() {
        use std::collections::HashMap;
        let board = Scoreboard::default();
        let mut hats = HashMap::new();
        hats.insert(0xabcd, false);
        let mut skins = HashMap::new();
        skins.insert(0x1234u128, "bob.png".to_owned());
        let players = vec![row(0x1234, "Bob", 12), row(0xabcd, "Alex", -1)];
        let rows = super::tab_rows_from(players, &board, None, true, true, &skins, &hats);
        assert_eq!(rows.len(), 2);
        // Bob never set the hat: default on, his downloaded skin is the face.
        assert!(rows[0].head);
        assert!(rows[0].hat);
        assert_eq!(rows[0].face.as_deref(), Some("bob.png"));
        assert_eq!(rows[0].ping_sprite, "icon/ping_5");
        // Alex hid the hat: no hat even though the head is drawn; no skin yet,
        // so the default skin for his uuid.
        assert!(rows[1].head);
        assert!(!rows[1].hat);
        assert_eq!(
            rows[1].face.as_deref(),
            Some(horizon_client::tab_list::default_skin(0xabcd))
        );
        assert_eq!(rows[1].ping_sprite, "icon/ping_unknown");
        // Offline mode: no head and no face, but the hat choice is kept.
        let rows = super::tab_rows_from(
            vec![row(0x1234, "Bob", 12)],
            &board,
            None,
            false,
            true,
            &skins,
            &hats,
        );
        assert!(!rows[0].head);
        // The face is still known, only the head is not drawn.
        assert_eq!(rows[0].face.as_deref(), Some("bob.png"));
        assert!(rows[0].hat);
    }
}

#[cfg(test)]
mod server_links_tests {
    use horizon_client::text::Text;
    use horizon_protocol::packets::configuration::{ServerLink, ServerLinkKind};
    use horizon_world::nbt::Tag;

    /// A mod sees the same links the pause menu lists, in that order: a known
    /// link keeps its id, a custom one has none, an unknown id reads as the
    /// menu's fallback, and no connection yields no links.
    #[test]
    fn server_links_keep_order_labels_kinds_and_urls() {
        let links = vec![
            ServerLink {
                kind: ServerLinkKind::Known(6),
                link: "https://example.com/site".into(),
            },
            ServerLink {
                kind: ServerLinkKind::Custom(Tag::String("Rules".into())),
                link: "https://example.com/rules".into(),
            },
            ServerLink {
                kind: ServerLinkKind::Known(999),
                link: "https://example.com/bug".into(),
            },
        ];
        let rows = super::server_link_rows(&links);
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[0].label,
            Text::translate("known_server_link.website", &[]).plain()
        );
        assert_eq!(rows[1].label, "Rules");
        assert_eq!(
            rows[2].label,
            Text::translate("known_server_link.report_bug", &[]).plain()
        );
        assert_eq!(
            rows.iter().map(|row| row.kind).collect::<Vec<_>>(),
            vec![Some(6), None, Some(0)]
        );
        assert_eq!(
            rows.iter().map(|row| row.url.as_str()).collect::<Vec<_>>(),
            vec![
                "https://example.com/site",
                "https://example.com/rules",
                "https://example.com/bug"
            ]
        );
        assert!(super::server_link_rows(&[]).is_empty());
    }
}

#[cfg(test)]
mod server_name_lookup_tests {
    use horizon_mod_sdk::net;

    #[test]
    fn the_host_routes_all_three_server_name_lookups() {
        assert!(super::Game::is_server_name_read(net::SERVER_LIST_NAME_READ));
        assert!(super::Game::is_server_name_read(net::SERVER_NICKNAME_READ));
        assert!(super::Game::is_server_name_read(
            net::SERVER_DISPLAY_NAME_READ
        ));
        assert!(!super::Game::is_server_name_read(net::PLAYER_SKIN_READ));
    }
}

#[cfg(test)]
mod held_key_tests {
    use winit::{event::MouseButton, keyboard::KeyCode};

    #[test]
    fn a_tick_snapshot_lists_each_held_key_and_button_once() {
        let physical = [KeyCode::KeyW, KeyCode::Space];
        let logical = [KeyCode::KeyW, KeyCode::ShiftLeft];
        let buttons = [MouseButton::Left, MouseButton::Middle];
        assert_eq!(
            super::held_key_names(&physical, &logical, &buttons, true, false),
            vec![
                "key.keyboard.left.shift",
                "key.keyboard.space",
                "key.keyboard.w",
                "key.mouse.left",
                "key.mouse.middle"
            ]
        );
        assert_eq!(
            super::held_key_names(&[], &[], &[], false, false),
            Vec::<String>::new()
        );
    }
}
