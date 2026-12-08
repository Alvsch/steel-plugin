use crate::{
    linker::host::plugin_sdk::{self, item},
    plugin::PluginResources,
};
use std::str::FromStr;
use steel_core::inventory::prelude::ItemStack as RegistryItemStack;
use steel_registry::{REGISTRY, RegistryExt};
use steel_utils::Identifier;

pub const fn raise_uuid(uuid: plugin_sdk::data::Uuid) -> uuid::Uuid {
    uuid::Uuid::from_u64_pair(uuid.hi, uuid.lo)
}

pub const fn lower_uuid(uuid: uuid::Uuid) -> plugin_sdk::data::Uuid {
    let (hi, lo) = uuid.as_u64_pair();
    plugin_sdk::data::Uuid { hi, lo }
}

pub fn lower_item_stack(
    resources: &mut PluginResources,
    stack: &RegistryItemStack,
) -> wasmtime::Result<item::ItemStack> {
    Ok(item::ItemStack {
        item: stack.item().key.to_string(),
        count: stack.count(),
        patch: resources.table.push(stack.patch().clone())?,
    })
}

pub fn raise_item_stack(
    resources: &mut PluginResources,
    stack: item::ItemStack,
) -> wasmtime::Result<RegistryItemStack> {
    if stack.count <= 0 {
        return Err(wasmtime::Error::msg("item count must be positive"));
    }

    let item = Identifier::from_str(&stack.item).map_err(wasmtime::Error::msg)?;
    let Some(item) = REGISTRY.items.by_key(&item) else {
        return Err(wasmtime::Error::msg(format!(
            "unknown item identifier: {item}"
        )));
    };

    let patch = resources.table.delete(stack.patch).expect("corrupt patch");

    Ok(RegistryItemStack::with_count_and_patch(
        item,
        stack.count,
        patch,
    ))
}
