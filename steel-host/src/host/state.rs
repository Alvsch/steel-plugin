use crate::linker::event::HandlerRegistry;
use crate::plugin::Plugin;
use crate::plugin::PluginHandle;
use std::{
    collections::HashMap,
    sync::{Arc, OnceLock, Weak},
};
use steel_utils::locks::SyncRwLock;
use tracing::warn;

pub(crate) struct HostState {
    pub(crate) handler_registry: SyncRwLock<HandlerRegistry>,
    plugins: SyncRwLock<HashMap<String, Weak<Plugin>>>,
    server: OnceLock<Weak<steel_core::server::Server>>,
}

impl Default for HostState {
    fn default() -> Self {
        Self::new()
    }
}

impl HostState {
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            handler_registry: SyncRwLock::new(HandlerRegistry::new()),
            plugins: SyncRwLock::new(HashMap::new()),
            server: OnceLock::new(),
        }
    }

    pub(crate) fn set_server(
        &self,
        server: &Arc<steel_core::server::Server>,
    ) -> Result<(), Weak<steel_core::server::Server>> {
        self.server.set(Arc::downgrade(server))
    }

    #[must_use]
    pub(crate) fn server(&self) -> Option<Weak<steel_core::server::Server>> {
        self.server.get().cloned()
    }

    #[must_use]
    pub(crate) fn resolve_plugin(&self, plugin_name: &str) -> Option<PluginHandle> {
        self.plugins.read().get(plugin_name).and_then(Weak::upgrade)
    }

    pub(crate) fn unregister_plugin(&self, plugin_name: &str) {
        if self.plugins.write().remove(plugin_name).is_none() {
            warn!("attempted to unregister plugin '{plugin_name}' but it was not registered");
            return;
        }

        self.handler_registry
            .write()
            .unsubscribe_plugin(plugin_name);
    }

    pub(crate) fn register(&self, plugin: &PluginHandle) {
        let runtime = plugin.runtime.lock();
        let store = &runtime.store;
        let data = store.data();

        self.plugins
            .write()
            .insert(data.meta.name.clone(), Arc::downgrade(plugin));
    }
}
