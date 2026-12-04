mod commands;
mod resource;
mod state;

use steel_utils::locks::SyncMutex;
use wasmtime::Store;

use crate::linker::PluginWorld;
use std::sync::Arc;

use crate::plugin::commands::convert_definitions;
pub(crate) use crate::plugin::resource::PluginResources;
pub(crate) use crate::plugin::state::PluginState;
pub use crate::plugin::state::PluginStatus;

/// Shared handle to a loaded plugin.
pub type PluginHandle = Arc<Plugin>;
pub(crate) type PluginStore = Store<PluginState>;

pub struct Plugin {
    pub(crate) name: String,
    pub(crate) runtime: SyncMutex<PluginRuntime>,
}

pub(crate) struct PluginRuntime {
    pub(crate) store: PluginStore,
    pub(crate) bindings: PluginWorld,
}

impl Plugin {
    /// The plugin's declared name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The plugin's current lifecycle status.
    pub fn status(&self) -> PluginStatus {
        self.runtime.lock().store.data().status
    }

    /// Collect command declarations before constructing the server.
    pub fn register_commands(
        self: &Arc<Self>,
    ) -> Result<Vec<steel_core::command::CommandRegistration>, crate::PluginContractError> {
        let mut runtime = self.runtime.lock();
        let PluginRuntime { store, bindings } = &mut *runtime;
        let definitions = bindings
            .host_plugin_sdk_plugin_api()
            .call_register_commands(&mut *store)
            .map_err(crate::PluginContractError::from)?;
        drop(runtime);
        convert_definitions(self, definitions).map_err(crate::PluginContractError::Other)
    }

    /// Invoke the plugin's enable hook and mark it enabled.
    pub fn enable(&self) -> Result<(), crate::error::PluginContractError> {
        let mut runtime = self.runtime.lock();
        let PluginRuntime { store, bindings } = &mut *runtime;
        bindings
            .host_plugin_sdk_plugin_api()
            .call_on_enable(&mut *store)?;

        store.data_mut().status = PluginStatus::Enabled;
        Ok(())
    }

    /// Invoke the plugin's disable hook and unregister it from the host.
    pub fn disable(&self) -> Result<(), crate::error::PluginContractError> {
        let mut runtime = self.runtime.lock();
        let PluginRuntime { store, bindings } = &mut *runtime;
        bindings
            .host_plugin_sdk_plugin_api()
            .call_on_disable(&mut *store)?;

        let (host, name) = {
            let data = store.data_mut();
            data.status = PluginStatus::Disabled;
            (data.host_state(), data.meta.name.clone())
        };
        drop(runtime);
        if let Some(host) = host {
            host.unregister_plugin(&name);
        }
        Ok(())
    }
}
