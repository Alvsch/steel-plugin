use crate::{
    linker::event::{WasmEvent, dispatch_event},
    state::HostState,
};
use std::collections::HashMap;
use steel_plugin_core::EventKind;
use tracing::{error, warn};

pub(crate) type HandlerFn = u32;

struct HandlerEntry {
    pub plugin_name: String,
    pub handler_fn: HandlerFn,
    pub priority: i8,
}

pub(crate) struct HandlerRegistry {
    handlers: HashMap<EventKind, Vec<HandlerEntry>>,
}

impl Default for HandlerRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl HandlerRegistry {
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            handlers: HashMap::new(),
        }
    }

    pub(crate) fn subscribe(
        &mut self,
        kind: EventKind,
        plugin_name: String,
        handler_fn: HandlerFn,
        priority: i8,
    ) {
        let entries = self.handlers.entry(kind).or_default();
        let entry = HandlerEntry {
            plugin_name,
            handler_fn,
            priority,
        };
        let pos = entries.partition_point(|e| e.priority <= priority);
        entries.insert(pos, entry);
    }

    pub(crate) fn dispatch_topic(
        &self,
        kind: EventKind,
        event: &mut dyn WasmEvent,
        host: &HostState,
    ) {
        let handlers = self.get_handlers(kind);
        for handler in handlers {
            let Some(plugin) = host.resolve_plugin(&handler.plugin_name) else {
                // TODO: remove handler
                warn!("orphaned handler");
                continue;
            };
            if let Err(err) = dispatch_event(&plugin, event, handler.handler_fn) {
                // TODO: track contract violations
                error!("plugin contract violation during event dispatch: {err}");
            }
        }
    }

    pub(crate) fn unsubscribe_plugin(&mut self, plugin_name: &str) {
        self.handlers.retain(|_, handlers| {
            handlers.retain(|handler| handler.plugin_name != plugin_name);
            !handlers.is_empty()
        });
    }

    #[must_use]
    fn get_handlers(&self, kind: EventKind) -> &[HandlerEntry] {
        self.handlers.get(&kind).map_or_default(Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    use steel_plugin_core::EventKind;

    use super::{HandlerFn, HandlerRegistry};

    #[test]
    fn unsubscribe_removes_all_handlers_for_a_plugin() {
        let mut registry = HandlerRegistry::new();
        let kind = EventKind::PlayerJoin;
        let handler: HandlerFn = 1;

        registry.subscribe(kind, "plugin".to_owned(), handler, 0);
        assert_eq!(registry.get_handlers(kind).len(), 1);

        registry.unsubscribe_plugin("plugin");
        assert!(registry.get_handlers(kind).is_empty());
    }
}
