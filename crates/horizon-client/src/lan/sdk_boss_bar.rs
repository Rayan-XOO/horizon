//! Boss bars a server-side SDK mod shows one connected player. The bar is a
//! `ClientboundBossEventPacket` sent to that viewer alone; the SDK owns the id
//! and decides when the bar goes away. The game turns the SDK's names into the
//! packet's ordinals before the call, so this module stays below gameplay.
use super::{data::component_nbt, hub::Hub};
use crate::text::Text;
use horizon_protocol::packets::play::{self, Clientbound as C};
use horizon_world::nbt::Tag;

/// The `ADD` fields of a boss bar packet, with colour and overlay already in
/// their packet ordinals.
#[derive(Clone, Debug, PartialEq)]
pub struct SdkBossBar {
    pub name: Tag,
    pub progress: f32,
    pub color: i32,
    pub overlay: i32,
    pub darken: bool,
    pub music: bool,
    pub fog: bool,
}

impl Hub {
    /// Shows or removes one boss bar for the player `viewer`. The UUID must be
    /// one this server has placed, as `server_players` reports; nobody else
    /// sees the packet. False when that player is not on.
    pub fn sdk_boss_bar(&mut self, viewer: u128, id: u128, bar: Option<SdkBossBar>) -> bool {
        let conn = self
            .guests
            .iter()
            .find(|g| g.placed && g.uuid == viewer)
            .map(|g| g.conn);
        let Some(conn) = conn else {
            return false;
        };
        let action = match bar {
            None => play::BossAction::Remove,
            Some(bar) => play::BossAction::Add {
                name: bar.name,
                progress: bar.progress.clamp(0.0, 1.0),
                color: bar.color,
                overlay: bar.overlay,
                darken: bar.darken,
                music: bar.music,
                fog: bar.fog,
            },
        };
        self.send_to(conn, &C::BossEvent(play::BossEvent { id, action }));
        true
    }
}

impl SdkBossBar {
    /// The packet fields of an SDK `BossBarSettings` with a plain title.
    pub fn new(
        title: &str,
        progress: f32,
        color: i32,
        overlay: i32,
        darken: bool,
        music: bool,
        fog: bool,
    ) -> Self {
        Self {
            name: component_nbt(&Text::literal(title).component()),
            progress,
            color,
            overlay,
            darken,
            music,
            fog,
        }
    }
}
