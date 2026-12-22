//! Opening a world to players of another edition (Bedrock phones, consoles and PCs) beside its
//! LAN guests: a crate above the engine registers a [`Bridge`], and the in-world options then
//! offer it next to "Open to LAN". The bridge joins the world's LAN port over loopback, one
//! offline Java session per player, so its players are LAN guests to the engine.
//!
//! An online-mode world would refuse those sessions; the bridge [`admit`]s each name just before
//! its session connects, and the LAN login lets that one name in from loopback without the
//! session service ([`engine::take_admitted`]).
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::TooLate;
use crate::registry::Registry;

/// What the bridge is doing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Closed.
    #[default]
    Off,
    /// Taking players: where they join (`address`, a host name: Bedrock refuses a bare IP, and
    /// `port`) and how many are in.
    Open { address: String, port: u16, players: usize },
    /// It could not open, or stopped: why.
    Failed(String),
}

/// What [`Bridge::open`] needs from the game.
#[derive(Clone, Debug)]
pub struct Open {
    /// The world's LAN port on loopback.
    pub java_port: u16,
    /// The world's name, shown in the other edition's server list.
    pub name: String,
    /// The prepared game files (recipes, tags, registries, language files).
    pub resources: PathBuf,
    /// The game folder: the bridge keeps its files (its server key) there.
    pub game_dir: PathBuf,
    /// The language code the player chose (`ru_ru`).
    pub language: String,
}

/// A bridge to another edition. Called on the game thread; must return quickly (it runs on
/// threads of its own).
pub trait Bridge: Sync {
    /// Opens the world to the other edition and says how that went (its ports are open, or why
    /// not). Opening an open bridge reopens it.
    fn open(&self, open: Open) -> State;
    /// Lets every player of the other edition go and closes the ports.
    fn close(&self);
    /// What it is doing now. Cheap: asked every frame the options are shown.
    fn state(&self) -> State;
}

static BRIDGES: Registry<dyn Bridge> = Registry::new();

/// Registers the bridge. Before the game starts, as [`crate::register`]; the first one is used.
pub fn register(bridge: &'static dyn Bridge) -> Result<(), TooLate> {
    BRIDGES.register(bridge)
}

/// The registered bridge, if any.
pub fn bridge() -> Option<&'static dyn Bridge> {
    BRIDGES.all().first().copied()
}

/// How long an admission waits for its session.
const ADMIT_FOR: Duration = Duration::from_secs(30);

static ADMITTED: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());

/// The client brand a bridge's Java sessions announce (horizon_bedrock::java::BRIDGE_BRAND).
pub const BRIDGE_BRAND: &str = "horizon-bedrock";

/// The names whose sessions the bridge brought in, until it closes.
static BRIDGED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The bridge: `name`'s session connects over loopback in a moment; let it in offline once.
pub fn admit(name: &str) {
    let mut list = ADMITTED.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    list.retain(|(_, at)| now.duration_since(*at) < ADMIT_FOR);
    list.push((name.to_owned(), now));
}

static OPENED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The engine's side.
pub mod engine {
    use super::*;
    use std::sync::atomic::Ordering;

    /// Opens the bridge for the world on show; remembered so that closing the world closes it.
    pub fn open(open: Open) -> Option<State> {
        let bridge = bridge()?;
        let state = bridge.open(open);
        OPENED.store(matches!(state, State::Open { .. }), Ordering::Relaxed);
        Some(state)
    }

    /// Closes the bridge, if it is open.
    pub fn close() {
        BRIDGED.lock().unwrap_or_else(|e| e.into_inner()).clear();
        if OPENED.swap(false, Ordering::Relaxed)
            && let Some(bridge) = bridge()
        {
            bridge.close();
        }
    }

    /// Whether the bridge was opened and not closed since.
    pub fn is_open() -> bool {
        OPENED.load(Ordering::Relaxed)
    }

    /// Once a frame: the world on show is open to LAN (or friends). When it no longer is (LAN
    /// closed, the world left), the bridge closes too: its players were LAN guests. One load.
    pub fn published(open: bool) {
        if !open {
            close();
        }
    }

    /// Whether `name` was [`admit`]ted in the last 30 seconds; the admission is used up.
    /// Only for a connection from loopback.
    pub fn take_admitted(name: &str) -> bool {
        let mut list = ADMITTED.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        list.retain(|(_, at)| now.duration_since(*at) < ADMIT_FOR);
        match list.iter().position(|(n, _)| n == name) {
            Some(i) => {
                list.swap_remove(i);
                let mut bridged = BRIDGED.lock().unwrap_or_else(|e| e.into_inner());
                if !bridged.iter().any(|n| n == name) {
                    bridged.push(name.to_owned());
                }
                true
            }
            None => false,
        }
    }

    /// Whether `name` came in through the bridge (and it is still open). The other edition's
    /// client runs its own digging times and collisions, which differ from Java's (pointed
    /// dripstone, a Bedrock mining speed): the server takes the bridge's word for those instead
    /// of sending the player back or keeping a dug block.
    pub fn is_bridged(name: &str) -> bool {
        BRIDGED.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|n| n == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossplay_admission_is_used_once() {
        admit("Steve_Phone");
        assert!(!engine::take_admitted("Other"));
        assert!(engine::take_admitted("Steve_Phone"));
        assert!(!engine::take_admitted("Steve_Phone"));
        assert!(engine::is_bridged("Steve_Phone") && !engine::is_bridged("Other"));
    }
}
