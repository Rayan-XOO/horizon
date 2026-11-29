use first_person_demo::{
    Action, BonePose, current_pose, held_layer_pose, inspect_blend, item_layer_pose, offhand_pose,
    pose_for, shader_params, sleeve_pose,
};
use horizon_mod_sdk::{
    __host,
    input::{HandFrame, HandState, HandSwing, HeldItem},
    render::Hand,
    wire::{self, Call, Input, Request, SdkCall},
};

extern "C" fn take(ctx: *mut std::ffi::c_void, bytes: *const u8, len: usize) {
    unsafe { (*ctx.cast::<Vec<u8>>()).extend_from_slice(std::slice::from_raw_parts(bytes, len)) };
}

extern "C" fn atlas(
    _ctx: *mut std::ffi::c_void,
    _kind: u32,
    _req: *const u8,
    _len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut std::ffi::c_void,
) {
    const NONE: [u8; 1] = [0];
    reply(reply_ctx, NONE.as_ptr(), NONE.len());
}

fn call_with_atlas(call: Call, handshake: wire::AtlasFn) -> wire::Reply {
    let req = Request {
        call,
        input: Input::default(),
    };
    let bytes = postcard::to_allocvec(&req).unwrap();
    let mut out = Vec::new();
    let sdk = SdkCall {
        version: wire::VERSION,
        req: bytes.as_ptr(),
        len: bytes.len(),
        reply: take,
        reply_ctx: (&raw mut out).cast(),
        atlas: handshake,
        atlas_ctx: std::ptr::null_mut(),
        atlas_version: 0,
    };
    wire::serve(&first_person_demo::__EXPORTS, &sdk);
    postcard::from_bytes(&out).unwrap()
}

fn call(call: Call) -> wire::Reply {
    call_with_atlas(call, atlas)
}

extern "C" fn swinging_atlas(
    _ctx: *mut std::ffi::c_void,
    kind: u32,
    _req: *const u8,
    _len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut std::ffi::c_void,
) {
    let out = if kind == wire::HAND_STATE_READ {
        postcard::to_allocvec(&Some(HandState {
            main_hand_left: false,
            equip_height: [0.0, 0.0],
            swing: Some(HandSwing {
                hand: Hand::Main,
                progress: 0.25,
                duration_ticks: 6,
            }),
            using: None,
        }))
        .unwrap()
    } else {
        vec![0]
    };
    reply(reply_ctx, out.as_ptr(), out.len());
}

fn interpolated_frame() -> HandFrame {
    HandFrame {
        equip_height: [0.25, 1.0],
        swing_progress: [0.0, 0.5],
        items: [None, None],
    }
}

extern "C" fn hand_frame_atlas(
    _ctx: *mut std::ffi::c_void,
    kind: u32,
    _req: *const u8,
    _len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut std::ffi::c_void,
) {
    let out = if kind == wire::HAND_FRAME_READ {
        postcard::to_allocvec(&Some(interpolated_frame())).unwrap()
    } else {
        vec![0]
    };
    reply(reply_ctx, out.as_ptr(), out.len());
}

fn carried_frame() -> HandFrame {
    HandFrame {
        equip_height: [0.4, 0.8],
        swing_progress: [0.0, 0.3],
        items: [
            Some(HeldItem {
                id: "minecraft:diamond_sword".into(),
                count: 1,
                slot: 1,
                custom_name: None,
                custom_data: None,
            }),
            Some(HeldItem {
                id: "minecraft:torch".into(),
                count: 2,
                slot: 40,
                custom_name: None,
                custom_data: None,
            }),
        ],
    }
}

extern "C" fn carried_frame_atlas(
    _ctx: *mut std::ffi::c_void,
    kind: u32,
    _req: *const u8,
    _len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut std::ffi::c_void,
) {
    let out = if kind == wire::HAND_FRAME_READ {
        postcard::to_allocvec(&Some(carried_frame())).unwrap()
    } else {
        vec![0]
    };
    reply(reply_ctx, out.as_ptr(), out.len());
}

