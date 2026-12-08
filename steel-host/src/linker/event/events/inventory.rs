use std::sync::Arc;

use steel_core::{
    inventory::{
        click::{Click, DragKind, MouseButton, QuickCraft, SwapTarget},
        lock::ContainerLockGuard,
        menu::FillDirection,
    },
    plugin_api::event::inventory::{InventoryClickEvent, InventoryCloseEvent, InventoryOpenEvent},
};

use crate::{
    linker::{
        MenuView, event::WasmEvent, host::plugin_sdk::event::{self},
    }, plugin::PluginResources,
};

const fn lower_mouse_button(button: MouseButton) -> event::MouseButton {
    match button {
        MouseButton::Left => event::MouseButton::Left,
        MouseButton::Right => event::MouseButton::Right,
    }
}

const fn raise_mouse_button(button: event::MouseButton) -> MouseButton {
    match button {
        event::MouseButton::Left => MouseButton::Left,
        event::MouseButton::Right => MouseButton::Right,
    }
}

const fn lower_swap_target(target: SwapTarget) -> event::SwapTarget {
    match target {
        SwapTarget::Hotbar(slot) => event::SwapTarget::Hotbar(slot),
        SwapTarget::Offhand => event::SwapTarget::Offhand,
    }
}

const fn raise_swap_target(target: event::SwapTarget) -> SwapTarget {
    match target {
        event::SwapTarget::Hotbar(slot) => SwapTarget::Hotbar(slot),
        event::SwapTarget::Offhand => SwapTarget::Offhand,
    }
}

const fn lower_drag_kind(kind: DragKind) -> event::DragKind {
    match kind {
        DragKind::Left => event::DragKind::Left,
        DragKind::Right => event::DragKind::Right,
        DragKind::Clone => event::DragKind::Clone,
    }
}

fn lower_click(click: Click) -> event::Click {
    match click {
        Click::Pickup { slot, button } => event::Click::Pickup(event::ClickPickup {
            slot: u32::try_from(slot).expect("inventory slot fits in u32"),
            button: lower_mouse_button(button),
        }),
        Click::DropCarried { button } => event::Click::DropCarried(lower_mouse_button(button)),
        Click::QuickMove { slot } => {
            event::Click::QuickMove(u32::try_from(slot).expect("inventory slot fits in u32"))
        }
        Click::Swap { slot, with } => event::Click::Swap(event::ClickSwap {
            slot: u32::try_from(slot).expect("inventory slot fits in u32"),
            target: lower_swap_target(with),
        }),
        Click::Clone { slot } => {
            event::Click::CloneSlot(u32::try_from(slot).expect("inventory slot fits in u32"))
        }
        Click::Throw { slot, whole_stack } => event::Click::Throw(event::ClickThrow {
            slot: u32::try_from(slot).expect("inventory slot fits in u32"),
            whole_stack,
        }),
        Click::PickupAll { slot, direction } => event::Click::PickupAll(event::ClickPickupAll {
            slot: u32::try_from(slot).expect("inventory slot fits in u32"),
            direction: match direction {
                FillDirection::Forward => event::FillDirection::Forward,
                FillDirection::Backward => event::FillDirection::Backward,
            },
        }),
        Click::QuickCraft(quick_craft) => event::Click::QuickCraft(match quick_craft {
            QuickCraft::Start { kind } => event::QuickCraft::Start(lower_drag_kind(kind)),
            QuickCraft::AddSlot { slot } => {
                event::QuickCraft::AddSlot(u32::try_from(slot).expect("inventory slot fits in u32"))
            }
            QuickCraft::End => event::QuickCraft::End,
        }),
    }
}

