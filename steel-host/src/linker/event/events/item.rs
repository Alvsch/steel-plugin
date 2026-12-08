use std::sync::Arc;

use steel_core::plugin_api::event::item::{CraftItemEvent, ItemDropEvent};

use crate::{
    linker::{
        data::{lower_item_stack, raise_item_stack},
        event::WasmEvent,
        host::plugin_sdk::event,
    },
    plugin::PluginResources,
};

impl WasmEvent for ItemDropEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::ItemDropEvent(event::ItemDropEvent {
            player: resources.table.push(Arc::downgrade(self.player()))?,
            item: lower_item_stack(resources, &self.item)?,
            cancelled: self.cancelled,
        }))
    }

    fn raise(
        &mut self,
        resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::ItemDropEvent(returned) = returned else {
            return Ok(());
        };

        self.item = raise_item_stack(resources, returned.item)?;
        self.cancelled = returned.cancelled;

        Ok(())
    }
}

impl WasmEvent for CraftItemEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::CraftItemEvent(event::CraftItemEvent {
            player: resources.table.push(Arc::downgrade(self.player()))?,
            recipe: self.recipe().to_string(),
            item: lower_item_stack(resources, &self.item)?,
            cancelled: self.cancelled,
        }))
    }

    fn raise(
        &mut self,
        resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::CraftItemEvent(returned) = returned else {
            return Ok(());
        };

        self.item = raise_item_stack(resources, returned.item)?;
        self.cancelled = returned.cancelled;

        Ok(())
    }
}
