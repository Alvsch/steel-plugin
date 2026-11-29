use std::any::Any;
use std::path::PathBuf;
use std::sync::Arc;

use crate::DiscoveredPlugin;
use crate::Plugin;
use crate::PluginError;
use crate::PluginHandle;
use crate::WasmtimeConfig;
use crate::engine::WasmEngine;
use crate::linker::PluginWorld;
use crate::linker::event::WasmEvent;
use crate::plugin::{PluginRuntime, PluginState};
use crate::state::HostState;

use steel_core::plugin_api::PluginHost;
use steel_plugin_core::EventKind;
use steel_utils::locks::SyncMutex;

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
    pub fn load_plugin(&self, discovered: DiscoveredPlugin) -> Result<PluginHandle, PluginError> {
        let plugin = self.engine.compile_plugin(&discovered.path)?;

        let wasi = self.engine.prepare_wasi(&discovered.meta.name)?;
        let mut store = wasmtime::Store::new(
            &self.engine.engine,
            PluginState::new(self.state.clone(), wasi, discovered.meta),
        );
        let bindings = PluginWorld::instantiate(&mut store, &plugin, &self.engine.linker)
            .map_err(PluginError::InvalidModule)?;

        let name = store.data().meta.name.clone();
        let instance = Arc::new(Plugin {
            name,
            runtime: SyncMutex::new(PluginRuntime { store, bindings }),
        });

        self.state.register(&instance);

        Ok(instance)
    }

    /// Look up a loaded plugin by its declared name.
    #[must_use]
    pub fn plugin(&self, name: &str) -> Option<PluginHandle> {
        self.state.resolve_plugin(name)
    }
}

impl PluginHost for WasmHost {
    fn subscribed(&self, _kind: EventKind) -> bool {
        true
    }

    fn dispatch_event(
        &self,
        kind: EventKind,
        mut event: Box<dyn Any + Send>,
    ) -> Box<dyn Any + Send> {
        {
            let event = event
                .downcast_mut::<&mut dyn WasmEvent>()
                .expect("should be value");
            self.state
                .handler_registry
                .read()
                .dispatch_topic(kind, *event, &self.state);
        }
        event
    }
}