fn raise_click(click: event::Click) -> Click {
    match click {
        event::Click::Pickup(click) => Click::Pickup {
            slot: usize::try_from(click.slot).expect("inventory slot fits in usize"),
            button: raise_mouse_button(click.button),
        },
        event::Click::DropCarried(button) => Click::DropCarried {
            button: raise_mouse_button(button),
        },
        event::Click::QuickMove(slot) => Click::QuickMove {
            slot: usize::try_from(slot).expect("inventory slot fits in usize"),
        },
        event::Click::Swap(click) => Click::Swap {
            slot: usize::try_from(click.slot).expect("inventory slot fits in usize"),
            with: raise_swap_target(click.target),
        },
        event::Click::CloneSlot(slot) => Click::Clone {
            slot: usize::try_from(slot).expect("inventory slot fits in usize"),
        },
        event::Click::Throw(click) => Click::Throw {
            slot: usize::try_from(click.slot).expect("inventory slot fits in usize"),
            whole_stack: click.whole_stack,
        },
        event::Click::PickupAll(click) => Click::PickupAll {
            slot: usize::try_from(click.slot).expect("inventory slot fits in usize"),
            direction: match click.direction {
                event::FillDirection::Forward => FillDirection::Forward,
                event::FillDirection::Backward => FillDirection::Backward,
            },
        },
        event::Click::QuickCraft(quick_craft) => Click::QuickCraft(match quick_craft {
            event::QuickCraft::Start(kind) => QuickCraft::Start {
                kind: match kind {
                    event::DragKind::Left => DragKind::Left,
                    event::DragKind::Right => DragKind::Right,
                    event::DragKind::Clone => DragKind::Clone,
                },
            },
            event::QuickCraft::AddSlot(slot) => QuickCraft::AddSlot {
                slot: usize::try_from(slot).expect("inventory slot fits in usize"),
            },
            event::QuickCraft::End => QuickCraft::End,
        }),
    }
}

impl WasmEvent for InventoryClickEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::InventoryClickEvent(
            event::InventoryClickEvent {
                player: resources.table.push(Arc::downgrade(self.player()))?,
                menu: resources.table.push(MenuView {

                })?,
                click: lower_click(self.click),
                cancelled: self.cancelled,
            },
        ))
    }

    fn raise(
        &mut self,
        _resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::InventoryClickEvent(returned) = returned else {
            return Ok(());
        };
        self.click = raise_click(returned.click);
        self.cancelled = returned.cancelled;
        Ok(())
    }
}

impl WasmEvent for InventoryOpenEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::InventoryOpenEvent(
            event::InventoryOpenEvent {
                player: resources.table.push(Arc::downgrade(self.player()))?,
                container: ,
                cancelled: self.cancelled,
            },
        ))
    }

    fn raise(
        &mut self,
        _resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::InventoryOpenEvent(returned) = returned else {
            return Ok(());
        };
        self.cancelled = returned.cancelled;
        Ok(())
    }
}

impl WasmEvent for InventoryCloseEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::InventoryCloseEvent(
            event::InventoryCloseEvent {
                player: resources.table.push(Arc::downgrade(self.player()))?,
                container: self.containers,
            },
        ))
    }

    fn raise(
        &mut self,
        _resources: &mut PluginResources,
        _returned: event::Event,
    ) -> wasmtime::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{lower_click, raise_click};
    use steel_core::inventory::click::{Click, DragKind, MouseButton, QuickCraft, SwapTarget};
    use steel_core::inventory::menu::FillDirection;

    #[test]
    fn click_variants_round_trip() {
        let clicks = [
            Click::Pickup {
                slot: 2,
                button: MouseButton::Right,
            },
            Click::DropCarried {
                button: MouseButton::Left,
            },
            Click::QuickMove { slot: 3 },
            Click::Swap {
                slot: 4,
                with: SwapTarget::Hotbar(8),
            },
            Click::Swap {
                slot: 5,
                with: SwapTarget::Offhand,
            },
            Click::Clone { slot: 6 },
            Click::Throw {
                slot: 7,
                whole_stack: true,
            },
            Click::PickupAll {
                slot: 8,
                direction: FillDirection::Backward,
            },
            Click::QuickCraft(QuickCraft::Start {
                kind: DragKind::Clone,
            }),
            Click::QuickCraft(QuickCraft::AddSlot { slot: 9 }),
            Click::QuickCraft(QuickCraft::End),
        ];

        for click in clicks {
            assert_eq!(raise_click(lower_click(click)), click);
        }
    }
}
