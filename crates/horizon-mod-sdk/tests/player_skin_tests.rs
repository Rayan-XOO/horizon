//! Host-side smoke for the player skin lookup: the C call the game answers.
#![cfg(feature = "host")]
use horizon_mod_sdk::{
    __host, Registration, chat, net,
    wire::{self, Call, Input, Request, SdkCall},
};
use std::ffi::c_void;

const BOB: u128 = 0x1234;
const ALEX: u128 = 0xabcd;

const EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        chat::show(&format!(
            "{}|{}",
            net::player_skin(BOB),
            net::player_skin(ALEX)
        ));
    },
    command: |_, _| Ok(None),
    chat: |_| {},
    player_chat: |_| {},
    plugin_message: |_, _| {},
    chat_info: |_| {},
    disconnect: |_| {},
    server_plugin_message: |_, _, _| {},
    incoming_chat: |_| {},
    server_player_joined: |_, _| {},
    server_player_left: |_, _| {},
};

extern "C" fn take(ctx: *mut c_void, bytes: *const u8, len: usize) {
    unsafe { (*ctx.cast::<Vec<u8>>()).extend_from_slice(std::slice::from_raw_parts(bytes, len)) };
}

extern "C" fn atlas(
    _ctx: *mut c_void,
    kind: u32,
    query: *const u8,
    len: usize,
    reply: wire::ReplyFn,
    reply_ctx: *mut c_void,
) {
    if kind == net::PLAYER_SKIN_READ {
        let player: u128 =
            postcard::from_bytes(unsafe { std::slice::from_raw_parts(query, len) }).unwrap();
        let skin = if player == BOB {
            "entity/player/slim/ari"
        } else {
            "entity/player/wide/steve"
        }
        .to_owned();
        let bytes = postcard::to_allocvec(&skin).unwrap();
        reply(reply_ctx, bytes.as_ptr(), bytes.len());
    }
}

extern "C" fn old_host_atlas(
    _ctx: *mut c_void,
    _kind: u32,
    _query: *const u8,
    _len: usize,
    _reply: wire::ReplyFn,
    _reply_ctx: *mut c_void,
) {
}

fn call(atlas: wire::AtlasFn) -> wire::Reply {
    let req = Request {
        call: Call::Frame(0.1),
        input: Input::default(),
    };
    let bytes = postcard::to_allocvec(&req).unwrap();
    let mut out = Vec::new();
    let call = SdkCall {
        version: wire::VERSION,
        req: bytes.as_ptr(),
        len: bytes.len(),
        reply: take,
        reply_ctx: (&raw mut out).cast(),
        atlas,
        atlas_ctx: std::ptr::null_mut(),
        atlas_version: 0,
    };
    wire::serve(&EXPORTS, &call);
    postcard::from_bytes(&out).unwrap()
}

#[test]
fn a_frame_reads_each_players_skin_sprite() {
    let reply = call(atlas);
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. }
            if text == "entity/player/slim/ari|entity/player/wide/steve"
    )));
}

#[test]
fn an_old_host_has_no_skin_lookup() {
    let reply = call(old_host_atlas);
    assert!(!reply.panicked);
    assert!(
        reply
            .out
            .iter()
            .any(|o| matches!(o, __host::Output::Chat { text, .. } if text == "|"))
    );
}