#[test]
fn idle_and_swing_move_both_bones() {
    let idle = pose_for(Action::Idle, 0.0);
    assert_ne!(idle.arm.rotation, pose_for(Action::Idle, 0.7).arm.rotation);
    assert_ne!(
        idle.empty_arm.rotation,
        pose_for(Action::Idle, 0.7).empty_arm.rotation
    );

    let swing = pose_for(Action::Swing, 0.18);
    assert!(swing.arm.rotation[0] < idle.arm.rotation[0] - 40.0);
    assert!(swing.empty_arm.rotation[0] < idle.empty_arm.rotation[0] - 40.0);
    assert_ne!(swing.empty_arm.rotation, swing.item.rotation);
    assert!(swing.item.rotation[0] < idle.item.rotation[0] - 20.0);
    assert!(swing.item.translation[2] < -0.05);

    let end = pose_for(Action::Swing, Action::Swing.duration());
    assert!((end.arm.rotation[0] - swing.arm.rotation[0]).abs() > 40.0);
}

#[test]
fn inspect_turns_and_lifts_the_item() {
    let start = pose_for(Action::Inspect, 0.0);
    let hold = pose_for(Action::Inspect, 0.5);
    assert!(hold.item.rotation[2] > 60.0);
    assert!(hold.item.translation[1] > start.item.translation[1] + 0.08);
    assert_ne!(hold.arm.rotation, start.arm.rotation);
    assert_ne!(hold.empty_arm.rotation, start.empty_arm.rotation);
    assert_ne!(hold.empty_arm.rotation, hold.item.rotation);
    assert_eq!(pose_for(Action::Inspect, 1.6).item, start.item);
}

#[test]
fn wave_repeats_after_one_cycle() {
    let a = pose_for(Action::Wave, 0.17);
    let b = pose_for(Action::Wave, 0.17 + Action::Wave.duration());
    let c = pose_for(Action::Wave, 0.37);
    for (x, y) in a.arm.rotation.into_iter().zip(b.arm.rotation) {
        assert!((x - y).abs() < 0.001);
    }
    for (x, y) in a.item.rotation.into_iter().zip(b.item.rotation) {
        assert!((x - y).abs() < 0.001);
    }
    assert_ne!(a.arm.rotation, c.arm.rotation);
}

#[test]
fn a_frame_call_publishes_a_pose_for_the_view_model() {
    call(Call::Init {
        id: "demo".into(),
        name: "Demo".into(),
        data_dir: "/tmp/unused".into(),
    });
    let command = call(Call::Command {
        name: "fp".into(),
        args: "swing".into(),
    });
    assert_eq!(command.command, Some(Ok(Some("view model: swing".into()))));
    let frame = call(Call::Frame(0.18));
    let pose = pose_for(Action::Swing, 0.18);
    assert_eq!(Some(pose), current_pose());
    assert!(frame.out.contains(&__host::Output::HandPose {
        hand: Hand::Main,
        pose: [
            pose.arm.translation[0],
            pose.arm.translation[1],
            pose.arm.translation[2],
            pose.arm.rotation[0],
            pose.arm.rotation[1],
            pose.arm.rotation[2],
            1.0,
        ],
    }));
    assert!(frame.out.contains(&__host::Output::ArmPose {
        hand: Hand::Main,
        pose: [
            pose.empty_arm.translation[0],
            pose.empty_arm.translation[1],
            pose.empty_arm.translation[2],
            pose.empty_arm.rotation[0],
            pose.empty_arm.rotation[1],
            pose.empty_arm.rotation[2],
            1.0,
        ],
    }));
    assert!(frame.out.contains(&__host::Output::ItemPose {
        hand: Hand::Main,
        pose: [
            pose.item.translation[0],
            pose.item.translation[1],
            pose.item.translation[2],
            pose.item.rotation[0],
            pose.item.rotation[1],
            pose.item.rotation[2],
            1.0,
        ],
    }));
    assert!(frame.out.contains(&__host::Output::ArmPartPose {
        hand: Hand::Main,
        part: "right_sleeve".into(),
        pose: sleeve_pose(pose.arm),
    }));
    for layer in 0..2 {
        assert!(frame.out.contains(&__host::Output::ItemPartPose(
            Hand::Main,
            layer,
            item_layer_pose(pose.item, layer),
        )));
    }
    assert_ne!(item_layer_pose(pose.item, 0), item_layer_pose(pose.item, 1));
}

