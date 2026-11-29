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

    /// Folder under `.local/horizon-client` for this profile. The pin stays `26.3`.
    pub fn resources_name(self) -> &'static str {
        self.name()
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

    /// Whether a per-version table ([`Self::data_version`]) written for this
    /// process's profile may be read. Tables are private, version-specific
    /// data, so only the playing profile's version is accepted: a 26.3 table
    /// is refused while 1.21.11 plays, and the other way round.
    pub fn accepts_data_version(self, value: i32) -> bool {
        value == self.data_version()
    }

    /// Native packets, not the older-server adapter.
    pub fn uses_adapter(self) -> bool {
        false
    }

    /// Protocol on the wire. A 1.21.11 setting forces 774. Otherwise a server
    /// that reports 774 is joined as 1.21.11, and every other report stays on
    /// the pin so a 26.3 server is unchanged.
    pub fn wire_protocol(self, server_protocol: Option<i32>) -> i32 {
        match self {
            Self::V1_21_11 => 774,
            Self::Pinned if server_protocol == Some(774) => 774,
            Self::Pinned => version::PROTOCOL_VERSION,
        }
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
        assert_eq!(GameProfile::Pinned.resources_name(), "26.3");
        assert_eq!(GameProfile::V1_21_11.resources_name(), "1.21.11");
        assert!(!GameProfile::V1_21_11.uses_adapter());
        assert_eq!(version::PROTOCOL_VERSION, 777);
        assert_eq!(GameProfile::Pinned.wire_protocol(Some(777)), 777);
        assert_eq!(GameProfile::Pinned.wire_protocol(None), 777);
        assert_eq!(GameProfile::Pinned.wire_protocol(Some(774)), 774);
        assert_eq!(GameProfile::V1_21_11.wire_protocol(Some(777)), 774);
    }

    #[test]
    fn only_the_playing_profile_versions_are_accepted() {
        assert!(GameProfile::Pinned.accepts_data_version(version::DATA_VERSION));
        assert!(!GameProfile::Pinned.accepts_data_version(4671));
        assert!(GameProfile::V1_21_11.accepts_data_version(4671));
        assert!(!GameProfile::V1_21_11.accepts_data_version(version::DATA_VERSION));
    }
}
