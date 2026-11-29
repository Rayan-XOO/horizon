//! The C layout and version prebuilt ABI 4 mods were built against. A field
//! added in the middle or removed makes an old library unsafe to call. ABI 5
//! appends to State, so the original offsets are pinned on 64-bit targets.
#![cfg(target_pointer_width = "64")]
use horizon_native_abi::{ABI, Host, ModTable, State, Str};

#[test]
fn abi_4_structs_keep_their_original_layout() {
    assert_eq!(ABI, 5);

    assert_eq!(std::mem::size_of::<Str>(), 16);
    assert_eq!(std::mem::offset_of!(Str, ptr), 0);
    assert_eq!(std::mem::offset_of!(Str, len), 8);

    assert_eq!(std::mem::size_of::<Host>(), 72);
    assert_eq!(std::mem::offset_of!(Host, abi), 0);
    assert_eq!(std::mem::offset_of!(Host, ctx), 8);
    assert_eq!(std::mem::offset_of!(Host, log), 16);
    assert_eq!(std::mem::offset_of!(Host, chat), 24);
    assert_eq!(std::mem::offset_of!(Host, hud_line), 32);
    assert_eq!(std::mem::offset_of!(Host, data_dir), 40);
    assert_eq!(std::mem::offset_of!(Host, set_option), 56);
    assert_eq!(std::mem::offset_of!(Host, run_command), 64);

    assert_eq!(std::mem::size_of::<State>(), 112);
    assert_eq!(std::mem::offset_of!(State, player_flags), 96);
    assert_eq!(std::mem::offset_of!(State, time_since_rest), 100);
    assert_eq!(std::mem::offset_of!(State, attack_strength), 104);
    assert_eq!(std::mem::offset_of!(State, in_world), 0);
    assert_eq!(std::mem::offset_of!(State, playing), 1);
    assert_eq!(std::mem::offset_of!(State, x), 8);
    assert_eq!(std::mem::offset_of!(State, yaw), 32);
    assert_eq!(std::mem::offset_of!(State, pitch), 36);
    assert_eq!(std::mem::offset_of!(State, ticks), 40);
    assert_eq!(std::mem::offset_of!(State, aim_hit), 48);
    assert_eq!(std::mem::offset_of!(State, aim_block), 52);
    assert_eq!(std::mem::offset_of!(State, aim_point), 64);
    assert_eq!(std::mem::offset_of!(State, min_y), 88);
    assert_eq!(std::mem::offset_of!(State, dimension), 92);

    assert_eq!(std::mem::size_of::<ModTable>(), 48);
    assert_eq!(std::mem::offset_of!(ModTable, abi), 0);
    assert_eq!(std::mem::offset_of!(ModTable, state), 8);
    assert_eq!(std::mem::offset_of!(ModTable, tick), 16);
    assert_eq!(std::mem::offset_of!(ModTable, hud), 24);
    assert_eq!(std::mem::offset_of!(ModTable, key), 32);
    assert_eq!(std::mem::offset_of!(ModTable, command), 40);
}
