mod block;
mod inventory;
mod item;
mod player;

use crate::linker::event::WasmEvent;

use steel_core::plugin_api::event::{
    block::{BlockBreakEvent, BlockPlaceEvent},
    inventory::{InventoryClickEvent, InventoryCloseEvent, InventoryOpenEvent},
    item::{CraftItemEvent, ItemDropEvent},
    player::{
        PlayerChatEvent, PlayerDeathEvent, PlayerGamemodeChangeEvent, PlayerInteractEntityEvent,
        PlayerInteractEvent, PlayerJoinEvent, PlayerLeaveEvent, PlayerLoadedEvent, PlayerMoveEvent,
        PlayerRespawnEvent, PlayerTeleportEvent,
    },
};
use steel_plugin_core::EventKind;

macro_rules! wasm_events {
    ($($kind:path => $ty:ty),* $(,)?) => {
        pub fn as_wasm_event(
            kind: EventKind,
            any: &mut (dyn std::any::Any + Send),
        ) -> Option<&mut dyn WasmEvent> {
            match kind {
                $($kind => any
                    .downcast_mut::<$ty>()
                    .map(|e| e as &mut dyn WasmEvent),)*
            }
        }
    };
}

wasm_events! {
    EventKind::PlayerJoin => PlayerJoinEvent,
    EventKind::PlayerLoaded => PlayerLoadedEvent,
    EventKind::PlayerLeave => PlayerLeaveEvent,
    EventKind::PlayerChat => PlayerChatEvent,
    EventKind::PlayerMove => PlayerMoveEvent,
    EventKind::PlayerTeleport => PlayerTeleportEvent,
    EventKind::PlayerInteract => PlayerInteractEvent,
    EventKind::PlayerInteractEntity => PlayerInteractEntityEvent,
    EventKind::PlayerDeath => PlayerDeathEvent,
    EventKind::PlayerRespawn => PlayerRespawnEvent,
    EventKind::PlayerGamemodeChange => PlayerGamemodeChangeEvent,
    EventKind::BlockBreak => BlockBreakEvent,
    EventKind::BlockPlace => BlockPlaceEvent,
    EventKind::InventoryClick => InventoryClickEvent,
    EventKind::InventoryOpen => InventoryOpenEvent,
    EventKind::InventoryClose => InventoryCloseEvent,
    EventKind::ItemDrop => ItemDropEvent,
    EventKind::CraftItem => CraftItemEvent,
}
