//! Which Minecraft release this process is playing. The pinned constants in
//! [`crate::version`] stay 26.3. `1.21.11` is a second profile, selected at
//! run time, and does not replace that pin.
use crate::version;

/// A release the process can play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameProfile {
    /// The pinned release.
    Pinned,
    /// Protocol 774. Facts are the client jar's `version.json`.
    V1_21_11,
}

impl GameProfile {
    /// `HORIZON_GAME_VERSION=1.21.11` selects the second profile. Anything else,
    /// including an unset variable, stays on the pin.
    pub fn selected() -> Self {
        Self::parse(std::env::var("HORIZON_GAME_VERSION").ok().as_deref())
    }

    pub fn parse(name: Option<&str>) -> Self {
        match name {
            Some("1.21.11") => Self::V1_21_11,
            _ => Self::Pinned,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Pinned => version::VANILLA_VERSION,
            Self::V1_21_11 => "1.21.11",
        }
    }

    pub fn protocol(self) -> i32 {
        match self {
            Self::Pinned => version::PROTOCOL_VERSION,
            Self::V1_21_11 => 774,
        }
    }

    pub fn data_version(self) -> i32 {
        match self {
            Self::Pinned => version::DATA_VERSION,
            Self::V1_21_11 => 4671,
        }
    }

    /// Native packets, not the older-server adapter.
    pub fn uses_adapter(self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pin_stays_26_3_unless_1_21_11_is_named() {
        assert_eq!(GameProfile::parse(None).name(), "26.3");
        assert_eq!(GameProfile::parse(Some("26.3")).protocol(), 777);
        assert_eq!(GameProfile::parse(Some("1.21.11")).protocol(), 774);
        assert_eq!(GameProfile::parse(Some("1.21.11")).data_version(), 4671);
        assert!(!GameProfile::V1_21_11.uses_adapter());
        assert_eq!(version::PROTOCOL_VERSION, 777);
    }
}
