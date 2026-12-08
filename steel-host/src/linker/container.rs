use steel_core::inventory::{
    container::Container,
    lock::{ContainerLockGuard, ContainerRef},
};
use steel_registry::item_stack::ItemStack as RegistryItemStack;
use wasmtime::component::Resource;

use crate::{
    linker::{
        data::{lower_item_stack, raise_item_stack},
        host::plugin_sdk::{container, item},
    },
    plugin::PluginState,
};

fn check_slot(container: &dyn Container, slot: u32) -> wasmtime::Result<usize> {
    let size = container.get_container_size();
    let slot = slot as usize;
    if slot < size {
        Ok(slot)
    } else {
        Err(wasmtime::Error::msg(format!(
            "slot {slot} out of range for container of size {size}"
        )))
    }
}

pub fn with_container<R>(
    container_ref: &ContainerRef,
    f: impl FnOnce(&mut dyn Container) -> R,
) -> wasmtime::Result<R> {
    let mut guard = ContainerLockGuard::lock_all(&[container_ref])
        .map_err(|error| wasmtime::Error::msg(error.to_string()))?;
    let container = guard.get_mut(container_ref.container_id()).ok_or_else(|| {
        wasmtime::Error::msg(format!(
            "container {:?} missing from lock guard",
            container_ref.container_id()
        ))
    })?;
    Ok(f(container))
}

impl PluginState {
    /// Locks the container behind `this` and runs `f` on it.
    fn with_container<R>(
        &mut self,
        this: &Resource<container::Container>,
        f: impl FnOnce(&mut dyn Container) -> R,
    ) -> wasmtime::Result<R> {
        let container_ref = self.resources.table.get(this)?;
        with_container(container_ref, f)
    }
}

impl container::HostContainer for PluginState {
    fn new(
        &mut self,
        _size: u32,
        _storage_key: Option<String>,
    ) -> wasmtime::Result<Result<Resource<container::Container>, String>> {
        todo!()
    }

    fn get_container_size(
        &mut self,
        this: Resource<container::Container>,
    ) -> wasmtime::Result<u32> {
        self.with_container(&this, |c| c.get_container_size() as u32)
    }

    fn is_empty(&mut self, this: Resource<container::Container>) -> wasmtime::Result<bool> {
        self.with_container(&this, |c| c.is_empty())
    }

    fn get_item(
        &mut self,
        this: Resource<container::Container>,
        slot: u32,
    ) -> wasmtime::Result<item::ItemStack> {
        let item = self.with_container(&this, |c| -> wasmtime::Result<RegistryItemStack> {
            let slot = check_slot(c, slot)?;
            Ok(c.get_item(slot).clone())
        })??;
        lower_item_stack(&mut self.resources, &item)
    }

    fn contains_stack(
        &mut self,
        this: Resource<container::Container>,
        search_stack: container::ItemStack,
    ) -> wasmtime::Result<bool> {
        let stack = raise_item_stack(&mut self.resources, search_stack)?;
        self.with_container(&this, |c| c.contains_stack(&stack))
    }

    fn set_item(
        &mut self,
        this: Resource<container::Container>,
        slot: u32,
        item: container::ItemStack,
    ) -> wasmtime::Result<()> {
        let stack = raise_item_stack(&mut self.resources, item)?;
        self.with_container(&this, |c| -> wasmtime::Result<()> {
            let slot = check_slot(c, slot)?;
            c.set_item(slot, stack);
            Ok(())
        })?
        .map_err(wasmtime::Error::msg)
    }

    fn remove_item(
        &mut self,
        this: Resource<container::Container>,
        slot: u32,
        count: u32,
    ) -> wasmtime::Result<container::ItemStack> {
        let removed =
            self.with_container(&this, |c| -> wasmtime::Result<RegistryItemStack> {
                let slot = check_slot(c, slot)?;
                let count =
                    i32::try_from(count).map_err(|_| wasmtime::Error::msg("count is too large"))?;
                Ok(c.remove_item(slot, count))
            })??;
        lower_item_stack(&mut self.resources, &removed)
    }

    fn remove_item_no_update(
        &mut self,
        this: Resource<container::Container>,
        slot: u32,
    ) -> wasmtime::Result<container::ItemStack> {
        let removed =
            self.with_container(&this, |c| -> wasmtime::Result<RegistryItemStack> {
                let slot = check_slot(c, slot)?;
                Ok(c.remove_item_no_update(slot))
            })??;
        lower_item_stack(&mut self.resources, &removed)
    }

    fn get_max_stack_size(
        &mut self,
        this: Resource<container::Container>,
    ) -> wasmtime::Result<i32> {
        self.with_container(&this, |c| c.get_max_stack_size())
    }

    fn get_max_stack_for_item(
        &mut self,
        this: Resource<container::Container>,
        stack: container::ItemStack,
    ) -> wasmtime::Result<i32> {
        let stack = raise_item_stack(&mut self.resources, stack)?;
        self.with_container(&this, |c| {
            Container::get_max_stack_size_for_item(&*c, &stack)
        })
    }

    /// Returns the remainder that did not fit, or `None` if everything was added.
    fn add(
        &mut self,
        this: Resource<container::Container>,
        stack: container::ItemStack,
    ) -> wasmtime::Result<Option<container::ItemStack>> {
        let mut remaining = raise_item_stack(&mut self.resources, stack)?;
        let remains = self.with_container(&this, |c| !c.add(&mut remaining))?;
        Ok(if remains {
            Some(lower_item_stack(&mut self.resources, &remaining)?)
        } else {
            None
        })
    }

    fn drop(&mut self, container: Resource<container::Container>) -> wasmtime::Result<()> {
        if container.owned() {
            self.resources.table.delete(container)?;
        }
        Ok(())
    }
}
