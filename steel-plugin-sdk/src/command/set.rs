use crate::sdk::command::{CommandArgument, CommandDefinition};

use super::builder::RegisteredCommand;

/// Function signature used by command handlers.
pub type CommandHandler = fn(Vec<CommandArgument>) -> Result<i32, String>;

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
                        .copied()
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
    ) -> Result<i32, String> {
        let index = usize::try_from(handler_id)
            .map_err(|_| format!("unknown command handler: {handler_id}"))?;
        let handler = self
            .handlers
            .get(index)
            .ok_or_else(|| format!("unknown command handler: {handler_id}"))?;
        handler(arguments)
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
    use crate::command::{CommandArgument, CommandDefinitionBuilder, CommandNodeBuilder};

    fn first_handler(arguments: Vec<CommandArgument>) -> Result<i32, String> {
        if arguments.is_empty() {
            Ok(11)
        } else {
            Err("unexpected arguments".to_owned())
        }
    }

    fn second_handler(arguments: Vec<CommandArgument>) -> Result<i32, String> {
        if arguments.is_empty() {
            Ok(22)
        } else {
            Err("unexpected arguments".to_owned())
        }
    }

    #[test]
    fn handler_ids_are_assigned_across_command_definitions() {
        let first = CommandDefinitionBuilder::new(
            "test:first",
            CommandNodeBuilder::literal("first").handler(first_handler),
        )
        .build()
        .expect("small command tree should fit WIT indexes");
        let second = CommandDefinitionBuilder::new(
            "test:second",
            CommandNodeBuilder::literal("second").handler(second_handler),
        )
        .build()
        .expect("small command tree should fit WIT indexes");
        let commands =
            CommandSet::new([first, second]).expect("small command set should fit WIT indexes");

        assert_eq!(commands.definitions()[0].nodes[0].handler_id, Some(0));
        assert_eq!(commands.definitions()[1].nodes[0].handler_id, Some(1));
        assert_eq!(commands.dispatch(0, Vec::new()), Ok(11));
        assert_eq!(commands.dispatch(1, Vec::new()), Ok(22));
    }
}