#[test]
fn inspecting_glints_the_main_hand_item_only_until_the_animation_ends() {
    call(Call::Init {
        id: "demo".into(),
        name: "Demo".into(),
        data_dir: "/tmp/unused".into(),
    });
    let command = call(Call::Command {
        name: "fp".into(),
        args: "inspect".into(),
    });
    assert_eq!(
        command.command,
        Some(Ok(Some("view model: inspect".into())))
    );
    let inspect = call(Call::Frame(0.5));
    assert!(
        inspect
            .out
            .contains(&__host::Output::ItemGlint(Hand::Main, Some(true)))
    );
    assert!(
        !inspect
            .out
            .contains(&__host::Output::ItemGlint(Hand::Off, Some(true)))
    );

    let mut idle = call(Call::Frame(0.7));
    for _ in 0..4 {
        idle = call(Call::Frame(0.7));
    }
    assert_eq!(current_pose(), Some(pose_for(Action::Idle, 0.25)));
    assert!(
        !idle
            .out
            .contains(&__host::Output::ItemGlint(Hand::Main, Some(true)))
    );
}

#[test]
fn inspecting_sets_a_use_animation_until_the_animation_ends() {
    call(Call::Init {
        id: "demo".into(),
        name: "Demo".into(),
        data_dir: "/tmp/unused".into(),
    });
    call(Call::Command {
        name: "fp".into(),
        args: "inspect".into(),
    });
    let inspect = call(Call::Frame(0.5));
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

    let mut idle = call(Call::Frame(0.7));
    for _ in 0..4 {
        idle = call(Call::Frame(0.7));
    }
    assert_eq!(current_pose(), Some(pose_for(Action::Idle, 0.25)));
    assert!(
        !idle
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::UseAnimation(Hand::Main, _)))
    );
}

#[test]
fn inspecting_swaps_only_the_main_hand_item_model_until_the_animation_ends() {
    call(Call::Init {
        id: "demo".into(),
        name: "Demo".into(),
        data_dir: "/tmp/unused".into(),
    });
    call(Call::Command {
        name: "fp".into(),
        args: "inspect".into(),
    });
    let inspect = call(Call::Frame(0.5));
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

    let mut idle = call(Call::Frame(0.7));
    for _ in 0..4 {
        idle = call(Call::Frame(0.7));
    }
    assert_eq!(current_pose(), Some(pose_for(Action::Idle, 0.25)));
    assert!(
        !idle
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::HeldItemModel(Hand::Main, _)))
    );
}

#[test]
fn inspecting_tints_only_the_main_hand_item_until_the_animation_ends() {
    call(Call::Init {
        id: "demo".into(),
        name: "Demo".into(),
        data_dir: "/tmp/unused".into(),
    });
    call(Call::Command {
        name: "fp".into(),
        args: "inspect".into(),
    });
    let inspect = call(Call::Frame(0.5));
    assert!(
        inspect
            .out
            .contains(&__host::Output::ItemTint(Hand::Main, Some(0xFF_E0_F0_FF)))
    );
    assert!(
        !inspect
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::ItemTint(Hand::Off, _)))
    );

    let mut idle = call(Call::Frame(0.7));
    for _ in 0..4 {
        idle = call(Call::Frame(0.7));
    }
    assert!(
        !idle
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::ItemTint(Hand::Main, Some(_))))
    );
}

#[test]
fn the_extra_held_layer_follows_its_own_pose_curve() {
    let bone = BonePose {
        rotation: [20.0, -30.0, 40.0],
        translation: [0.2, -0.4, 0.6],
    };
    let pose = held_layer_pose(bone);
    for (value, expected) in pose
        .iter()
        .zip([0.15, -0.27, 0.45, -22.0, -10.0, -20.0, 1.05])
    {
        assert!((value - expected).abs() < 1e-6, "{pose:?}");
    }
    assert_ne!(pose, held_layer_pose(BonePose::default()));
}

#[test]
fn inspecting_adds_one_full_bright_item_layer_until_the_animation_ends() {
    call(Call::Init {
        id: "demo".into(),
        name: "Demo".into(),
        data_dir: "/tmp/unused".into(),
    });
    call(Call::Command {
        name: "fp".into(),
        args: "inspect".into(),
    });
    let inspect = call(Call::Frame(0.5));
    assert!(inspect.out.contains(&__host::Output::HeldItemLayer {
        hand: Hand::Main,
        item: "minecraft:emerald".to_owned(),
        color: Some(0x40_FF_FF_FF),
        full_bright: true,
    }));
    assert!(!inspect.out.iter().any(|out| matches!(
        out,
        __host::Output::HeldItemLayer {
            hand: Hand::Off,
            ..
        }
    )));
    assert!(inspect.out.contains(&__host::Output::HeldItemLayerPose(
        Hand::Main,
        0,
        held_layer_pose(pose_for(Action::Inspect, 0.25).item),
    )));
    assert!(
        !inspect
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::HeldItemLayerPose(Hand::Off, _, _)))
    );

    let mut idle = call(Call::Frame(0.7));
    for _ in 0..4 {
        idle = call(Call::Frame(0.7));
    }
    assert_eq!(current_pose(), Some(pose_for(Action::Idle, 0.25)));
    assert!(!idle.out.iter().any(|out| matches!(
        out,
        __host::Output::HeldItemLayer {
            hand: Hand::Main,
            ..
        }
    )));
    assert!(
        !idle
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::HeldItemLayerPose(Hand::Main, _, _)))
    );
}

