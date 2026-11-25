use first_person_demo::{Action, current_pose, pose_for};
use horizon_mod_sdk::{
    __host,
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

fn call(call: Call) -> wire::Reply {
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
        atlas,
        atlas_ctx: std::ptr::null_mut(),
        atlas_version: 0,
    };
    wire::serve(&first_person_demo::__EXPORTS, &sdk);
    postcard::from_bytes(&out).unwrap()
}

#[test]
fn idle_and_swing_move_both_bones() {
    let idle = pose_for(Action::Idle, 0.0);
    assert_ne!(idle.arm.rotation, pose_for(Action::Idle, 0.7).arm.rotation);
    assert_ne!(idle.empty_arm.rotation, pose_for(Action::Idle, 0.7).empty_arm.rotation);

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
}
