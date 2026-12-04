use std::sync::Arc;

use crate::sdk::command::{ArgumentValue, CommandArgument, CommandDefinition};

use super::builder::RegisteredCommand;

/// Shared executor callback used by command handlers.
pub type CommandHandler =
    Arc<dyn Fn(&CommandContext) -> Result<i32, String> + Send + Sync + 'static>;

/// Execution data available to a plugin command handler.
pub struct CommandContext {
    arguments: Vec<CommandArgument>,
    executor: Option<crate::sdk::player::Player>,
}

impl CommandContext {
    pub(crate) const fn new(
        arguments: Vec<CommandArgument>,
        executor: Option<crate::sdk::player::Player>,
    ) -> Self {
        Self {
            arguments,
            executor,
        }
    }

    /// Returns the parsed command arguments in declaration order.
    #[must_use]
    pub fn arguments(&self) -> &[CommandArgument] {
        &self.arguments
    }

    /// Returns a parsed boolean argument.
    pub fn boolean(&self, name: &str) -> Result<bool, String> {
        match self.argument_value(name)? {
            ArgumentValue::Boolean(value) => Ok(*value),
            _ => Err(invalid_argument_type(name)),
        }
    }

    /// Returns a parsed 32-bit integer argument.
    pub fn integer(&self, name: &str) -> Result<i32, String> {
        match self.argument_value(name)? {
            ArgumentValue::Integer(value) => Ok(*value),
            _ => Err(invalid_argument_type(name)),
        }
    }

    /// Returns a parsed 64-bit integer argument.
    pub fn long(&self, name: &str) -> Result<i64, String> {
        match self.argument_value(name)? {
            ArgumentValue::Long(value) => Ok(*value),
            _ => Err(invalid_argument_type(name)),
        }
    }

    /// Returns a parsed 32-bit floating-point argument.
    pub fn float(&self, name: &str) -> Result<f32, String> {
        match self.argument_value(name)? {
            ArgumentValue::Float(value) => Ok(*value),
            _ => Err(invalid_argument_type(name)),
        }
    }

    /// Returns a parsed 64-bit floating-point argument.
    pub fn double(&self, name: &str) -> Result<f64, String> {
        match self.argument_value(name)? {
            ArgumentValue::Double(value) => Ok(*value),
            _ => Err(invalid_argument_type(name)),
        }
    }

    /// Returns a parsed word, phrase, or greedy string argument.
    pub fn string(&self, name: &str) -> Result<&str, String> {
        match self.argument_value(name)? {
            ArgumentValue::Text(value) => Ok(value),
            _ => Err(invalid_argument_type(name)),
        }
    }

    /// Returns the player who executed the command, or `None` for non-player sources.
    #[must_use]
    pub const fn executor(&self) -> Option<&crate::sdk::player::Player> {
        self.executor.as_ref()
    }

    /// Returns the source which invoked the command.
    #[must_use]
    pub const fn source(&self) -> CommandSource<'_> {
        CommandSource {
            executor: self.executor.as_ref(),
        }
    }

    fn argument_value(&self, name: &str) -> Result<&ArgumentValue, String> {
        self.arguments
            .iter()
            .find(|argument| argument.name == name)
            .map(|argument| &argument.value)
            .ok_or_else(|| format!("parsed value for {name} is missing from the command context"))
    }
}

fn invalid_argument_type(name: &str) -> String {
    format!("parsed value for {name} does not match the expected type")
}

/// The plugin-visible command source.
#[derive(Clone, Copy)]
pub struct CommandSource<'source> {
    executor: Option<&'source crate::sdk::player::Player>,
}

impl<'source> CommandSource<'source> {
    /// Returns the player who invoked the command, or `None` for non-player sources.
    #[must_use]
    pub const fn player(self) -> Option<&'source crate::sdk::player::Player> {
        self.executor
    }
}

/// A collection of command definitions and their associated handlers.
pub struct CommandSet {
    definitions: Vec<CommandDefinition>,
    handlers: Vec<CommandHandler>,
}

