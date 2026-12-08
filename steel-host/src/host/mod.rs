mod state;

use std::any::Any;
use std::path::PathBuf;
use std::sync::Arc;

use crate::DiscoveredPlugin;
use crate::Plugin;
use crate::PluginError;
use crate::PluginHandle;
use crate::WasmtimeConfig;
use crate::engine::WasmEngine;
use crate::linker::{PluginWorld, event::as_wasm_event};
use crate::plugin::{PluginRuntime, PluginState};

use steel_core::plugin_api::PluginHost;
use steel_core::plugin_api::event::inventory::InventoryClickEvent;
use steel_plugin_core::EventKind;
use steel_utils::locks::SyncMutex;

const MENU_HANDLER_FLAG: u32 = 1 << 31;

pub(crate) use state::HostState;

/// Error returned when attempting to bind a second server to a plugin host.
#[derive(Debug, thiserror::Error)]
#[error("a server is already bound to this plugin host")]
pub struct ServerAlreadyBound;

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
            engine: WasmEngine::new(data_folder.clone()).map_err(PluginError::Engine)?,
            state: Arc::new(HostState::with_data_folder(data_folder)),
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
        let data_folder = data_folder.into();
        Ok(Self {
            engine: WasmEngine::with_config(config, data_folder.clone())
                .map_err(PluginError::Engine)?,
            state: Arc::new(HostState::with_data_folder(data_folder)),
        })
    }

    /// Associates this plugin host with a server for the `get-server` WIT function.
    ///
    /// The host keeps a weak reference; the caller remains responsible for the server lifetime.
    /// Returns an error if a server has already been bound.
    pub fn set_server(
        &self,
        server: &Arc<steel_core::server::Server>,
    ) -> Result<(), ServerAlreadyBound> {
        self.state
            .set_server(server)
            .map_err(|_| ServerAlreadyBound)
    }

    /// Compile and instantiate a discovered plugin.
    pub fn load_plugin(&self, discovered: DiscoveredPlugin) -> Result<PluginHandle, PluginError> {
        let plugin = self.engine.compile_plugin(&discovered.path)?;

        let wasi = self.engine.prepare_wasi(&discovered.meta.name)?;
        let mut store = wasmtime::Store::new(
            &self.engine.engine,
            PluginState::new(Arc::downgrade(&self.state), wasi, discovered.meta),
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

    fn dispatch_menu_click(&self, event: &mut InventoryClickEvent) {
        // let player_id = event.player().gameprofile.id();

        // let mut runtime = plugin.runtime.lock();
        // let PluginRuntime { store, bindings } = &mut *runtime;
        // let lowered = match event.lower(&mut store.data_mut().resources) {
        //     Ok(event) => event,
        //     Err(error) => {
        //         tracing::error!(plugin = %plugin.name, %error, "could not lower menu click event");
        //         return;
        //     }
        // };

        // match bindings.host_plugin_sdk_plugin_api().call_event_handler(
        //     &mut *store,
        //     MENU_HANDLER_FLAG | handler_id,
        //     &lowered,
        // ) {
        //     Ok(returned) => {
        //         if let Err(error) = event.raise(&mut store.data_mut().resources, returned) {
        //             tracing::error!(plugin = %plugin.name, %error, "event raising failed");
        //         }
        //     }
        //     Err(error) => {
        //         tracing::error!(plugin = %plugin.name, %error, "plugin menu handler failed");
        //     }
        // }
    }
}

impl PluginHost for WasmHost {
    fn subscribed(&self, _kind: EventKind) -> bool {
        true
    }

    fn dispatch_event(&self, kind: EventKind, event: &mut (dyn Any + Send)) {
        let ev = as_wasm_event(kind, &mut *event).expect("event type does not match its kind");
        self.state
            .handler_registry
            .read()
            .dispatch_topic(kind, ev, &self.state);
        if kind == EventKind::InventoryClick
            && let Some(click_event) = event.downcast_mut::<InventoryClickEvent>()
        {
            self.dispatch_menu_click(click_event);
        }
    }
}
