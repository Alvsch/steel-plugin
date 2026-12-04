use steel_plugin_sdk::{
    Plugin,
    command::{
        ArgumentKind, ArgumentValue, CommandArgument, CommandDefinition, CommandDefinitionBuilder,
        CommandNodeBuilder,
    },
    info,
};

pub struct CommandPlugin;

impl Plugin for CommandPlugin {
    fn register_commands() -> Vec<CommandDefinition> {
        let command = CommandDefinitionBuilder::new(
            "example:greet",
            CommandNodeBuilder::literal("greet")
                .then(CommandNodeBuilder::argument("name", ArgumentKind::Word).handler(0)),
        )
        .alias("hello")
        .default_access()
        .build()
        .expect("example command tree should fit WIT indexes");
        vec![command]
    }

    fn command_handler(handler_id: u32, arguments: Vec<CommandArgument>) -> Result<i32, String> {
        if handler_id != 0 {
            return Err(format!("unknown command handler: {handler_id}"));
        }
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

    fn on_enable() {
        info!("command plugin enabled");
    }

    fn on_disable() {
        info!("command plugin disabled");
    }
}

steel_plugin_sdk::plugin_export!(CommandPlugin);
