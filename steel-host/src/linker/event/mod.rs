mod events;
mod handler;

use crate::{
    error::PluginContractError,
    linker::host::plugin_sdk::event,
    plugin::{Plugin, PluginResources, PluginRuntime, PluginState},
};

use steel_core::plugin_api::event::PluginEvent;
use steel_plugin_core::EventKind;

pub(crate) use events::as_wasm_event;
pub(crate) use handler::{HandlerFn, HandlerRegistry};

pub(crate) trait WasmEvent: PluginEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event>;
    fn raise(
        &mut self,
        resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()>;
}

impl event::Host for PluginState {
    fn register_event(&mut self, handler_id: u32, kind: u32, priority: i32) {
        let Some(host) = self.host_state() else {
            tracing::warn!(plugin = %self.meta.name, "plugin host was dropped before event registration");
            return;
        };
        host.handler_registry.write().subscribe(
            EventKind::from_repr(kind).expect("should be valid"),
            self.meta.name.clone(),
            handler_id,
            priority as i8,
        );
    }
}

fn call_handler(
    plugin: &Plugin,
    event: &mut dyn WasmEvent,
    handler: HandlerFn,
) -> Result<(), PluginContractError> {
    let mut runtime = plugin.runtime.lock();
    let PluginRuntime { store, bindings } = &mut *runtime;

    let arg1 = event.lower(&mut store.data_mut().resources)?;
    let returned =
        bindings
            .host_plugin_sdk_plugin_api()
            .call_event_handler(&mut *store, handler, &arg1)?;
    event.raise(&mut store.data_mut().resources, returned)?;

    Ok(())
}
