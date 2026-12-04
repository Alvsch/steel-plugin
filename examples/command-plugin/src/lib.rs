use std::sync::LazyLock;

use steel_plugin_sdk::{
    Plugin,
    command::{
        ArgumentKind, ArgumentValue, CommandArgument, CommandDefinitionBuilder, CommandNodeBuilder,
        CommandSet,
    },
    info,
};

pub struct CommandPlugin;

fn greet(arguments: Vec<CommandArgument>) -> Result<i32, String> {
    let Some(CommandArgument {
        value: ArgumentValue::Text(name),
        ..
    }) = arguments.first()
    else {
        return Err("missing name argument".to_owned());
    };
    info!("hello, {name}!");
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
                    .then(CommandNodeBuilder::argument("name", ArgumentKind::Word).handler(greet)),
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
