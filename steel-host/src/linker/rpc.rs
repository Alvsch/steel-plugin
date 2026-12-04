use wasmtime::component::Resource;
use wasmtime_wasi::ResourceTableError;

use crate::{
    linker::host::plugin_sdk::rpc::{self, HostMethod},
    plugin::{PluginHandle, PluginResources, PluginRuntime, PluginState},
};

struct MethodResource {
    plugin: PluginHandle,
    name: String,
}

impl PluginResources {
    fn push_method(
        &mut self,
        plugin: PluginHandle,
        method_name: String,
    ) -> Result<Resource<rpc::Method>, ResourceTableError> {
        let resource = self.table.push(MethodResource {
            plugin,
            name: method_name,
        })?;
        Ok(Resource::new_own(resource.rep()))
    }

    fn get_method(
        &mut self,
        key: Resource<rpc::Method>,
    ) -> Result<&MethodResource, ResourceTableError> {
        let resource = self
            .table
            .get::<MethodResource>(&Resource::new_borrow(key.rep()))?;
        Ok(resource)
    }

    fn delete_method(
        &mut self,
        resource: Resource<rpc::Method>,
    ) -> Result<MethodResource, ResourceTableError> {
        debug_assert!(resource.owned());
        let resource = self
            .table
            .delete::<MethodResource>(Resource::new_own(resource.rep()))?;
        Ok(resource)
    }
}

impl rpc::Host for PluginState {
    fn resolve_method(
        &mut self,
        plugin_name: String,
        method_name: String,
    ) -> Option<Resource<rpc::Method>> {
        if !self.declares_dependency(&plugin_name) {
            tracing::warn!(
                caller = %self.meta.name,
                dependency = %plugin_name,
                method = %method_name,
                "denied RPC resolution for undeclared plugin dependency"
            );
            return None;
        }

        let Some(host) = self.host_state() else {
            tracing::warn!(caller = %self.meta.name, "plugin host was dropped before RPC resolution");
            return None;
        };
        let plugin = host.resolve_plugin(&plugin_name)?;
        let method = self
            .resources
            .push_method(plugin.clone(), method_name)
            .expect("failed to push resource");
        Some(method)
    }
}
impl HostMethod for PluginState {
    fn dispatch(
        &mut self,
        resource: Resource<rpc::Method>,
        data: Vec<u8>,
    ) -> Result<Option<Vec<u8>>, rpc::RpcError> {
        let method = self
            .resources
            .get_method(resource)
            .expect("unknown resource");

        let mut runtime = method.plugin.runtime.lock();
        let PluginRuntime { store, bindings } = &mut *runtime;
        bindings
            .host_plugin_sdk_plugin_api()
            .call_rpc(store, &method.name, &data)
            .expect("failed to run rpc")
    }

    fn drop(&mut self, resource: Resource<rpc::Method>) -> wasmtime::Result<()> {
        if resource.owned() {
            self.resources.delete_method(resource)?;
        }
        Ok(())
    }
}
