//! Opens a built SDK mod library (`HORIZON_SDK_TEST_LIB`) and calls it through
//! the same C entry and postcard wire the game uses. Skipped when unset.
#![cfg(feature = "host")]
use horizon_mod_sdk::{
    __host, Registration,
    host::SdkLib,
    input::{self, HandState, HandSwing},
    render::Hand,
    wire::{self, Call, Input, Request, VERSION},
};
use std::sync::Mutex;

static LIB: Mutex<()> = Mutex::new(());

fn pose(reply: &wire::Reply, item: bool) -> [f32; 7] {
    reply
        .out
        .iter()
        .find_map(|out| match (item, out) {
            (
                false,
                __host::Output::HandPose {
                    hand: Hand::Main,
                    pose,
                },
            ) => Some(*pose),
            (
                true,
                __host::Output::ItemPose {
                    hand: Hand::Main,
                    pose,
                },
            ) => Some(*pose),
            _ => None,
        })
        .expect("a main hand or item pose")
}

fn arm_pose(reply: &wire::Reply) -> [f32; 7] {
    reply
        .out
        .iter()
        .find_map(|out| match out {
            __host::Output::ArmPose {
                hand: Hand::Main,
                pose,
            } => Some(*pose),
            _ => None,
        })
        .expect("a main arm pose")
}

fn sleeve_pose(reply: &wire::Reply, part: &str) -> [f32; 9] {
    reply
        .out
        .iter()
        .find_map(|out| match out {
            __host::Output::ArmPartPose {
                hand: Hand::Main,
                part: name,
                pose,
            } if name == part => Some(*pose),
            _ => None,
        })
        .expect("a main hand sleeve pose")
}

fn item_layer_pose(reply: &wire::Reply, hand: Hand, layer: u32) -> [f32; 9] {
    reply
        .out
        .iter()
        .find_map(|out| match out {
            __host::Output::ItemPartPose(out_hand, out_layer, pose)
                if *out_hand == hand && *out_layer == layer =>
            {
                Some(*pose)
            }
            _ => None,
        })
        .expect("a held item layer pose")
}

fn extra_layer_pose(reply: &wire::Reply) -> Option<[f32; 7]> {
    reply.out.iter().find_map(|out| match out {
        __host::Output::HeldItemLayerPose(Hand::Main, 0, pose) => Some(*pose),
        _ => None,
    })
}

fn request(call: Call, input: Input) -> Request {
    Request { call, input }
}

#[test]
fn opens_an_sdk_mod_and_runs_its_frame_hook() {
    let _guard = LIB.lock().unwrap();
    let Some(lib) = std::env::var_os("HORIZON_SDK_TEST_LIB") else {
        return;
    };
    let sdk = SdkLib::open(lib.as_ref())
        .unwrap()
        .expect("the library exports horizon_sdk_entry");
    if let Ok(version) = std::env::var("HORIZON_SDK_TEST_VERSION") {
        assert_eq!(sdk.version(), version.parse::<u32>().unwrap());
    }
    let lookup = |_kind: u32, _bytes: &[u8]| Vec::new();

    let init = sdk
        .call(
            &request(
                Call::Init {
                    id: "demo".into(),
                    name: "Demo".into(),
                    data_dir: std::env::temp_dir().to_string_lossy().into_owned(),
                },
                Input::default(),
            ),
            VERSION.into(),
            &lookup,
        )
        .unwrap();
    assert!(!init.panicked);
    assert_eq!(
        init.init,
        Some(Ok(Registration::new().command("fp").on_tick().on_frame()))
    );
    assert!(init.keys.iter().any(|key| key.name == "fp_action"));

    let command = sdk
        .call(
            &request(
                Call::Command {
                    name: "fp".into(),
                    args: "inspect".into(),
                },
                Input::default(),
            ),
            VERSION.into(),
            &lookup,
        )
        .unwrap();
    assert_eq!(
        command.command,
        Some(Ok(Some("view model: inspect".into())))
    );

    let frame = sdk
        .call(
            &request(Call::Frame(0.5), Input::default()),
            VERSION.into(),
            &lookup,
        )
        .unwrap();
    assert!(!frame.panicked);
    let (_, lines) = frame.panel.as_ref().expect("the mod draws a HUD panel");
    let words: Vec<&str> = lines[0].text.split(' ').collect();
    assert_eq!(words[0], "inspect");
    assert!(words[1].parse::<f32>().unwrap() < -30.0, "{:?}", lines[0]);
    assert!(words[2].parse::<f32>().unwrap() > 50.0, "{:?}", lines[0]);
    assert!(frame.out.iter().any(|out| matches!(
        out,
        __host::Output::HandPose { hand: Hand::Main, pose }
            if pose[1] > 0.0 && pose[3] < -30.0
    )));
    assert!(frame.out.iter().any(|out| matches!(
        out,
        __host::Output::ItemPose { hand: Hand::Main, pose }
            if pose[1] > 0.0 && pose[5] > 50.0
    )));
    assert!(sleeve_pose(&frame, "right_sleeve")[4] > 1.0);
    let root = item_layer_pose(&frame, Hand::Main, 0);
    assert!(root[3] < -5.0);
    assert!(root[5] > 10.0);
    assert_ne!(root, item_layer_pose(&frame, Hand::Main, 1));
}

