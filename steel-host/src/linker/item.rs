use steel_registry::data_components::DataComponentPatch;
use wasmtime::component::Resource;

use crate::{linker::host::plugin_sdk::item, plugin::PluginState};

impl item::Host for PluginState {}
impl item::HostDataComponentPatch for PluginState {
    fn new(&mut self) -> wasmtime::Result<Resource<DataComponentPatch>> {
        let patch = self.resources.table.push(DataComponentPatch::new())?;
        Ok(patch)
    }

    fn drop(&mut self, rep: Resource<DataComponentPatch>) -> wasmtime::Result<()> {
        if rep.owned() {
            self.resources.table.delete(rep)?;
        }
        Ok(())
    }
}
