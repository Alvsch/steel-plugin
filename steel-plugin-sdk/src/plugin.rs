use std::sync::OnceLock;

use crate::{
    command::CommandSet,
    event::Event,
    menu::{self, ClickOutcome, MenuClick},
    registration::{EventHandler, RpcMethod},
    sdk, warn, wit,
};

fn event_handlers() -> &'static [&'static EventHandler] {
    static HANDLERS: OnceLock<Vec<&'static EventHandler>> = OnceLock::new();
    HANDLERS.get_or_init(|| inventory::iter::<EventHandler>().collect())
}

/// Lifecycle hooks and command definitions implemented by a plugin type.
pub trait Plugin {
    fn on_enable();
    fn on_disable();

    /// Returns the command set used to register commands and dispatch handlers.
    #[must_use]
    fn command_set() -> &'static CommandSet {
        static EMPTY_COMMAND_SET: CommandSet = CommandSet::empty();
        &EMPTY_COMMAND_SET
    }
}

impl<T: Plugin> wit::Guest for T {
    fn register_commands() -> Vec<sdk::command::CommandDefinition> {
        T::command_set().definitions().to_vec()
    }

    fn command_handler(
        handler_id: u32,
        arguments: Vec<sdk::command::CommandArgument>,
        executor: Option<sdk::player::Player>,
    ) -> Result<i32, String> {
        T::command_set().dispatch(handler_id, arguments, executor)
    }

    fn on_enable() {
        for (index, handler) in event_handlers().iter().enumerate() {
            let Ok(handler_id) = u32::try_from(index) else {
                warn!("plugin has too many event handlers to assign IDs");
                break;
            };
            sdk::event::register_event(
                handler_id,
                handler.kind as u32,
                i32::from(handler.priority),
            );
        }
        menu::register_handlers();
        T::on_enable();
    }

    fn on_disable() {
        T::on_disable();
    }

    fn rpc(method_name: String, data: Vec<u8>) -> Result<Option<Vec<u8>>, sdk::rpc::RpcError> {
        for method in inventory::iter::<RpcMethod> {
            if method.name == method_name {
                return (method.function)(&data);
            }
        }
        Err(sdk::rpc::RpcError::UnknownMethod)
    }

    fn event_handler(handler_id: u32, mut event: Event) -> Event {
        if handler_id & menu::MENU_HANDLER_FLAG != 0 {
            let handler_id = handler_id & !menu::MENU_HANDLER_FLAG;
            let Event::InventoryClickEvent(click) = &mut event else {
                warn!("menu handler received a non-inventory event");
                return event;
            };
            let menu_click = MenuClick {
                player: &click.player,
                container_id: click.container_id,
                click: &click.click,
            };
            if menu::dispatch(handler_id, &menu_click) == ClickOutcome::Consume {
                click.cancelled = true;
            }
            return event;
        }

        let Ok(index) = usize::try_from(handler_id) else {
            warn!("host called for unknown handler id: {handler_id}");
            return event;
        };
        let Some(handler) = event_handlers().get(index) else {
            warn!("host called for unknown handler id: {handler_id}");
            return event;
        };
        (handler.function)(&mut event);
        event
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        LazyLock,
        atomic::{AtomicUsize, Ordering},
    };

    use steel_plugin_core::EventKind;

    use crate::command::{
        ArgumentKind, CommandContext, CommandDefinitionBuilder, CommandNodeBuilder, CommandSet,
    };

    use super::{Event, EventHandler, Plugin, event_handlers, wit};

    static FIRST_HANDLER_CALLS: AtomicUsize = AtomicUsize::new(0);
    static SECOND_HANDLER_CALLS: AtomicUsize = AtomicUsize::new(0);
    static COMMAND_SET_BUILDS: AtomicUsize = AtomicUsize::new(0);
    static TEST_COMMAND_SET: LazyLock<CommandSet> = LazyLock::new(|| {
        COMMAND_SET_BUILDS.fetch_add(1, Ordering::Relaxed);
        let command = CommandDefinitionBuilder::new(
            "test:command",
            CommandNodeBuilder::literal("test").then(
                CommandNodeBuilder::argument("value", ArgumentKind::Word).executes(command_handler),
            ),
        )
        .build()
        .expect("small command tree should fit WIT indexes");
        CommandSet::new([command]).expect("small command set should fit WIT indexes")
    });

    fn first_handler(_: &mut Event) {
        FIRST_HANDLER_CALLS.fetch_add(1, Ordering::Relaxed);
    }

    fn second_handler(_: &mut Event) {
        SECOND_HANDLER_CALLS.fetch_add(1, Ordering::Relaxed);
    }

    fn command_handler(context: &CommandContext) -> Result<i32, String> {
        if context.arguments().is_empty() && context.executor().is_none() {
            Ok(7)
        } else {
            Err("unexpected arguments".to_owned())
        }
    }

    inventory::submit! {
        EventHandler {
            kind: EventKind::PlayerJoin,
            priority: 0,
            function: first_handler,
        }
    }

    inventory::submit! {
        EventHandler {
            kind: EventKind::PlayerLeave,
            priority: 0,
            function: second_handler,
        }
    }

    struct TestPlugin;

    impl Plugin for TestPlugin {
        fn on_enable() {}

        fn on_disable() {}

        fn command_set() -> &'static CommandSet {
            &TEST_COMMAND_SET
        }
    }

    struct EmptyPlugin;

    impl Plugin for EmptyPlugin {
        fn on_enable() {}

        fn on_disable() {}
    }

    #[test]
    fn event_handler_ids_select_distinct_handlers() {
        assert_eq!(event_handlers().len(), 2);

        <TestPlugin as wit::Guest>::event_handler(0, Event::Ping);
        <TestPlugin as wit::Guest>::event_handler(1, Event::Ping);

        assert_eq!(FIRST_HANDLER_CALLS.load(Ordering::Relaxed), 1);
        assert_eq!(SECOND_HANDLER_CALLS.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn command_guest_methods_use_the_registered_command_set() {
        COMMAND_SET_BUILDS.store(0, Ordering::Relaxed);
        let definitions = <TestPlugin as wit::Guest>::register_commands();
        assert_eq!(definitions.len(), 1);
        assert_eq!(definitions[0].nodes[1].handler_id, Some(0));
        assert_eq!(
            <TestPlugin as wit::Guest>::command_handler(0, Vec::new(), None),
            Ok(7)
        );
        assert!(<TestPlugin as wit::Guest>::command_handler(1, Vec::new(), None).is_err());
        assert_eq!(COMMAND_SET_BUILDS.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn commandless_plugins_register_no_commands() {
        assert!(<EmptyPlugin as wit::Guest>::register_commands().is_empty());
    }
}