#[test]
fn a_key_event_switches_the_view_model_and_each_frame_republishes_its_pose() {
    let _guard = LIB.lock().unwrap();
    let Some(lib) = std::env::var_os("HORIZON_SDK_TEST_LIB") else {
        return;
    };
    let sdk = SdkLib::open(lib.as_ref())
        .unwrap()
        .expect("the library exports horizon_sdk_entry");
    let lookup = |_kind: u32, _bytes: &[u8]| Vec::new();
    let send = |call, input| {
        sdk.call(&request(call, input), VERSION.into(), &lookup)
            .unwrap()
    };
    let key = || Input {
        events: vec![input::Event::KeyDown("fp_action".into())],
        ..Input::default()
    };

    send(
        Call::Init {
            id: "demo".into(),
            name: "Demo".into(),
            data_dir: std::env::temp_dir().to_string_lossy().into_owned(),
        },
        Input::default(),
    );
    send(Call::Tick(1), key());
    let swing = send(Call::Frame(0.1), Input::default());
    let (_, lines) = swing.panel.as_ref().expect("the mod draws a HUD panel");
    assert_eq!(lines[0].text.split(' ').next(), Some("swing"));
    assert!(pose(&swing, false)[3] < -40.0);
    assert!(arm_pose(&swing)[3] < -40.0);
    assert_ne!(arm_pose(&swing), pose(&swing, true));
    assert!(pose(&swing, true)[5] > 5.0);
    assert!(sleeve_pose(&swing, "right_sleeve")[3] < -20.0);
    assert!(item_layer_pose(&swing, Hand::Main, 0)[3] < -5.0);
    assert!(swing.out.iter().any(|out| matches!(
        out,
        __host::Output::SwingProgress(Hand::Main, Some(p)) if *p > 0.0 && *p <= 1.0
    )));
    assert!(
        !swing
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::SwingProgress(Hand::Off, _)))
    );

    send(Call::Tick(2), key());
    let inspect = send(Call::Frame(0.1), Input::default());
    let (_, lines) = inspect.panel.as_ref().expect("the mod draws a HUD panel");
    assert_eq!(lines[0].text.split(' ').next(), Some("inspect"));
    assert!(pose(&inspect, false)[4] > 5.0);
    assert!(arm_pose(&inspect)[4] > 1.0);
    assert_ne!(arm_pose(&inspect), pose(&inspect, true));
    assert!(pose(&inspect, true)[5] > 10.0);
    assert!(item_layer_pose(&inspect, Hand::Main, 0)[5] > 5.0);
    let extra = extra_layer_pose(&inspect).expect("the demo poses its extra held layer");
    assert_ne!(extra, pose(&inspect, true));
    assert!(extra[4] > 5.0);
    assert!(
        inspect
            .out
            .contains(&__host::Output::ItemGlint(Hand::Main, Some(true)))
    );
    assert!(inspect.out.iter().any(|out| matches!(
        out,
        __host::Output::EquipProgress(Hand::Main, Some(p)) if *p > 0.0 && *p <= 1.0
    )));
    assert!(
        !inspect
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::EquipProgress(Hand::Off, _)))
    );

    let mut idle = send(Call::Frame(0.25), Input::default());
    let mut restored = false;
    for _ in 0..5 {
        idle = send(Call::Frame(0.25), Input::default());
        restored |= idle
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::EquipProgress(Hand::Main, None)));
    }
    let (_, lines) = idle.panel.as_ref().expect("the mod draws a HUD panel");
    assert_eq!(lines[0].text.split(' ').next(), Some("idle"));
    assert!((-10.0..-6.0).contains(&pose(&idle, false)[3]));
    assert!((-10.0..-6.0).contains(&arm_pose(&idle)[3]));
    assert_ne!(arm_pose(&idle), pose(&idle, true));
    assert_eq!(pose(&idle, true)[5], 0.0);
    assert!(extra_layer_pose(&idle).is_none());
    assert!(
        !idle
            .out
            .contains(&__host::Output::ItemGlint(Hand::Main, Some(true)))
    );
    assert!(restored, "the demo restores vanilla equip height on idle");
    assert!(
        inspect
            .out
            .contains(&__host::Output::SwingProgress(Hand::Main, None))
    );
    assert_ne!(
        sleeve_pose(&swing, "right_sleeve"),
        sleeve_pose(&idle, "right_sleeve")
    );
    assert_ne!(
        item_layer_pose(&swing, Hand::Main, 0),
        item_layer_pose(&idle, Hand::Main, 0)
    );
}

