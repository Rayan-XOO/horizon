use super::Hand;
use crate::__host;

/// Draw one extra item model over the first-person held item for this frame.
/// `item` is a namespaced item id, up to 128 bytes; invalid ids are ignored.
/// Up to four layers per hand are kept from each mod. Call this every frame
/// from `Mod::frame`; a frame without a call draws only the held item. Layers
/// follow the held item's pose, sway, swing and use animation. Stacks,
/// inventories and the server's state do not change.
pub fn held_item_layer(hand: Hand, item: &str, color: Option<u32>, full_bright: bool) {
    let valid = item.len() <= __host::LAYER_NAME_MAX
        && item.split_once(':').is_some_and(|(ns, path)| {
            !ns.is_empty()
                && !path.is_empty()
                && item.bytes().all(|b| {
                    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'/' | b':')
                })
        });
    if !valid {
        ::log::warn!("held item layer id, ignored");
        return;
    }
    __host::with(|s| {
        s.out.push(__host::Output::HeldItemLayer {
            hand,
            item: item.to_owned(),
            color,
            full_bright,
        });
    });
}
