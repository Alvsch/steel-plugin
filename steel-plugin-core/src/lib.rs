use semver::Version;
use serde::{Deserialize, Serialize};

pub const STEEL_API_VERSION: Version = Version::new(0, 3, 0);

#[derive(Debug, Serialize, Deserialize)]
pub struct PluginMeta {
    /// steel-plugin API version
    pub api_version: Version,
    /// plugin name
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    /// plugin description
    pub description: String,
    /// plugin version
    pub version: Version,
    /// plugin authors
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub authors: Vec<String>,
    /// list of plugin dependencies by name
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends: Vec<String>,
}

impl PluginMeta {
    #[must_use]
    pub fn serialize(&self) -> Vec<u8> {
        rmp_serde::to_vec_named(self).expect("failed to serialize")
    }
}

#[derive(
    Debug,
    Serialize,
    Deserialize,
    Clone,
    Copy,
    Hash,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    strum::FromRepr,
)]
#[repr(u32)]
pub enum EventKind {
    PlayerJoin,
    PlayerLeave,
}

impl From<&str> for EventKind {
    fn from(value: &str) -> Self {
        match value {
            "PlayerJoinEvent" => Self::PlayerJoin,
            "PlayerLeaveEvent" => Self::PlayerLeave,
            _ => unreachable!(),
        }
    }
}