#[test]
fn a_vanilla_swing_reaches_the_loaded_library_and_moves_the_view_model() {
    let _guard = LIB.lock().unwrap();
    let Some(lib) = std::env::var_os("HORIZON_SDK_TEST_LIB") else {
        return;
    };
    let sdk = SdkLib::open(lib.as_ref())
        .unwrap()
        .expect("the library exports horizon_sdk_entry");
    let hand = postcard::to_allocvec(&Some(HandState {
        main_hand_left: false,
        equip_height: [0.0, 0.0],
        swing: Some(HandSwing {
            hand: Hand::Main,
            progress: 0.25,
            duration_ticks: 6,
        }),
        using: None,
    }))
    .unwrap();
    let lookup = |kind: u32, _bytes: &[u8]| {
        if kind == wire::HAND_STATE_READ {
            hand.clone()
        } else {
            Vec::new()
        }
    };
    let send = |call, input| {
        sdk.call(&request(call, input), VERSION.into(), &lookup)
            .unwrap()
    };

    send(
        Call::Init {
            id: "demo".into(),
            name: "Demo".into(),
            data_dir: std::env::temp_dir().to_string_lossy().into_owned(),
        },
        Input::default(),
    );
    let tick = send(Call::Tick(1), Input::default());
    assert!(!tick.panicked);
    let swing = send(Call::Frame(0.1), Input::default());
    assert!(!swing.panicked);
    let (_, lines) = swing.panel.as_ref().expect("the mod draws a HUD panel");
    assert_eq!(lines[0].text.split(' ').next(), Some("swing"));
    assert!(pose(&swing, false)[3] < -40.0);
    assert!(arm_pose(&swing)[3] < -40.0);
    assert!(pose(&swing, true)[3] < -5.0);
    assert_ne!(arm_pose(&swing), pose(&swing, true));
    assert!(item_layer_pose(&swing, Hand::Main, 0)[3] < -5.0);
}

#[test]
fn an_interpolated_offhand_reaches_the_loaded_library() {
    let _guard = LIB.lock().unwrap();
    let Some(lib) = std::env::var_os("HORIZON_SDK_TEST_LIB") else {
        return;
    };
    let sdk = SdkLib::open(lib.as_ref())
        .unwrap()
        .expect("the library exports horizon_sdk_entry");
    let frame = postcard::to_allocvec(&Some(input::HandFrame {
        equip_height: [0.0, 1.0],
        swing_progress: [0.0, 0.5],
        items: [None, None],
    }))
    .unwrap();
    let lookup = |kind: u32, _bytes: &[u8]| {
        if kind == wire::HAND_FRAME_READ {
            frame.clone()
        } else {
            Vec::new()
        }
    };
    let send = |call, input| {
        sdk.call(&request(call, input), VERSION.into(), &lookup)
            .unwrap()
    };
    send(
        Call::Init {
            id: "demo".into(),
            name: "Demo".into(),
            data_dir: std::env::temp_dir().to_string_lossy().into_owned(),
        },
        Input::default(),
    );
    let reply = send(Call::Frame(0.1), Input::default());
    assert!(!reply.panicked);
    let off = |item: bool| {
        reply
            .out
            .iter()
            .find_map(|out| match (item, out) {
                (
                    false,
                    __host::Output::HandPose {
                        hand: Hand::Off,
                        pose,
                    },
                )
                | (
                    true,
                    __host::Output::ItemPose {
                        hand: Hand::Off,
                        pose,
                    },
                ) => Some(*pose),
                _ => None,
            })
            .expect("an offhand view model pose")
    };
    assert!(off(false)[3] < -40.0);
    assert!(off(true)[5] < -10.0);
    assert_ne!(off(false), off(true));
    let layer = item_layer_pose(&reply, Hand::Off, 0);
    assert!(layer[3] < -10.0);
    assert_ne!(layer, item_layer_pose(&reply, Hand::Off, 1));
}

