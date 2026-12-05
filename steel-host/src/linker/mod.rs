pub mod data;
pub mod event;
pub mod logging;
pub mod menu;
pub mod player;
pub mod rpc;
pub mod server;
pub mod text_component;
pub mod world;

use wasmtime::component::{HasSelf, Linker};

pub use crate::linker::menu::{BuilderRep, MenuContainer, MenuHandlerRep, MenuPlan, SectionRep};
use crate::{linker::host::plugin_sdk, plugin::PluginState};

pub type HostLinker = Linker<PluginState>;

pub type PlayerRep = std::sync::Weak<steel_core::player::Player>;
pub type ServerRep = std::sync::Weak<steel_core::server::Server>;
pub type WorldRep = std::sync::Weak<steel_core::world::World>;
pub type BlockStateRep = steel_utils::BlockStateId;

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
    },
    with: {
        "host:plugin-sdk/player.player": PlayerRep,
        "host:plugin-sdk/menu.container": MenuContainer,
        "host:plugin-sdk/menu.section": SectionRep,
        "host:plugin-sdk/menu.menu-builder": BuilderRep,
        "host:plugin-sdk/menu.menu": MenuPlan,
        "host:plugin-sdk/menu.menu-handler": MenuHandlerRep,
        "host:plugin-sdk/text-component.text-component": text_components::TextComponent,
        "host:plugin-sdk/server.server": ServerRep,
        "host:plugin-sdk/world.world": WorldRep,
        "host:plugin-sdk/world.block-state": BlockStateRep,
        "host:plugin-sdk/world.chunk": ChunkRep,
    }
});

pub fn add_to_linker(linker: &mut HostLinker) -> wasmtime::Result<()> {
    plugin_sdk::logging::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    plugin_sdk::menu::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    plugin_sdk::player::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    plugin_sdk::rpc::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    plugin_sdk::event::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    plugin_sdk::text_component::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    plugin_sdk::server::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    plugin_sdk::world::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    Ok(())
}