#[test]
fn a_vanilla_swing_starts_the_view_model_animation() {
    call(Call::Init {
        id: "demo".into(),
        name: "Demo".into(),
        data_dir: "/tmp/unused".into(),
    });
    let tick = call_with_atlas(Call::Tick(1), swinging_atlas);
    assert!(!tick.panicked);
    let frame = call(Call::Frame(0.05));
    assert!(!frame.panicked);

    let pose = current_pose().unwrap();
    assert!(pose.arm.rotation[0] < -20.0);
    assert!(pose.item.rotation[0] < -5.0);
    assert_ne!(pose.arm.rotation, pose.item.rotation);
    assert!(frame.out.contains(&__host::Output::HandPose {
        hand: Hand::Main,
        pose: [
            pose.arm.translation[0],
            pose.arm.translation[1],
            pose.arm.translation[2],
            pose.arm.rotation[0],
            pose.arm.rotation[1],
            pose.arm.rotation[2],
            1.0,
        ],
    }));
    assert!(frame.out.contains(&__host::Output::ItemPose {
        hand: Hand::Main,
        pose: [
            pose.item.translation[0],
            pose.item.translation[1],
            pose.item.translation[2],
            pose.item.rotation[0],
            pose.item.rotation[1],
            pose.item.rotation[2],
            1.0,
        ],
    }));
    let (_, lines) = frame.panel.unwrap();
    assert!(lines[0].text.starts_with("swing"));
}

#[test]
fn the_offhand_pose_follows_the_interpolated_height_and_swing() {
    let frame = interpolated_frame();
    let raised = offhand_pose(&frame);
    assert!(raised.arm.rotation[0] < -40.0);
    assert!(raised.item.rotation[2] < -10.0);
    assert_ne!(raised.arm.rotation, raised.empty_arm.rotation);
    assert_ne!(raised.item.rotation, raised.arm.rotation);

    let neutral = offhand_pose(&HandFrame {
        equip_height: [0.0, 0.0],
        swing_progress: [0.0, 0.0],
        items: [None, None],
    });
    assert_eq!(neutral.arm.rotation, [-8.0, 0.0, 0.0]);
    assert_eq!(neutral.item.rotation, [-10.0, 0.0, 0.0]);
    assert_eq!(neutral.arm.translation, [0.0; 3]);
}

#[test]
fn a_frame_with_an_interpolated_offhand_poses_the_off_view_model() {
    call(Call::Init {
        id: "demo".into(),
        name: "Demo".into(),
        data_dir: "/tmp/unused".into(),
    });
    let reply = call_with_atlas(Call::Frame(0.1), hand_frame_atlas);
    assert!(!reply.panicked);
    let off = offhand_pose(&interpolated_frame());
    for (kind, bone) in [(0, off.arm), (1, off.empty_arm), (2, off.item)] {
        let pose = [
            bone.translation[0],
            bone.translation[1],
            bone.translation[2],
            bone.rotation[0],
            bone.rotation[1],
            bone.rotation[2],
            1.0,
        ];
        let found = reply.out.iter().any(|out| match (kind, out) {
            (
                0,
                __host::Output::HandPose {
                    hand: Hand::Off,
                    pose: p,
                },
            ) => *p == pose,
            (
                1,
                __host::Output::ArmPose {
                    hand: Hand::Off,
                    pose: p,
                },
            ) => *p == pose,
            (
                2,
                __host::Output::ItemPose {
                    hand: Hand::Off,
                    pose: p,
                },
            ) => *p == pose,
            _ => false,
        });
        assert!(found, "offhand pose {kind} was not published");
    }
    assert!(reply.out.iter().any(|out| matches!(
        out,
        __host::Output::HandPose {
            hand: Hand::Main,
            ..
        }
    )));
    assert!(reply.out.contains(&__host::Output::ArmPartPose {
        hand: Hand::Off,
        part: "left_sleeve".into(),
        pose: sleeve_pose(off.arm),
    }));
    for layer in 0..2 {
        assert!(reply.out.contains(&__host::Output::ItemPartPose(
            Hand::Off,
            layer,
            item_layer_pose(off.item, layer),
        )));
    }

    let old = call(Call::Frame(0.1));
    assert!(!old.out.iter().any(|out| matches!(
        out,
        __host::Output::HandPose {
            hand: Hand::Off,
            ..
        } | __host::Output::ArmPose {
            hand: Hand::Off,
            ..
        } | __host::Output::ItemPose {
            hand: Hand::Off,
            ..
        } | __host::Output::ArmPartPose {
            hand: Hand::Off,
            ..
        } | __host::Output::ItemPartPose(Hand::Off, _, _)
    )));
}

