use crate::linker::host::plugin_sdk;
use std::str::FromStr;
use steel_core::inventory::prelude::ItemStack;
use steel_utils::Identifier;

pub const fn raise_uuid(uuid: plugin_sdk::data::Uuid) -> uuid::Uuid {
    uuid::Uuid::from_u64_pair(uuid.hi, uuid.lo)
}

pub const fn lower_uuid(uuid: uuid::Uuid) -> plugin_sdk::data::Uuid {
    let (hi, lo) = uuid.as_u64_pair();
    plugin_sdk::data::Uuid { hi, lo }
}

pub fn lower_item_stack(stack: &ItemStack) -> Option<plugin_sdk::data::ItemStack> {
    // TODO: include component data
    (!stack.is_empty()).then(|| plugin_sdk::data::ItemStack {
        item: stack.item().key.to_string(),
        count: stack.count(),
    })
}

pub fn raise_item_stack(stack: Option<plugin_sdk::data::ItemStack>) -> Result<ItemStack, String> {
    // TODO: include component data
    let Some(stack) = stack else {
        return Ok(ItemStack::empty());
    };
    if stack.count <= 0 {
        return Err("item count must be positive".to_owned());
    }

    let item = Identifier::from_str(&stack.item).map_err(ToString::to_string)?;
    let mut result = ItemStack::empty();
    result.set_item(&item);
    result.set_count(stack.count);
    if result.item().key != item {
        return Err(format!("unknown item identifier: {item}"));
    }
    Ok(result)
}
