use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

pub fn write(level: Level, message: &str) {
    let level = match level {
        Level::Debug => ::log::Level::Debug,
        Level::Info => ::log::Level::Info,
        Level::Warn => ::log::Level::Warn,
        Level::Error => ::log::Level::Error,
    };
    let id = super::__host::with(|s| {
        if s.logs.len() < 256 {
            s.logs.push((level as u8, message.to_owned()));
        }
        s.id.clone()
    });
    ::log::log!(target: "horizon_mods", level, "[mod {}] {}", id, message);
}
