use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Weak},
};

use steel_plugin_core::PluginMeta;
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

use crate::linker::menu::{MenuContainer, PluginContainer};
use crate::{host::HostState, plugin::resource::PluginResources};
use steel_utils::locks::SyncMutex;

/// Lifecycle state of a loaded plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginStatus {
    /// The plugin's enable hook has completed.
    Enabled,
    /// The plugin is loaded but not enabled, or has been disabled.
    Disabled,
}

pub(crate) struct PluginState {
    pub(crate) wasi: WasiCtx,
    pub(crate) resources: PluginResources,
    pub(crate) host: Weak<HostState>,
    pub(crate) meta: PluginMeta,
    pub(crate) status: PluginStatus,
    pub(crate) registered_menu_handlers: HashSet<u32>,
    pub(crate) persistent_containers: HashMap<String, Weak<SyncMutex<PluginContainer>>>,
}

impl PluginState {
    pub(crate) fn new(host: Weak<HostState>, wasi: WasiCtx, meta: PluginMeta) -> Self {
        Self {
            wasi,
            resources: PluginResources::new(),
            host,
            meta,
            status: PluginStatus::Disabled,
            registered_menu_handlers: HashSet::new(),
            persistent_containers: HashMap::new(),
        }
    }

    pub(crate) fn persistent_container(&mut self, key: &str) -> Option<MenuContainer> {
        self.persistent_containers.get(key).and_then(Weak::upgrade)
    }

    pub(crate) fn remember_persistent_container(&mut self, key: String, container: &MenuContainer) {
        self.persistent_containers
            .insert(key, Arc::downgrade(container));
    }

    pub(crate) fn declares_dependency(&self, plugin_name: &str) -> bool {
        self.meta
            .depends
            .iter()
            .any(|dependency| dependency == plugin_name)
    }

    pub(crate) fn host_state(&self) -> Option<Arc<HostState>> {
        self.host.upgrade()
    }
}

impl WasiView for PluginState {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.resources.table,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use semver::Version;
    use steel_plugin_core::{PluginMeta, STEEL_API_VERSION};
    use wasmtime_wasi::WasiCtxBuilder;

    use crate::host::HostState;

    use super::PluginState;

    #[test]
    fn rpc_access_requires_a_direct_dependency() {
        let host = Arc::new(HostState::default());
        let state = PluginState::new(
            Arc::downgrade(&host),
            WasiCtxBuilder::new().build(),
            PluginMeta {
                api_version: STEEL_API_VERSION.clone(),
                name: "consumer".to_owned(),
                description: String::new(),
                version: Version::new(0, 1, 0),
                authors: Vec::new(),
                depends: vec!["provider".to_owned()],
            },
        );

        assert!(state.declares_dependency("provider"));
        assert!(!state.declares_dependency("transitive-provider"));
        assert!(!state.declares_dependency("unlisted"));
    }
}
