//! Host-side smoke for the ping history lookup: the same C call the game makes.
#![cfg(feature = "host")]
use horizon_mod_sdk::{
    __host, Registration, chat, net,
    wire::{self, Call, Input, Request, SdkCall},
};
use std::ffi::c_void;

const EXPORTS: __host::Exports = __host::Exports {
    init: || Ok(Registration::new()),
    tick: |_| {},
    frame: |_| {
        let samples = net::latency_history()
            .iter()
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        chat::show(&samples);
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
    if kind == net::LATENCY_HISTORY_READ {
        assert!(unsafe { std::slice::from_raw_parts(query, len) }.is_empty());
        let bytes = postcard::to_allocvec(&vec![12_i32, 34, -1]).unwrap();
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
fn a_frame_reads_the_ping_history() {
    let reply = call(atlas);
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text == "12,34,-1"
    )));
}

#[test]
fn an_old_host_has_no_ping_history() {
    let reply = call(old_host_atlas);
    assert!(!reply.panicked);
    assert!(reply.out.iter().any(|o| matches!(
        o,
        __host::Output::Chat { text, .. } if text.is_empty()
    )));
}
