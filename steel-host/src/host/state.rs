use crate::linker::event::HandlerRegistry;
use crate::plugin::Plugin;
use crate::plugin::PluginHandle;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, OnceLock, Weak},
};
use steel_utils::locks::SyncRwLock;
use tracing::warn;

use crate::linker::menu::MenuSlotBinding;

struct ActiveMenu {
    // TODO: consider using Weak<Plugin>
    plugin_name: String,
    handler_id: Option<u32>,
    slots: Vec<Option<MenuSlotBinding>>,
}

pub(crate) struct HostState {
    pub(crate) handler_registry: SyncRwLock<HandlerRegistry>,
    plugins: SyncRwLock<HashMap<String, Weak<Plugin>>>,
    menus: SyncRwLock<HashMap<(uuid::Uuid, u8), ActiveMenu>>,
    data_folder: PathBuf,
    server: OnceLock<Weak<steel_core::server::Server>>,
}

impl Default for HostState {
    fn default() -> Self {
        Self::with_data_folder(PathBuf::new())
    }
}

impl HostState {
    pub(crate) fn with_data_folder(data_folder: PathBuf) -> Self {
        Self {
            handler_registry: SyncRwLock::new(HandlerRegistry::new()),
            plugins: SyncRwLock::new(HashMap::new()),
            menus: SyncRwLock::new(HashMap::new()),
            data_folder,
            server: OnceLock::new(),
        }
    }

    pub(crate) fn plugin_data_folder(&self, plugin_name: &str) -> PathBuf {
        self.data_folder.join(plugin_name)
    }

    pub(crate) fn register_menu(
        &self,
        player_id: uuid::Uuid,
        container_id: u8,
        plugin_name: String,
        handler_id: Option<u32>,
        slots: Vec<Option<MenuSlotBinding>>,
    ) {
        self.menus.write().insert(
            (player_id, container_id),
            ActiveMenu {
                plugin_name,
                handler_id,
                slots,
            },
        );
    }

    pub(crate) fn unregister_menu(&self, player_id: uuid::Uuid, container_id: u8) {
        self.menus.write().remove(&(player_id, container_id));
    }

    pub(crate) fn menu_handler(
        &self,
        player_id: uuid::Uuid,
        container_id: u8,
    ) -> Option<(PluginHandle, u32)> {
        let menus = self.menus.read();
        let menu = menus.get(&(player_id, container_id))?;
        let handler_id = menu.handler_id?;
        let plugin = self.resolve_plugin(&menu.plugin_name)?;
        Some((plugin, handler_id))
    }

    pub(crate) fn menu_slot(
        &self,
        player_id: uuid::Uuid,
        container_id: u8,
        slot: usize,
    ) -> Option<MenuSlotBinding> {
        self.menus
            .read()
            .get(&(player_id, container_id))?
            .slots
            .get(slot)?
            .clone()
    }

    pub(crate) fn has_menu(&self, player_id: uuid::Uuid, container_id: u8) -> bool {
        self.menus.read().contains_key(&(player_id, container_id))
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
        self.menus
            .write()
            .retain(|_, menu| menu.plugin_name != plugin_name);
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
