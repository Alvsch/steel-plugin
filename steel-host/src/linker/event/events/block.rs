use std::sync::Arc;

use steel_core::plugin_api::event::block::{BlockBreakEvent, BlockPlaceEvent};
use steel_utils::BlockPos;

use crate::{
    linker::{
        data::{lower_item_stack, raise_item_stack},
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

    fn raise(
        &mut self,
        _resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::BlockBreakEvent(returned) = returned else {
            return Ok(());
        };
        self.drop_items = returned.drop_items;
        self.cancelled = returned.cancelled;
        Ok(())
    }
}

impl WasmEvent for BlockPlaceEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::BlockPlaceEvent(event::BlockPlaceEvent {
            player: resources.table.push(Arc::downgrade(self.player()))?,
            pos: lower_block_pos(self.pos()),
            state: self.state().0,
            against: lower_block_pos(self.against()),
            item: lower_item_stack(resources, &self.item)?,
            cancelled: self.cancelled,
        }))
    }

    fn raise(
        &mut self,
        resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::BlockPlaceEvent(returned) = returned else {
            return Ok(());
        };
        self.item = raise_item_stack(resources, returned.item)?;
        self.cancelled = returned.cancelled;
        Ok(())
    }
}
