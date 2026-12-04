use std::sync::Arc;

use steel_core::plugin_api::event::block::{BlockBreakEvent, BlockPlaceEvent};
use steel_utils::BlockPos;

use crate::{
    linker::{
        event::WasmEvent,
        host::plugin_sdk::event::{self},
    },
    plugin::PluginResources,
};

pub(super) const fn lower_block_pos(pos: BlockPos) -> event::BlockPos {
    event::BlockPos {
        x: pos.x(),
        y: pos.y(),
        z: pos.z(),
    }
}

impl WasmEvent for BlockBreakEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::BlockBreakEvent(event::BlockBreakEvent {
            player: resources.table.push(Arc::downgrade(self.player()))?,
            pos: lower_block_pos(self.pos()),
            state: self.state().0,
            drop_items: self.drop_items,
            cancelled: self.cancelled,
        }))
    }

    fn raise(&mut self, returned: event::Event) {
        let event::Event::BlockBreakEvent(returned) = returned else {
            return;
        };
        self.drop_items = returned.drop_items;
        self.cancelled = returned.cancelled;
    }
}

impl WasmEvent for BlockPlaceEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::BlockPlaceEvent(event::BlockPlaceEvent {
            player: resources.table.push(Arc::downgrade(self.player()))?,
            pos: lower_block_pos(self.pos()),
            state: self.state().0,
            against: lower_block_pos(self.against()),
            item: super::item::lower_item_stack(&self.item),
            cancelled: self.cancelled,
        }))
    }

    fn raise(&mut self, returned: event::Event) {
        let event::Event::BlockPlaceEvent(returned) = returned else {
            return;
        };
        super::item::raise_item_stack(&mut self.item, returned.item);
        self.cancelled = returned.cancelled;
    }
}