#[test]
fn an_inspect_reaches_the_loaded_library_as_a_use_animation() {
    let _guard = LIB.lock().unwrap();
    let Some(lib) = std::env::var_os("HORIZON_SDK_TEST_LIB") else {
        return;
    };
    let sdk = SdkLib::open(lib.as_ref())
        .unwrap()
        .expect("the library exports horizon_sdk_entry");
    let lookup = |_kind: u32, _bytes: &[u8]| Vec::new();
    let send = |call, input| {
        sdk.call(&request(call, input), VERSION.into(), &lookup)
            .unwrap()
    };
    send(
        Call::Init {
            id: "demo".into(),
            name: "Demo".into(),
            data_dir: std::env::temp_dir().to_string_lossy().into_owned(),
        },
        Input::default(),
    );
    let command = send(
        Call::Command {
            name: "fp".into(),
            args: "inspect".into(),
        },
        Input::default(),
    );
    assert_eq!(
        command.command,
        Some(Ok(Some("view model: inspect".into())))
    );
    let inspect = send(Call::Frame(0.5), Input::default());
    assert!(!inspect.panicked);
    assert!(inspect.out.contains(&__host::Output::UseAnimation(
        Hand::Main,
        Some(horizon_mod_sdk::render::UseAnimation::Spyglass)
    )));
    assert!(
        !inspect
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::UseAnimation(Hand::Off, _)))
    );

    let mut idle = send(Call::Frame(0.7), Input::default());
    for _ in 0..4 {
        idle = send(Call::Frame(0.7), Input::default());
    }
    assert!(
        !idle
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::UseAnimation(Hand::Main, _)))
    );
}

#[test]
fn an_inspect_swaps_the_loaded_librarys_main_hand_item_model() {
    let _guard = LIB.lock().unwrap();
    let Some(lib) = std::env::var_os("HORIZON_SDK_TEST_LIB") else {
        return;
    };
    let sdk = SdkLib::open(lib.as_ref())
        .unwrap()
        .expect("the library exports horizon_sdk_entry");
    let lookup = |_kind: u32, _bytes: &[u8]| Vec::new();
    let send = |call, input| {
        sdk.call(&request(call, input), VERSION.into(), &lookup)
            .unwrap()
    };
    send(
        Call::Init {
            id: "demo".into(),
            name: "Demo".into(),
            data_dir: std::env::temp_dir().to_string_lossy().into_owned(),
        },
        Input::default(),
    );
    send(
        Call::Command {
            name: "fp".into(),
            args: "inspect".into(),
        },
        Input::default(),
    );
    let inspect = send(Call::Frame(0.5), Input::default());
    assert!(!inspect.panicked);
    assert!(inspect.out.contains(&__host::Output::HeldItemModel(
        Hand::Main,
        Some("minecraft:spyglass".to_owned())
    )));
    assert!(
        !inspect
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::HeldItemModel(Hand::Off, _)))
    );

    let mut idle = send(Call::Frame(0.7), Input::default());
    for _ in 0..4 {
        idle = send(Call::Frame(0.7), Input::default());
    }
    assert!(
        !idle
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::HeldItemModel(Hand::Main, _)))
    );
}

