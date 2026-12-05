use steel_plugin_core::EventKind;

use crate::event::Event;

#[doc(hidden)]
pub struct EventHandler {
    pub kind: EventKind,
    pub priority: i8,
    pub function: fn(&mut Event),
}

inventory::collect!(EventHandler);

#[doc(hidden)]
pub struct MenuClickHandler {
    pub function: for<'a> fn(&crate::menu::MenuClick<'a>) -> crate::menu::ClickOutcome,
}

inventory::collect!(MenuClickHandler);

pub type RpcFunction = fn(&[u8]) -> Result<Option<Vec<u8>>, crate::sdk::rpc::RpcError>;

#[doc(hidden)]
pub struct RpcMethod {
    pub name: &'static str,
    pub function: RpcFunction,
}

inventory::collect!(RpcMethod);
