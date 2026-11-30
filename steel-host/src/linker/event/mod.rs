mod handler;

use std::sync::Arc;

use crate::{
    error::PluginContractError,
    linker::host::plugin_sdk::event,
    plugin::{Plugin, PluginResources, PluginRuntime, PluginState},
};

use steel_core::plugin_api::{
    event::{
        PluginEvent,
        player::{PlayerJoinEvent, PlayerLeaveEvent},
    },
    text_components::TextComponent,
};

pub(crate) use handler::{HandlerFn, HandlerRegistry};
use steel_plugin_core::EventKind;

impl event::Host for PluginState {
    fn register_event(&mut self, handler_id: u32, kind: u32, priority: i32) {
        self.host.handler_registry.write().subscribe(
            EventKind::from_repr(kind).expect("should be valid"),
            self.meta.name.clone(),
            handler_id,
            priority as i8,
        );
    }
}

pub(crate) trait WasmEvent: PluginEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event>;
    fn raise(&mut self, returned: event::Event);
}

impl WasmEvent for PlayerJoinEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::PlayerJoinEvent(event::PlayerJoinEvent {
            player: resources.table.push(Arc::clone(&self.player))?,
            disconnect: None,
        }))
    }

    fn raise(&mut self, returned: event::Event) {
        let event::Event::PlayerJoinEvent(event) = returned else {
            return;
        };
        if let Some(reason) = event.disconnect {
            self.disconnect = Some(TextComponent::plain(reason));
        }
    }
}

impl WasmEvent for PlayerLeaveEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::PlayerLeaveEvent(event::PlayerLeaveEvent {
            player: resources.table.push(Arc::clone(&self.player))?,
        }))
    }

    fn raise(&mut self, _returned: event::Event) {}
}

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
    EventKind::PlayerLeave => PlayerLeaveEvent,
}

fn dispatch_event(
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
    event.raise(returned);

    Ok(())
}
