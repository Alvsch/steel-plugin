use std::sync::Arc;

use crate::{
    linker::{event::WasmEvent, host::plugin_sdk::event},
    plugin::PluginResources,
};

use steel_core::plugin_api::{
    event::player::{PlayerJoinEvent, PlayerLeaveEvent},
    text_components::TextComponent,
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
    EventKind::PlayerLeave => PlayerLeaveEvent,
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