impl CommandSet {
    /// Combines built command definitions and assigns their handler IDs.
    ///
    /// Handler IDs are stable in definition and node order.
    pub fn new(
        commands: impl IntoIterator<Item = RegisteredCommand>,
    ) -> Result<Self, CommandSetBuildError> {
        let mut definitions = Vec::new();
        let mut handlers = Vec::new();

        for mut command in commands {
            for node in &mut command.definition.nodes {
                if let Some(local_id) = node.handler_id {
                    let local_index = usize::try_from(local_id)
                        .map_err(|_| CommandSetBuildError::InvalidHandlerId)?;
                    let handler = command
                        .handlers
                        .get(local_index)
                        .cloned()
                        .ok_or(CommandSetBuildError::InvalidHandlerId)?;
                    let global_id = u32::try_from(handlers.len())
                        .map_err(|_| CommandSetBuildError::TooManyHandlers)?;
                    node.handler_id = Some(global_id);
                    handlers.push(handler);
                }
            }
            definitions.push(command.definition);
        }

        Ok(Self {
            definitions,
            handlers,
        })
    }

    /// Creates an empty command set.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            definitions: Vec::new(),
            handlers: Vec::new(),
        }
    }

    pub(crate) fn definitions(&self) -> &[CommandDefinition] {
        &self.definitions
    }

    pub(crate) fn dispatch(
        &self,
        handler_id: u32,
        arguments: Vec<CommandArgument>,
        executor: Option<crate::sdk::player::Player>,
    ) -> Result<i32, String> {
        let index = usize::try_from(handler_id)
            .map_err(|_| format!("unknown command handler: {handler_id}"))?;
        let handler = self
            .handlers
            .get(index)
            .ok_or_else(|| format!("unknown command handler: {handler_id}"))?;
        handler(&CommandContext::new(arguments, executor))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CommandSetBuildError {
    #[error("command refers to an unknown handler")]
    InvalidHandlerId,
    #[error("command set contains too many handlers to assign IDs")]
    TooManyHandlers,
}

#[cfg(test)]
mod tests {
    use super::CommandSet;
    use crate::command::{CommandContext, CommandDefinitionBuilder, CommandNodeBuilder};
    use crate::sdk::command::{ArgumentValue, CommandArgument};

    fn first_handler(context: &CommandContext) -> Result<i32, String> {
        if context.arguments().is_empty() {
            Ok(11)
        } else {
            Err("unexpected arguments".to_owned())
        }
    }

    fn second_handler(context: &CommandContext) -> Result<i32, String> {
        if context.arguments().is_empty() {
            Ok(22)
        } else {
            Err("unexpected arguments".to_owned())
        }
    }

    #[test]
    fn handler_ids_are_assigned_across_command_definitions() {
        let first = CommandDefinitionBuilder::new(
            "test:first",
            CommandNodeBuilder::literal("first").executes(first_handler),
        )
        .build()
        .expect("small command tree should fit WIT indexes");
        let second = CommandDefinitionBuilder::new(
            "test:second",
            CommandNodeBuilder::literal("second").executes(second_handler),
        )
        .build()
        .expect("small command tree should fit WIT indexes");
        let commands =
            CommandSet::new([first, second]).expect("small command set should fit WIT indexes");

        assert_eq!(commands.definitions()[0].nodes[0].handler_id, Some(0));
        assert_eq!(commands.definitions()[1].nodes[0].handler_id, Some(1));
        assert_eq!(commands.dispatch(0, Vec::new(), None), Ok(11));
        assert_eq!(commands.dispatch(1, Vec::new(), None), Ok(22));
    }

    #[test]
    fn command_context_reads_named_typed_arguments() {
        let context = CommandContext::new(
            vec![CommandArgument {
                name: "name".to_owned(),
                value: ArgumentValue::Text("Ada".to_owned()),
            }],
            None,
        );

        assert_eq!(context.string("name"), Ok("Ada"));
        assert!(context.integer("name").is_err());
        assert!(context.string("missing").is_err());
    }
}
