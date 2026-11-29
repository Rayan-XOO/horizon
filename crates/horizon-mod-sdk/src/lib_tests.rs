    use super::{__host, Server, chat, clipboard, game, net, render};

    #[derive(serde::Serialize, serde::Deserialize, Debug, PartialEq)]
    enum V1Output {
        Chat { name: String, text: String },
        Screen { open: bool },
        Commands { commands: Vec<String> },
        Edit { edit: u32 },
        Surface { tag: u32 },
        Columns { tag: u32 },
        Keys,
        Sound { event: String },
        Shake { strength: f32, seconds: f32 },
        Push { velocity: [f32; 3] },
        Carry { delta: [f32; 3], turn: f32 },
    }

    #[test]
    fn appended_outputs_leave_the_v1_variant_numbers_alone() {
        let old = V1Output::Carry {
            delta: [1.0, 2.0, 3.0],
            turn: 4.0,
        };
        let bytes = postcard::to_allocvec(&old).unwrap();
        let decoded: __host::Output = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(
            decoded,
            __host::Output::Carry {
                delta: [1.0, 2.0, 3.0],
                turn: 4.0
            }
        );
        let bytes = postcard::to_allocvec(&decoded).unwrap();
        assert_eq!(postcard::from_bytes::<V1Output>(&bytes).unwrap(), old);
    }

    #[derive(serde::Serialize, serde::Deserialize)]
    struct V1Input {
        snapshot: Option<super::__host::Snapshot>,
        events: Vec<super::input::Event>,
        typed: Vec<super::input::Typed>,
        cursor: Option<Option<super::ui::Point>>,
        surface: Vec<super::world::SurfaceHeights>,
        columns: Vec<super::world::ColumnBlocks>,
        screen_closed: bool,
        post_have: (u64, u64),
    }

    #[test]
    fn swing_progress_is_bounded_and_appended() {
        __host::with(|s| s.out.clear());
        render::swing_progress(render::Hand::Main, Some(-2.0));
        render::swing_progress(render::Hand::Off, Some(2.0));
        render::swing_progress(render::Hand::Main, Some(f32::NAN));
        render::swing_progress(render::Hand::Off, None);
        assert_eq!(
            __host::with(|s| s.out.clone()),
            vec![
                __host::Output::SwingProgress(render::Hand::Main, Some(0.0)),
                __host::Output::SwingProgress(render::Hand::Off, Some(1.0)),
                __host::Output::SwingProgress(render::Hand::Off, None),
            ]
        );
    }

    #[test]
    fn equip_progress_is_bounded_and_appended() {
        __host::with(|s| s.out.clear());
        render::equip_progress(render::Hand::Main, Some(-2.0));
        render::equip_progress(render::Hand::Off, Some(2.0));
        render::equip_progress(render::Hand::Main, Some(f32::NAN));
        render::equip_progress(render::Hand::Off, None);
        assert_eq!(
            __host::with(|s| s.out.clone()),
            vec![
                __host::Output::EquipProgress(render::Hand::Main, Some(0.0)),
                __host::Output::EquipProgress(render::Hand::Off, Some(1.0)),
                __host::Output::EquipProgress(render::Hand::Off, None),
            ]
        );
    }

    #[test]
    fn entity_outline_is_an_appended_output() {
        __host::with(|s| s.out.clear());
        render::entity_outline(42, Some(0xff0000));
        render::entity_outline(43, None);
        let out = __host::with(|s| s.out.clone());
        assert_eq!(
            out,
            vec![
                __host::Output::EntityOutline {
                    entity_id: 42,
                    color: Some(0xff0000)
                },
                __host::Output::EntityOutline {
                    entity_id: 43,
                    color: None
                },
            ]
        );
    }

    #[test]
    fn world_overlay_requests_are_bounded_and_appended() {
        __host::with(|s| s.out.clear());
        render::block_highlight([1, 2, 3], 0xffff_0000, 99.0);
        render::block_highlight([4, 5, 6], 0xff00_ff00, f32::NAN);
        render::light_marker([7, 8, 9], Some(200), Some(3));
        render::light_marker([10, 11, 12], None, None);
        let out = __host::with(|s| s.out.clone());
        assert_eq!(
            out,
            vec![
                __host::Output::BlockHighlight {
                    pos: [1, 2, 3],
                    argb: 0xffff_0000,
                    width: 4.0
                },
                __host::Output::BlockHighlight {
                    pos: [4, 5, 6],
                    argb: 0xff00_ff00,
                    width: 1.0
                },
                __host::Output::LightMarker {
                    pos: [7, 8, 9],
                    block: Some(15),
                    sky: Some(3)
                },
            ]
        );
        let bytes = postcard::to_allocvec(&out[0]).unwrap();
        assert_eq!(
            postcard::from_bytes::<__host::Output>(&bytes).unwrap(),
            out[0]
        );
    }

    #[test]
    fn entity_visuals_are_bounded_and_appended() {
        __host::with(|s| s.out.clear());
        render::name_tag(7, Some(false), Some("x".repeat(300)));
        render::name_tag(8, None, None);
        assert!(!render::particle("spark", [0.0; 3], [0.0; 3]));
        assert!(!render::particle(
            "mymod:spark",
            [f64::NAN, 0.0, 0.0],
            [0.0; 3]
        ));
        assert!(render::particle(
            "mymod:spark",
            [1.0, 2.0, 3.0],
            [4.0, 5.0, 6.0]
        ));
        render::entity_scale(7, None);
        render::entity_scale(9, Some(200.0));
        render::entity_scale(10, Some(f32::NAN));
        render::entity_scale(11, Some(1.5));
        render::entity_tint(7, None);
        render::entity_tint(12, Some(0x80FF_8040));
        let long = "x".repeat(__host::LAYER_NAME_MAX + 1);
        render::entity_layer(13, "", "entity/cape", None, false);
        render::entity_layer(13, "humanoid", &long, None, false);
        render::entity_layer(13, "humanoid", "entity/cape", Some(0x40FF_0080), true);
        let out = __host::with(|s| s.out.clone());
        assert_eq!(
            out,
            vec![
                __host::Output::NameTag {
                    entity_id: 7,
                    visible: Some(false),
                    text: Some("x".repeat(__host::NAME_TAG_CHARS)),
                },
                __host::Output::Particle {
                    name: "mymod:spark".to_owned(),
                    at: [1.0, 2.0, 3.0],
                    velocity: [4.0, 5.0, 6.0],
                },
                __host::Output::RenderScale {
                    entity_id: 7,
                    scale: None
                },
                __host::Output::RenderScale {
                    entity_id: 9,
                    scale: Some(100.0)
                },
                __host::Output::RenderScale {
                    entity_id: 11,
                    scale: Some(1.5)
                },
                __host::Output::EntityTint {
                    entity_id: 7,
                    color: None
                },
                __host::Output::EntityTint {
                    entity_id: 12,
                    color: Some(0x80FF_8040)
                },
                __host::Output::EntityLayer {
                    entity_id: 13,
                    model: "humanoid".to_owned(),
                    texture: "entity/cape".to_owned(),
                    color: Some(0x40FF_0080),
                    full_bright: true,
                },
            ]
        );
        for want in &out {
            let bytes = postcard::to_allocvec(want).unwrap();
            assert_eq!(
                postcard::from_bytes::<__host::Output>(&bytes).unwrap(),
                *want
            );
        }
    }

    #[test]
    fn a_v1_mod_decodes_an_input_with_the_appended_field() {
        let mut input = super::wire::Input::default();
        input.hand_post_have = (7, 9);
        let bytes = postcard::to_allocvec(&input).unwrap();
        let old: V1Input = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(old.post_have, (0, 0));
    }

    #[test]
    fn hand_pose_replaces_values_the_game_would_reject() {
        __host::with(|s| s.out.clear());
        render::hand_pose(render::Hand::Main, [f32::NAN, 1.0, 2.0, 3.0, 4.0, 5.0, 0.0]);
        render::item_pose(
            render::Hand::Off,
            [0.0, f32::INFINITY, 0.0, 0.0, 0.0, 0.0, f32::NAN],
        );
        let out = __host::with(|s| s.out.clone());
        assert!(matches!(
            &out[0],
            __host::Output::HandPose { hand: render::Hand::Main, pose }
                if *pose == [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 1.0]
        ));
        assert!(matches!(
            &out[1],
            __host::Output::ItemPose { hand: render::Hand::Off, pose }
                if *pose == [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]
        ));
    }
    fn state<T>(f: impl FnOnce(&mut __host::State) -> T) -> T {
        __host::with(f)
    }

    /// Without a server behind the player, the network asks are refused and
    /// queue nothing: there is nowhere to send.
    #[test]
    fn no_server_means_no_tell_no_net() {
        state(|s| s.snapshot.server = Server::None);
        assert!(!chat::tell(None, "hello"));
        assert!(!chat::tell(Some("Bob"), "hi"));
        assert!(!net::send("cells:state", b"x"));
        assert!(!net::send_raw("my:channel", b"x"));
        assert!(state(|s| s.out.is_empty()));
    }

    /// A server that carries mod messages takes `net::send`; the bytes reach
    /// the server half unchanged.
    #[test]
    fn a_server_with_mod_messages_takes_a_message() {
        state(|s| {
            s.snapshot.server = Server::Integrated;
            s.snapshot.mod_net = true;
        });
        assert!(net::send("cells:state", b"\x01\x02"));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![__host::Output::ModNet {
                channel: "cells:state".into(),
                data: vec![1, 2]
            }]
        );
    }

    /// Without mod messages a vanilla server still takes a raw plugin channel
    /// packet on the mod's own channel, and refuses Horizon's namespace.
    #[test]
    fn a_vanilla_server_takes_raw_packets_only() {
        state(|s| {
            s.snapshot.server = Server::Integrated;
            s.snapshot.mod_net = false;
        });
        assert!(!net::send("cells:state", b"x"));
        assert!(net::send_raw("cells:state", b"\x07"));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![__host::Output::RawNet {
                channel: "cells:state".into(),
                data: vec![7]
            }]
        );
    }

    /// A server mod can answer a list of players with one packet each, without
    /// a new host output: repeated UUIDs are sent once and bad requests queue
    /// nothing.
    #[test]
    fn send_to_players_queues_one_packet_per_player() {
        state(|s| s.out.clear());
        let alice = 0x1234_u128;
        let bob = 0xabcd_u128;
        assert!(net::send_to_players(&[alice, bob, alice], "cells:state", b"\x01\x02"));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![
                __host::Output::ServerPlugin {
                    player: alice,
                    channel: "cells:state".into(),
                    data: vec![1, 2],
                },
                __host::Output::ServerPlugin {
                    player: bob,
                    channel: "cells:state".into(),
                    data: vec![1, 2],
                },
            ]
        );
        assert!(!net::send_to_players(&[], "cells:state", b"x"));
        assert!(!net::send_to_players(&[alice], "horizon:mod_net", b"x"));
        assert!(state(|s| s.out.is_empty()));
    }

    /// `chat::tell` says a line, and a line only once, as the player.
    #[test]
    fn tell_queues_the_players_own_line() {
        state(|s| s.snapshot.server = Server::Dedicated);
        assert!(chat::tell(None, "  hi  "));
        assert!(!chat::tell(None, "   "));
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![__host::Output::Tell {
                target: None,
                text: "hi".into()
            }]
        );
    }

    /// The ping is the snapshot's, and none before the server samples it.
    #[test]
    fn latency_reads_the_snapshot() {
        state(|s| s.snapshot.latency = None);
        assert_eq!(game::latency(), None);
        state(|s| s.snapshot.latency = Some(42));
        assert_eq!(game::latency(), Some(42));
    }

    /// The tab list header and footer read the snapshot the game filled, and
    /// stay empty when the server set none.
    #[test]
    fn tab_header_and_footer_read_the_snapshot() {
        assert_eq!(net::tab_header(), "");
        assert_eq!(net::tab_footer(), "");
        state(|s| {
            s.snapshot.tab_header = "Welcome to the server".into();
            s.snapshot.tab_footer = "24 players online".into();
        });
        assert_eq!(net::tab_header(), "Welcome to the server");
        assert_eq!(net::tab_footer(), "24 players online");
    }

    /// The server brand reads the snapshot, empty until the server sends it.
    #[test]
    fn server_brand_reads_the_snapshot() {
        assert_eq!(net::server_brand(), "");
        state(|s| s.snapshot.server_brand = "Paper".into());
        assert_eq!(net::server_brand(), "Paper");
    }

    /// The clipboard queues a copy, and an empty copy is skipped; `get`
    /// reads the snapshot the game filled.
    #[test]
    fn clipboard_set_queues_and_get_reads_the_snapshot() {
        assert_eq!(clipboard::get(), "");
        clipboard::set("");
        assert!(state(|s| s.out.is_empty()));
        clipboard::set("/tp 0 64 0");
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![__host::Output::Clipboard {
                text: "/tp 0 64 0".into()
            }]
        );
        state(|s| s.snapshot.clipboard = "copied".into());
        assert_eq!(clipboard::get(), "copied");
    }

    /// An empty target is not a name anyone has.
    #[test]
    fn an_empty_target_is_refused() {
        state(|s| s.snapshot.server = Server::Integrated);
        assert!(!chat::tell(Some(""), "hi"));
        assert!(state(|s| s.out.is_empty()));
    }

    #[test]
    fn intercept_queues_the_chosen_action() {
        state(|s| s.out.clear());
        chat::intercept(chat::Action::Cancel);
        chat::intercept(chat::Action::Replace("/warp home".into()));
        chat::intercept(chat::Action::Send);
        let out = state(|s| std::mem::take(&mut s.out));
        assert_eq!(
            out,
            vec![
                __host::Output::ChatAct {
                    action: chat::Action::Cancel
                },
                __host::Output::ChatAct {
                    action: chat::Action::Replace("/warp home".into())
                },
                __host::Output::ChatAct {
                    action: chat::Action::Send
                },
            ]
        );
    }

    /// `PlayerChat` reaches only a mod that opted in; its `ChatAct` answer
    /// crosses as an appended `Output` without shifting the earlier tags.
    #[test]
    fn player_chat_is_an_appended_call_and_output() {
        let call = super::wire::Call::PlayerChat("hello".into());
        let bytes = postcard::to_allocvec(&call).unwrap();
        assert!(matches!(
            postcard::from_bytes::<super::wire::Call>(&bytes).unwrap(),
            super::wire::Call::PlayerChat(t) if t == "hello"
        ));
        state(|s| s.out.clear());
        chat::intercept(chat::Action::Cancel);
        let out = state(|s| std::mem::take(&mut s.out));
        assert!(matches!(
            &out[..],
            [__host::Output::ChatAct {
                action: chat::Action::Cancel
            }]
        ));
    }

    /// A mod hears a server plugin message only when it opts in: the trait
    /// default leaves a mod that never overrides it costing the game nothing.
    #[test]
    fn plugin_messages_are_opt_in() {
        struct Quiet;
        impl super::Mod for Quiet {
            fn init() -> Result<(Self, super::Registration), String> {
                Ok((Quiet, super::Registration::new()))
            }
        }
        assert!(!<Quiet as super::Mod>::wants_plugin_messages());
        let boxed: Box<Quiet> = Box::new(Quiet);
        let _ = boxed;
    }

    /// `PluginMessage` carries the channel and the server's bytes through the
    /// wire, appended after `PlayerChat` so the earlier variants' numbers hold.
    #[test]
    fn plugin_message_is_an_appended_call() {
        let call = super::wire::Call::PluginMessage {
            channel: "bungee:main".into(),
            data: vec![1, 2, 3],
        };
        let bytes = postcard::to_allocvec(&call).unwrap();
        assert!(matches!(
            postcard::from_bytes::<super::wire::Call>(&bytes).unwrap(),
            super::wire::Call::PluginMessage { channel, data }
                if channel == "bungee:main" && data == vec![1, 2, 3]
        ));
        // `Sync` keeps tag 5 and `PlayerChat` 6: the appended `PluginMessage`
        // takes 7, so the earlier variants' numbers hold.
        let sync = postcard::to_allocvec(&super::wire::Call::Sync).unwrap();
        assert_eq!(sync[0], 5);
        let chat = postcard::to_allocvec(&super::wire::Call::PlayerChat("x".into())).unwrap();
        assert_eq!(chat[0], 6);
        assert_eq!(bytes[0], 7);
    }

    /// `ChatInfo` carries the line's system/overlay/sender/chat-type fields
    /// through the wire, appended after `PluginMessage` so the earlier
    /// variants keep their numbers.
    #[test]
    fn chat_info_is_an_appended_call_with_the_extra_fields() {
        let line = chat::ChatLine {
            text: "<Bob> hi".into(),
            system: false,
            overlay: false,
            sender: "123e4567-e89b-12d3-a456-426614174000".into(),
            chat_type: "minecraft:chat".into(),
        };
        let call = super::wire::Call::ChatInfo(line.clone());
        let bytes = postcard::to_allocvec(&call).unwrap();
        assert!(matches!(
            postcard::from_bytes::<super::wire::Call>(&bytes).unwrap(),
            super::wire::Call::ChatInfo(got) if got == line
        ));
        // `PluginMessage` keeps tag 7: the appended `ChatInfo` takes 8.
        let plugin = postcard::to_allocvec(&super::wire::Call::PluginMessage {
            channel: "x:y".into(),
            data: vec![],
        })
        .unwrap();
        assert_eq!(plugin[0], 7);
        assert_eq!(bytes[0], 8);
    }

    /// The chat-info hook is opt-in: a mod that never overrides it neither
    /// asks for the call nor costs the game anything extra.
    #[test]
    fn chat_info_is_opt_in() {
        struct Quiet;
        impl super::Mod for Quiet {
            fn init() -> Result<(Self, super::Registration), String> {
                Ok((Quiet, super::Registration::new()))
            }
        }
        assert!(!<Quiet as super::Mod>::wants_chat_info());
    }

    /// `Disconnect` carries the reason through the wire, appended after
    /// `ChatInfo` so the earlier variants keep their numbers.
    #[test]
    fn disconnect_is_an_appended_call() {
        let call = super::wire::Call::Disconnect("Server is restarting".into());
        let bytes = postcard::to_allocvec(&call).unwrap();
        assert!(matches!(
            postcard::from_bytes::<super::wire::Call>(&bytes).unwrap(),
            super::wire::Call::Disconnect(reason) if reason == "Server is restarting"
        ));
        // `ChatInfo` keeps tag 8: the appended `Disconnect` takes 9.
        let info = postcard::to_allocvec(&super::wire::Call::ChatInfo(chat::ChatLine {
            text: String::new(),
            system: false,
            overlay: false,
            sender: String::new(),
            chat_type: String::new(),
        }))
        .unwrap();
        assert_eq!(info[0], 8);
        assert_eq!(bytes[0], 9);
    }

    /// The disconnect hook is opt-in: a mod that never overrides it is not
    /// offered the call.
    #[test]
    fn disconnect_is_opt_in() {
        struct Quiet;
        impl super::Mod for Quiet {
            fn init() -> Result<(Self, super::Registration), String> {
                Ok((Quiet, super::Registration::new()))
            }
        }
        assert!(!<Quiet as super::Mod>::wants_disconnect());
    }

    /// `net::channels()` reads the host lookup (kind 28): a mod's `frame`
    /// sees exactly the channels the game answers with, and an empty answer
    /// (no server registered any) reads as an empty list.
    #[test]
    fn net_channels_reach_the_mod_through_the_host_lookup() {
        use std::cell::RefCell;

        thread_local! {
            static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
            static ANSWER: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        }

        extern "C" fn lookup(
            _ctx: *mut std::ffi::c_void,
            kind: u32,
            _req: *const u8,
            _len: usize,
            reply: super::wire::ReplyFn,
            reply_ctx: *mut std::ffi::c_void,
        ) {
            let out = if kind == super::wire::CHANNELS_READ {
                postcard::to_allocvec(&ANSWER.with(|a| a.borrow().clone())).unwrap_or_default()
            } else {
                Vec::new()
            };
            reply(reply_ctx, out.as_ptr(), out.len());
        }
        fn init() -> Result<super::Registration, String> {
            Ok(super::Registration::new())
        }
        fn noop_u64(_: u64) {}
        fn noop_f32(_: f32) {}
        fn noop_command(_: &str, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn noop_str(_: &str) {}
        fn noop_plugin(_: &str, _: &[u8]) {}
        fn noop_chat_info(_: super::chat::ChatLine) {}
        fn frame(_: f32) {
            SEEN.with(|s| *s.borrow_mut() = super::net::channels());
        }
        let exports = super::__host::Exports {
            init,
            tick: noop_u64,
            frame,
            command: noop_command,
            chat: noop_str,
            player_chat: noop_str,
            plugin_message: noop_plugin,
            chat_info: noop_chat_info,
            disconnect: noop_str,
        };

        let run_once = || {
            let req = postcard::to_allocvec(&super::wire::Request {
                call: super::wire::Call::Frame(0.0),
                input: super::wire::Input::default(),
            })
            .unwrap();
            let mut out: Vec<u8> = Vec::new();
            extern "C" fn take(ctx: *mut std::ffi::c_void, bytes: *const u8, len: usize) {
                // SAFETY: `ctx` is the caller's Vec, `bytes` live for the call.
                unsafe {
                    (*ctx.cast::<Vec<u8>>())
                        .extend_from_slice(std::slice::from_raw_parts(bytes, len));
                }
            }
            let call = super::wire::SdkCall {
                version: super::wire::VERSION,
                req: req.as_ptr(),
                len: req.len(),
                reply: take,
                reply_ctx: (&raw mut out).cast(),
                atlas: lookup,
                atlas_ctx: std::ptr::null_mut(),
                atlas_version: 0,
            };
            super::wire::serve(&exports, &call);
        };

        ANSWER.with(|a| *a.borrow_mut() = vec!["fabric:registry/sync".into(), "voxy:info".into()]);
        run_once();
        SEEN.with(|s| assert_eq!(*s.borrow(), ["fabric:registry/sync", "voxy:info"]));

        ANSWER.with(|a| a.borrow_mut().clear());
        run_once();
        SEEN.with(|s| assert!(s.borrow().is_empty()));
    }

    /// `net::entities()` reads the host lookup (kind 29): a mod's `frame`
    /// sees exactly the entities the game answers with (id, type, position),
    /// and an empty answer (no server, no tracked entities) reads as empty.
    #[test]
    fn net_entities_reach_the_mod_through_the_host_lookup() {
        use std::cell::RefCell;

        thread_local! {
            static SEEN: RefCell<Vec<super::net::Entity>> = const { RefCell::new(Vec::new()) };
            static ANSWER: RefCell<Vec<super::net::Entity>> = const { RefCell::new(Vec::new()) };
        }

        extern "C" fn lookup(
            _ctx: *mut std::ffi::c_void,
            kind: u32,
            _req: *const u8,
            _len: usize,
            reply: super::wire::ReplyFn,
            reply_ctx: *mut std::ffi::c_void,
        ) {
            let out = if kind == super::wire::ENTITIES_READ {
                postcard::to_allocvec(&ANSWER.with(|a| a.borrow().clone())).unwrap_or_default()
            } else {
                Vec::new()
            };
            reply(reply_ctx, out.as_ptr(), out.len());
        }
        fn init() -> Result<super::Registration, String> {
            Ok(super::Registration::new())
        }
        fn noop_u64(_: u64) {}
        fn noop_f32(_: f32) {}
        fn noop_command(_: &str, _: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn noop_str(_: &str) {}
        fn noop_plugin(_: &str, _: &[u8]) {}
        fn noop_chat_info(_: super::chat::ChatLine) {}
        fn frame(_: f32) {
            SEEN.with(|s| *s.borrow_mut() = super::net::entities());
        }
        let exports = super::__host::Exports {
            init,
            tick: noop_u64,
            frame,
            command: noop_command,
            chat: noop_str,
            player_chat: noop_str,
            plugin_message: noop_plugin,
            chat_info: noop_chat_info,
            disconnect: noop_str,
        };

        let run_once = || {
            let req = postcard::to_allocvec(&super::wire::Request {
                call: super::wire::Call::Frame(0.0),
                input: super::wire::Input::default(),
            })
            .unwrap();
            let mut out: Vec<u8> = Vec::new();
            extern "C" fn take(ctx: *mut std::ffi::c_void, bytes: *const u8, len: usize) {
                // SAFETY: `ctx` is the caller's Vec, `bytes` live for the call.
                unsafe {
                    (*ctx.cast::<Vec<u8>>())
                        .extend_from_slice(std::slice::from_raw_parts(bytes, len));
                }
            }
            let call = super::wire::SdkCall {
                version: super::wire::VERSION,
                req: req.as_ptr(),
                len: req.len(),
                reply: take,
                reply_ctx: (&raw mut out).cast(),
                atlas: lookup,
                atlas_ctx: std::ptr::null_mut(),
                atlas_version: 0,
            };
            super::wire::serve(&exports, &call);
        };

        ANSWER.with(|a| {
            *a.borrow_mut() = vec![
                super::net::Entity {
                    id: 12,
                    kind: "minecraft:zombie".into(),
                    position: [10.5, 64.0, -3.25],
                },
                super::net::Entity {
                    id: 44,
                    kind: "minecraft:item".into(),
                    position: [0.0, 70.0, 0.0],
                },
            ]
        });
        run_once();
        SEEN.with(|s| {
            let got = s.borrow();
            assert_eq!(got.len(), 2);
            assert_eq!(got[0].id, 12);
            assert_eq!(got[0].kind, "minecraft:zombie");
            assert_eq!(got[0].position, [10.5, 64.0, -3.25]);
            assert_eq!(got[1].id, 44);
        });

        ANSWER.with(|a| a.borrow_mut().clear());
        run_once();
        SEEN.with(|s| assert!(s.borrow().is_empty()));
    }
