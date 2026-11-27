//! Tab list order and shown ping a server mod sets for one connected player.
use super::*;

/// The tab row overrides a server mod set for one player: its order and the
/// ping shown in place of the keep-alive latency.
#[derive(Default)]
pub struct ListRow {
    pub order: i32,
    pub latency: Option<i32>,
}

impl Hub {
    /// A player's tab-list row changed (`UPDATE_LIST_ORDER`): kept by UUID,
    /// sent to every viewer now and with each entry they get later, so the
    /// order stays when the player leaves and comes back.
    pub fn set_list_order(&mut self, uuid: u128, order: i32) {
        self.list_orders.entry(uuid).or_default().order = order;
        self.broadcast(&C::PlayerInfoUpdate(play::PlayerInfoUpdate {
            actions: 0x40,
            entries: vec![play::PlayerInfo {
                uuid,
                list_order: Some(order),
                ..Default::default()
            }],
        }));
    }

    /// A player's tab-list ping changed (`UPDATE_LATENCY`): the mod's value is
    /// kept by UUID and sent with every entry and every `PlayerList.tick`
    /// refresh, so measured keep-alives do not write it back. `None` sends the
    /// latency the server measured again.
    pub fn set_list_latency(&mut self, uuid: u128, latency: Option<i32>) {
        self.list_orders.entry(uuid).or_default().latency = latency;
        let shown = latency.unwrap_or_else(|| self.measured_latency(uuid));
        self.broadcast(&C::PlayerInfoUpdate(play::PlayerInfoUpdate {
            actions: 0x10,
            entries: vec![play::PlayerInfo {
                uuid,
                latency: Some(shown),
                ..Default::default()
            }],
        }));
    }

    /// The ping a viewer should draw for a player, the mod's value when set.
    pub fn shown_latency(&self, uuid: u128, measured: i32) -> i32 {
        self.list_orders
            .get(&uuid)
            .and_then(|r| r.latency)
            .unwrap_or(measured)
    }

    fn measured_latency(&self, uuid: u128) -> i32 {
        self.guests
            .iter()
            .find(|g| g.uuid == uuid)
            .map_or(0, |g| g.latency.load(Ordering::Relaxed))
    }
}
