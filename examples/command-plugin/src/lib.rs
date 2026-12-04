use std::sync::LazyLock;

use steel_plugin_sdk::{
    Plugin,
    command::{
        ArgumentKind, CommandContext, CommandDefinitionBuilder, CommandNodeBuilder, CommandSet,
    },
    info,
    sdk::text_component::TextComponent,
};

pub struct CommandPlugin;

fn greet(context: &CommandContext) -> Result<i32, String> {
    let name = context.string("name")?;
    if let Some(executor) = context.executor() {
        executor.send_message(TextComponent::plain(&format!("hello, {name}!")));
    } else {
        info!("hello, {name}!");
    }
    Ok(1)
}

impl Plugin for CommandPlugin {
    fn on_enable() {
        info!("command plugin enabled");
    }

    fn on_disable() {
        info!("command plugin disabled");
    }

    fn command_set() -> &'static CommandSet {
        static COMMAND_SET: LazyLock<CommandSet> = LazyLock::new(|| {
            let command = CommandDefinitionBuilder::new(
                "example:greet",
                CommandNodeBuilder::literal("greet")
                    .then(CommandNodeBuilder::argument("name", ArgumentKind::Word).executes(greet)),
            )
            .alias("hello")
            .default_access()
            .build()
            .expect("example command tree should fit WIT indexes");
            CommandSet::new([command]).expect("example command set should fit WIT indexes")
        });
        &COMMAND_SET
    }
}

steel_plugin_sdk::plugin_export!(CommandPlugin);
