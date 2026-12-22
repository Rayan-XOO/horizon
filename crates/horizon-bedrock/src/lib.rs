//! Bedrock Edition players on a Horizon world, with no Java and no proxy: the host speaks
//! Bedrock's protocol itself (docs/bedrock.md). This crate is the protocol side: RakNet, the
//! login with its Xbox check and encryption, and the packets, for every Bedrock version in
//! [`proto::VERSIONS`]. What the world looks like to a Bedrock player is the host's part.

pub mod blocks;
pub mod conn;
pub mod crypto;
pub mod gate;
#[cfg(feature = "game")]
pub mod game;
pub mod host;
pub mod io;
pub mod items;
pub mod java;
pub mod lan;
pub mod login;
pub mod mojang;
pub mod nbt;
pub mod nethernet;
pub mod palette;
pub mod proto;
pub mod recipes;
pub mod skins;
pub mod world;
pub mod raknet;

pub use gate::{DEFAULT_PORT, Gate, GateEvent};

static JAVA_DATA: std::sync::OnceLock<(std::path::PathBuf, String)> = std::sync::OnceLock::new();

/// Where the Java game's data is (recipes, tags, `registries.json`, the language files) and the
/// language Java texts are shown in: a prepared game folder or a `java-data` folder. Once,
/// before the host starts; without it `HORIZON_JAVA_DATA` and `HORIZON_BEDROCK_LANG` say.
pub fn set_java_data(dir: std::path::PathBuf, language: &str) {
    let _ = JAVA_DATA.set((dir, language.to_owned()));
}

pub(crate) fn java_data() -> (std::path::PathBuf, String) {
    JAVA_DATA.get().cloned().unwrap_or_else(|| {
        let dir = std::env::var("HORIZON_JAVA_DATA").unwrap_or_else(|_| "java-data".into());
        let lang = std::env::var("HORIZON_BEDROCK_LANG").unwrap_or_else(|_| "ru_ru".into());
        (dir.into(), lang)
    })
}
pub use login::Identity;
