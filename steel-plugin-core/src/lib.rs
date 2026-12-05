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
    strum::EnumIter,
    strum::FromRepr,
)]
#[repr(u32)]
pub enum EventKind {
    PlayerJoin,
    PlayerLoaded,
    PlayerLeave,
    PlayerChat,
    PlayerMove,
    PlayerTeleport,
    PlayerInteract,
    PlayerInteractEntity,
    PlayerDeath,
    PlayerRespawn,
    PlayerGamemodeChange,

    BlockBreak,
    BlockPlace,

    InventoryClick,
    InventoryOpen,
    InventoryClose,
    ItemDrop,
    CraftItem,
}

impl From<&str> for EventKind {
    fn from(value: &str) -> Self {
        match value {
            "PlayerJoinEvent" => Self::PlayerJoin,
            "PlayerLoadedEvent" => Self::PlayerLoaded,
            "PlayerLeaveEvent" => Self::PlayerLeave,
            "PlayerChatEvent" => Self::PlayerChat,
            "PlayerMoveEvent" => Self::PlayerMove,
            "PlayerTeleportEvent" => Self::PlayerTeleport,
            "PlayerInteractEvent" => Self::PlayerInteract,
            "PlayerInteractEntityEvent" => Self::PlayerInteractEntity,
            "PlayerDeathEvent" => Self::PlayerDeath,
            "PlayerRespawnEvent" => Self::PlayerRespawn,
            "PlayerGamemodeChangeEvent" => Self::PlayerGamemodeChange,
            "BlockBreakEvent" => Self::BlockBreak,
            "BlockPlaceEvent" => Self::BlockPlace,
            "InventoryClickEvent" => Self::InventoryClick,
            "InventoryOpenEvent" => Self::InventoryOpen,
            "InventoryCloseEvent" => Self::InventoryClose,
            "ItemDropEvent" => Self::ItemDrop,
            "CraftItemEvent" => Self::CraftItem,
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use strum::IntoEnumIterator;

    use super::EventKind;

    #[test]
    fn event_names_map_to_every_kind() {
        fn event_name(kind: EventKind) -> &'static str {
            match kind {
                EventKind::PlayerJoin => "PlayerJoinEvent",
                EventKind::PlayerLoaded => "PlayerLoadedEvent",
                EventKind::PlayerLeave => "PlayerLeaveEvent",
                EventKind::PlayerChat => "PlayerChatEvent",
                EventKind::PlayerMove => "PlayerMoveEvent",
                EventKind::PlayerTeleport => "PlayerTeleportEvent",
                EventKind::PlayerInteract => "PlayerInteractEvent",
                EventKind::PlayerInteractEntity => "PlayerInteractEntityEvent",
                EventKind::PlayerDeath => "PlayerDeathEvent",
                EventKind::PlayerRespawn => "PlayerRespawnEvent",
                EventKind::PlayerGamemodeChange => "PlayerGamemodeChangeEvent",
                EventKind::BlockBreak => "BlockBreakEvent",
                EventKind::BlockPlace => "BlockPlaceEvent",
                EventKind::InventoryClick => "InventoryClickEvent",
                EventKind::InventoryOpen => "InventoryOpenEvent",
                EventKind::InventoryClose => "InventoryCloseEvent",
                EventKind::ItemDrop => "ItemDropEvent",
                EventKind::CraftItem => "CraftItemEvent",
            }
        }

        for kind in EventKind::iter() {
            let name = event_name(kind);
            assert_eq!(EventKind::from(name), kind, "{name}");
        }
    }
}
