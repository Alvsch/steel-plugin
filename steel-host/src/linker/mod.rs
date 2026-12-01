pub mod event;
pub mod logging;
pub mod player;
pub mod rpc;
pub mod text_component;

use wasmtime::component::{HasSelf, Linker};

use crate::{linker::host::plugin_sdk, plugin::PluginState};

pub type HostLinker = Linker<PluginState>;

pub type PlayerRep = std::sync::Arc<steel_core::player::Player>;

wasmtime::component::bindgen!({
    path: "../wit",
    exports: { default: trappable },
    imports: {
        "host:plugin-sdk/text-component": trappable
    },
    with: {
        "host:plugin-sdk/player.player": PlayerRep,
        "host:plugin-sdk/text-component.text-component": text_components::TextComponent,
    }
});

pub fn add_to_linker(linker: &mut HostLinker) -> wasmtime::Result<()> {
    plugin_sdk::logging::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    plugin_sdk::player::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    plugin_sdk::rpc::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    plugin_sdk::event::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    plugin_sdk::text_component::add_to_linker::<_, HasSelf<_>>(linker, |state| state)?;
    Ok(())
}