#[test]
fn a_plugin_message_from_a_player_reaches_the_loaded_server_half() {
    let _guard = LIB.lock().unwrap();
    let Some(lib) = std::env::var_os("HORIZON_SDK_TEST_LIB") else {
        return;
    };
    let sdk = SdkLib::open(lib.as_ref())
        .unwrap()
        .expect("the library exports horizon_sdk_entry");
    assert!(sdk.wants_server_plugin_messages());
    let lookup = |_kind: u32, _bytes: &[u8]| Vec::new();
    let send = |call, input| {
        sdk.call(&request(call, input), VERSION.into(), &lookup)
            .unwrap()
    };
    send(
        Call::Init {
            id: "demo".into(),
            name: "Demo".into(),
            data_dir: std::env::temp_dir().to_string_lossy().into_owned(),
        },
        Input::default(),
    );
    let player = 0x0011_2233_4455_6677_8899_aabb_ccdd_eeff;
    let reply = send(
        Call::ServerPluginMessage {
            player,
            channel: "fp_demo:pose".into(),
            data: b"ping".to_vec(),
        },
        Input::default(),
    );
    assert!(!reply.panicked);
    assert!(reply.out.contains(&__host::Output::ServerPlugin {
        player,
        channel: "fp_demo:answer".into(),
        data: b"\x00ping".to_vec(),
    }));

    let ignored = send(
        Call::ServerPluginMessage {
            player,
            channel: "other:pose".into(),
            data: b"ping".to_vec(),
        },
        Input::default(),
    );
    assert!(!ignored.panicked);
    assert!(
        !ignored
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::ServerPlugin { .. }))
    );
}

#[test]
fn player_join_and_leave_reach_the_loaded_server_half() {
    let _guard = LIB.lock().unwrap();
    let Some(lib) = std::env::var_os("HORIZON_SDK_TEST_LIB") else {
        return;
    };
    let sdk = SdkLib::open(lib.as_ref())
        .unwrap()
        .expect("the library exports horizon_sdk_entry");
    assert!(sdk.wants_server_player_events());
    let lookup = |_kind: u32, _bytes: &[u8]| Vec::new();
    let send = |call, input| {
        sdk.call(&request(call, input), VERSION.into(), &lookup)
            .unwrap()
    };
    send(
        Call::Init {
            id: "demo".into(),
            name: "Demo".into(),
            data_dir: std::env::temp_dir().to_string_lossy().into_owned(),
        },
        Input::default(),
    );
    let player = 0x0011_2233_4455_6677_8899_aabb_ccdd_eeff;
    let joined = send(
        Call::ServerPlayerJoined {
            player,
            name: "Bob".into(),
        },
        Input::default(),
    );
    assert!(!joined.panicked);
    let mut joined_data = b"joined:Bob".to_vec();
    joined_data.extend_from_slice(&player.to_be_bytes());
    assert!(joined.out.contains(&__host::Output::ServerPlugin {
        player,
        channel: "fp_demo:joined".into(),
        data: joined_data,
    }));

    let left = send(
        Call::ServerPlayerLeft {
            player,
            name: "Bob".into(),
        },
        Input::default(),
    );
    assert!(!left.panicked);
    let mut left_data = b"left:Bob".to_vec();
    left_data.extend_from_slice(&player.to_be_bytes());
    assert!(left.out.contains(&__host::Output::ServerPlugin {
        player,
        channel: "fp_demo:left".into(),
        data: left_data,
    }));
}

#[test]
fn a_server_mod_can_speak_as_a_player_in_the_loaded_demo() {
    let _guard = LIB.lock().unwrap();
    let Some(lib) = std::env::var_os("HORIZON_SDK_TEST_LIB") else {
        return;
    };
    let sdk = SdkLib::open(lib.as_ref())
        .unwrap()
        .expect("the library exports horizon_sdk_entry");
    let lookup = |_kind: u32, _bytes: &[u8]| Vec::new();
    let send = |call, input| {
        sdk.call(&request(call, input), VERSION.into(), &lookup)
            .unwrap()
    };
    send(
        Call::Init {
            id: "demo".into(),
            name: "Demo".into(),
            data_dir: std::env::temp_dir().to_string_lossy().into_owned(),
        },
        Input::default(),
    );
    let player = 0x0011_2233_4455_6677_8899_aabb_ccdd_eeff;
    let line = "hello from the demo";
    let reply = send(
        Call::ServerPluginMessage {
            player,
            channel: "fp_demo:say".into(),
            data: line.as_bytes().to_vec(),
        },
        Input::default(),
    );
    assert!(!reply.panicked);
    assert!(
        reply
            .out
            .contains(&__host::Output::ServerChatAs(player, line.into()))
    );

    let other = send(
        Call::ServerPluginMessage {
            player,
            channel: "fp_demo:pose".into(),
            data: b"ping".to_vec(),
        },
        Input::default(),
    );
    assert!(!other.panicked);
    assert!(
        !other
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::ServerChatAs(..)))
    );
}