#[test]
fn view_overrides_follow_the_action_and_restore_vanilla_progress() {
    call(Call::Init {
        id: "demo".into(),
        name: "Demo".into(),
        data_dir: "/tmp/unused".into(),
    });
    call(Call::Command {
        name: "fp".into(),
        args: "inspect".into(),
    });
    let inspect = call(Call::Frame(0.5));
    assert!(inspect.out.contains(&__host::Output::EquipProgress(
        Hand::Main,
        Some(inspect_blend(0.25) * 0.9)
    )));
    assert!(
        !inspect
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::EquipProgress(Hand::Off, _)))
    );

    call(Call::Command {
        name: "fp".into(),
        args: "swing".into(),
    });
    let swing = call(Call::Frame(0.18));
    assert!(
        swing
            .out
            .contains(&__host::Output::EquipProgress(Hand::Main, None))
    );
    assert!(
        swing
            .out
            .contains(&__host::Output::SwingProgress(Hand::Main, Some(0.5)))
    );
    assert!(
        !swing
            .out
            .iter()
            .any(|out| matches!(out, __host::Output::SwingProgress(Hand::Off, _)))
    );

    let restored = call(Call::Frame(0.7));
    assert!(
        restored
            .out
            .contains(&__host::Output::SwingProgress(Hand::Main, None))
    );
    let mut idle = call(Call::Frame(0.7));
    for _ in 0..4 {
        idle = call(Call::Frame(0.7));
    }
    assert!(!idle.out.iter().any(|out| matches!(
        out,
        __host::Output::SwingProgress(Hand::Main, Some(_))
            | __host::Output::EquipProgress(Hand::Main, Some(_))
    )));
}

#[test]
fn a_frame_publishes_shader_slots_without_touching_other_slots() {
    call(Call::Init {
        id: "demo".into(),
        name: "Demo".into(),
        data_dir: "/tmp/unused".into(),
    });
    call(Call::Command {
        name: "fp".into(),
        args: "swing".into(),
    });
    let frame = call(Call::Frame(0.18));
    let expected = shader_params(Action::Swing, 0.18, pose_for(Action::Swing, 0.18));
    let got = frame
        .out
        .iter()
        .find_map(|out| match out {
            __host::Output::ShaderPackParams(params) => Some(*params),
            _ => None,
        })
        .expect("shader pack params");
    assert_eq!(got[0], expected[0]);
    assert_eq!(got[0][0], Action::Swing as u8 as f32);
    assert!((got[0][1] - 0.5).abs() < 1e-6);
    for slot in &got[1..] {
        assert!(slot.iter().all(|v| v.is_nan()), "{slot:?}");
    }
}

#[test]
fn an_offhand_layer_follows_the_rendered_stack() {
    call(Call::Init {
        id: "demo".into(),
        name: "Demo".into(),
        data_dir: "/tmp/unused".into(),
    });
    let carried = call_with_atlas(Call::Frame(0.1), carried_frame_atlas);
    assert!(!carried.panicked);
    let layer = __host::Output::HeldItemLayer {
        hand: Hand::Off,
        item: "minecraft:emerald".into(),
        color: Some(0x40_FF_FF_FF),
        full_bright: true,
    };
    assert!(carried.out.contains(&layer));
    assert!(!carried.out.iter().any(|out| matches!(
        out,
        __host::Output::HeldItemLayer {
            hand: Hand::Main,
            ..
        }
    )));

    let empty = call_with_atlas(Call::Frame(0.1), hand_frame_atlas);
    assert!(!empty.panicked);
    assert!(!empty.out.iter().any(|out| matches!(
        out,
        __host::Output::HeldItemLayer {
            hand: Hand::Off,
            ..
        }
    )));
}
