//! Tab list order a server mod sets for one connected player.
use super::*;

impl Hub {
    /// A player's tab-list row changed (`UPDATE_LIST_ORDER`): kept by UUID,
    /// sent to every viewer now and with each entry they get later, so the
    /// order stays when the player leaves and comes back.
    pub fn set_list_order(&mut self, uuid: u128, order: i32) {
        self.list_orders.insert(uuid, order);
        self.broadcast(&C::PlayerInfoUpdate(play::PlayerInfoUpdate {
            actions: 0x40,
            entries: vec![play::PlayerInfo {
                uuid,
                list_order: Some(order),
                ..Default::default()
            }],
        }));
    }
}
