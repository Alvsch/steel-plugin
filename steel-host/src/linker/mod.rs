pub mod container;
pub mod data;
pub mod event;
pub mod item;
pub mod logging;
pub mod menu;
pub mod player;
pub mod rpc;
pub mod server;
pub mod text_component;
pub mod world;

use steel_core::inventory::menu::Menu;
use wasmtime::component::Linker;

use crate::plugin::PluginState;

pub use crate::linker::menu::{BuilderRep, MenuHandlerRep, MenuPlan, SectionRep};
pub use steel_core::inventory::lock::ContainerRef;
pub use steel_registry::data_components::DataComponentPatch;

pub type HostLinker = Linker<PluginState>;

pub type PlayerRep = std::sync::Weak<steel_core::player::Player>;
pub type ServerRep = std::sync::Weak<steel_core::server::Server>;
pub type WorldRep = std::sync::Weak<steel_core::world::World>;
pub type BlockStateRep = steel_utils::BlockStateId;

pub struct MenuView {
    pub menu: Menu,
    pub container_ref: Vec<ContainerRef>,
}

impl host::plugin_sdk::data::Host for PluginState {}
impl host::plugin_sdk::container::Host for PluginState {}
impl host::plugin_sdk::command::Host for PluginState {}

pub struct ChunkRep {
    pub world: WorldRep,
    pub pos: steel_utils::ChunkPos,
}

wasmtime::component::bindgen!({
    path: "../wit",
    exports: { default: trappable },
    imports: {
        "host:plugin-sdk/text-component": trappable,
        "host:plugin-sdk/server": trappable,
        "host:plugin-sdk/player": trappable,
        "host:plugin-sdk/menu": trappable,
        "host:plugin-sdk/world": trappable,
        "host:plugin-sdk/container": trappable,
        "host:plugin-sdk/item": trappable,
    },
    with: {
        "host:plugin-sdk/player.player": PlayerRep,
        "host:plugin-sdk/container.container": ContainerRef,
        "host:plugin-sdk/item.data-component-patch": DataComponentPatch,
        "host:plugin-sdk/menu.menu-view": MenuView,
        "host:plugin-sdk/menu.section": SectionRep,
        "host:plugin-sdk/menu.menu": MenuPlan,
        "host:plugin-sdk/menu.menu-handler": MenuHandlerRep,
        "host:plugin-sdk/menu.menu-builder": BuilderRep,
        "host:plugin-sdk/text-component.text-component": text_components::TextComponent,
        "host:plugin-sdk/server.server": ServerRep,
        "host:plugin-sdk/world.world": WorldRep,
        "host:plugin-sdk/world.block-state": BlockStateRep,
        "host:plugin-sdk/world.chunk": ChunkRep,
    },
});
