//! Direct menu click handler registration.

use std::sync::OnceLock;

use crate::{registration::MenuClickHandler, sdk};

pub use crate::sdk::menu::{ClickOutcome, MenuHandler};

/// Context for a click in a menu with an attached handler.
pub struct MenuClick<'a> {
    /// The player who clicked.
    pub player: &'a sdk::player::Player,
    /// The active menu's container ID.
    pub container_id: u8,
    /// The click performed by the player.
    pub click: &'a sdk::event::Click,
}

fn handlers() -> &'static [&'static MenuClickHandler] {
    static HANDLERS: OnceLock<Vec<&'static MenuClickHandler>> = OnceLock::new();
    HANDLERS.get_or_init(|| inventory::iter::<MenuClickHandler>().collect())
}

/// Finds the registered handler's component-local ID.
///
/// The function must be annotated with [`menu_handler`](crate::menu_handler).
pub fn handler(
    callback: for<'a> fn(&MenuClick<'a>) -> ClickOutcome,
) -> Result<MenuHandler, String> {
    let Some(index) = handlers()
        .iter()
        .position(|registered| std::ptr::fn_addr_eq(registered.function, callback))
    else {
        return Err("menu callback is not registered with #[menu_handler]".to_owned());
    };
    let id = u32::try_from(index).map_err(|_| "too many menu handlers".to_owned())?;
    if id & MENU_HANDLER_FLAG != 0 {
        return Err("too many menu handlers".to_owned());
    }
    crate::sdk::menu::new_menu_handler(id)
}

pub(crate) fn register_handlers() {
    for (index, _) in handlers().iter().enumerate() {
        let Ok(handler_id) = u32::try_from(index) else {
            crate::warn!("plugin has too many menu handlers to assign IDs");
            break;
        };
        if handler_id & MENU_HANDLER_FLAG != 0 {
            crate::warn!("plugin has too many menu handlers to assign IDs");
            break;
        }
        crate::sdk::menu::register_menu_handler(handler_id);
    }
}

pub(crate) const MENU_HANDLER_FLAG: u32 = 1 << 31;

pub(crate) fn dispatch(handler_id: u32, event: &MenuClick<'_>) -> ClickOutcome {
    let Ok(index) = usize::try_from(handler_id) else {
        crate::warn!("host called for unknown menu handler id: {handler_id}");
        return ClickOutcome::Fallthrough;
    };
    let Some(handler) = handlers().get(index) else {
        crate::warn!("host called for unknown menu handler id: {handler_id}");
        return ClickOutcome::Fallthrough;
    };
    (handler.function)(event)
}
