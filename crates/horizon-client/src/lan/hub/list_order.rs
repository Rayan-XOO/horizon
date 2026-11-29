//! Tab list order and shown ping a server mod sets for one connected player.
use super::*;

/// The tab row overrides a server mod set for one player: its order, the ping
/// shown in place of the keep-alive latency, and the viewers it is hidden from.
#[derive(Default)]
pub struct ListRow {
    pub order: i32,
    pub latency: Option<i32>,
    pub hidden_from: crate::fast_hash::FxHashSet<u128>,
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

    /// Hides or shows one connected player's row in another connected
    /// player's Tab list (`ClientboundPlayerInfoRemove`, then the full entry
    /// when shown again). The choice belongs to that viewer and lasts while
    /// both stay connected. False when either is not on, or when a player
    /// would hide themselves.
    pub fn set_tab_player_visible(&mut self, viewer: u128, player: u128, visible: bool) -> bool {
        let on = |uuid| self.guests.iter().any(|g| g.placed && g.uuid == uuid);
        if viewer == player || !on(viewer) || !on(player) {
            return false;
        }
        if visible {
            if let Some(row) = self.list_orders.get_mut(&player) {
                row.hidden_from.remove(&viewer);
            }
        } else {
            self.list_orders
                .entry(player)
                .or_default()
                .hidden_from
                .insert(viewer);
        }
        self.sync_hidden();
        true
    }

    /// Whether a server mod hid any tab row from a viewer.
    pub(super) fn has_sdk_hidden(&self) -> bool {
        self.list_orders
            .values()
            .any(|row| !row.hidden_from.is_empty())
    }

    /// Whether a server mod hid this player's row from anyone.
    pub(super) fn any_sdk_hidden_target(&self, uuid: u128) -> bool {
        self.list_orders
            .get(&uuid)
            .is_some_and(|row| !row.hidden_from.is_empty())
    }

    /// Whether this viewer should not see the other player's tab row, from
    /// permissions, a native mod's entity rule or an SDK mod's row rule.
    pub(super) fn hides_row(&self, viewer: &Guest, other: &Guest) -> bool {
        !self.sees(viewer.permission, other.uuid)
            || viewer.tracker.hidden.contains(&other.entity_id)
            || self
                .list_orders
                .get(&other.uuid)
                .is_some_and(|row| row.hidden_from.contains(&viewer.uuid))
    }

    /// The ping override a server mod set for one connected player, read by
    /// the SDK server half's `net::server_list_latency`. None while they are
    /// offline or when no override was set.
    pub fn sdk_list_latency(&self, uuid: u128) -> Option<i32> {
        if !self.guests.iter().any(|g| g.placed && g.uuid == uuid) {
            return None;
        }
        self.list_orders.get(&uuid)?.latency
    }

    /// The tab-list order a server mod set for one connected player, read by
    /// the SDK server half's `net::server_list_order`. None while they are
    /// offline or when no order was set.
    pub fn sdk_list_order(&self, uuid: u128) -> Option<i32> {
        if !self.guests.iter().any(|g| g.placed && g.uuid == uuid) {
            return None;
        }
        self.list_orders.get(&uuid).map(|row| row.order)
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

impl Guest {
    /// Forgets the tab rows hidden by or from a player who left, returning
    /// whether this viewer had the row hidden.
    pub(super) fn forget_hidden_player(
        &mut self,
        orders: &mut std::collections::HashMap<u128, ListRow>,
        uuid: u128,
    ) -> bool {
        let was_hidden = self.tab_hidden.remove(&uuid);
        orders.retain(|player, row| {
            row.hidden_from.remove(&uuid);
            *player != uuid
        });
        was_hidden
    }
}
