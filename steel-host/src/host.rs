use std::path::PathBuf;
use std::sync::Arc;

use crate::DiscoveredPlugin;
use crate::Plugin;
use crate::PluginError;
use crate::PluginHandle;
use crate::WasmtimeConfig;
use crate::engine::WasmEngine;
use crate::linker::PluginWorld;
use crate::plugin::{PluginRuntime, PluginState};
use crate::state::HostState;

use steel_core::plugin_api::PluginApi;
use steel_utils::locks::AsyncMutex;

/// Owns the Wasmtime engine, loaded plugins, and host-side plugin services.
pub struct WasmHost {
    engine: WasmEngine,
    state: Arc<HostState>,
}

impl WasmHost {
    /// Create a host with Wasmtime's default settings and persistent compilation caching.
    pub fn new(data_folder: impl Into<PathBuf>) -> Result<Self, PluginError> {
        let data_folder = data_folder.into();
        Ok(Self {
            engine: WasmEngine::new(data_folder).map_err(PluginError::Engine)?,
            state: Arc::new(HostState::new()),
        })
    }

    /// Create a host with a custom Wasmtime configuration.
    ///
    /// The compilation cache follows the setting on `config`; use
    /// [`PluginHost::new`] to enable the default persistent cache.
    pub fn with_config(
        config: WasmtimeConfig,
        data_folder: impl Into<PathBuf>,
    ) -> Result<Self, PluginError> {
        Ok(Self {
            engine: WasmEngine::with_config(config, data_folder.into())
                .map_err(PluginError::Engine)?,
            state: Arc::new(HostState::new()),
        })
    }

    /// Compile and instantiate a discovered plugin.
    pub async fn load_plugin(
        &self,
        discovered: DiscoveredPlugin,
    ) -> Result<PluginHandle, PluginError> {
        let plugin = self.engine.compile_plugin(&discovered.path).await?;

        let wasi = self.engine.prepare_wasi(&discovered.meta.name).await?;
        let mut store = wasmtime::Store::new(
            &self.engine.engine,
            PluginState::new(self.state.clone(), wasi, discovered.meta),
        );
        let bindings = PluginWorld::instantiate_async(&mut store, &plugin, &self.engine.linker)
            .await
            .map_err(PluginError::InvalidModule)?;

        let name = store.data().meta.name.clone();
        let instance = Arc::new(Plugin {
            name,
            runtime: AsyncMutex::new(PluginRuntime { store, bindings }),
        });

        self.state.register(&instance).await?;

        Ok(instance)
    }

    /// Look up a loaded plugin by its declared name.
    #[must_use]
    pub fn plugin(&self, name: &str) -> Option<PluginHandle> {
        self.state.resolve_plugin(name)
    }

    /// Dispatch a Steel event to the plugins that registered for its topic.
    pub async fn dispatch_event(&self, event: PluginApi) {
        self.state
            .handler_registry
            .read()
            .await
            .dispatch_topic(event, &self.state)
            .await
    }
}
