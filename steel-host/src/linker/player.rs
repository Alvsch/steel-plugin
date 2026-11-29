use steel_core::entity::LivingEntity;
use wasmtime::component::Resource;

use crate::{linker::host::plugin_sdk::player, plugin::PluginState};

impl player::Host for PluginState {}

impl player::HostPlayer for PluginState {
    fn get_health(&mut self, res: Resource<player::Player>) -> f32 {
        let player = self
            .resources
            .table
            .get(&res)
            .expect("failed to access resource");
        player.get_health()
    }

    fn drop(&mut self, res: Resource<player::Player>) -> wasmtime::Result<()> {
        if res.owned() {
            self.resources.table.delete(res)?;
        }
        Ok(())
    }
}
