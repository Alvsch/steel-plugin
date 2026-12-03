use std::str::FromStr;

use steel_core::{
    inventory::prelude::ItemStack,
    plugin_api::event::item::{CraftItemEvent, ItemDropEvent},
};
use steel_utils::Identifier;

use crate::{
    linker::{
        event::WasmEvent,
        host::plugin_sdk::event::{self},
    },
    plugin::PluginResources,
};

pub(super) fn lower_item_stack(stack: &ItemStack) -> event::ItemStack {
    event::ItemStack {
        item: stack.item().key.to_string(),
        count: stack.count(),
    }
}

pub(super) fn raise_item_stack(stack: &mut ItemStack, returned: event::ItemStack) {
    match Identifier::from_str(&returned.item) {
        Ok(item) => {
            stack.set_item(&item);
            if stack.item().key != item {
                tracing::warn!(item = %item, "plugin returned an unknown item identifier");
            }
        }
        Err(error) => {
            tracing::warn!(item = %returned.item, %error, "plugin returned an invalid item identifier");
        }
    }
    stack.set_count(returned.count);
}

impl WasmEvent for ItemDropEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::ItemDropEvent(event::ItemDropEvent {
            player: resources.table.push(std::sync::Arc::clone(self.player()))?,
            item: lower_item_stack(&self.item),
            cancelled: self.cancelled,
        }))
    }

    fn raise(&mut self, returned: event::Event) {
        let event::Event::ItemDropEvent(returned) = returned else {
            return;
        };
        raise_item_stack(&mut self.item, returned.item);
        self.cancelled = returned.cancelled;
    }
}

impl WasmEvent for CraftItemEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::CraftItemEvent(event::CraftItemEvent {
            player: resources.table.push(std::sync::Arc::clone(self.player()))?,
            recipe: self.recipe().to_string(),
            item: lower_item_stack(&self.item),
            cancelled: self.cancelled,
        }))
    }

    fn raise(&mut self, returned: event::Event) {
        let event::Event::CraftItemEvent(returned) = returned else {
            return;
        };
        raise_item_stack(&mut self.item, returned.item);
        self.cancelled = returned.cancelled;
    }
}
