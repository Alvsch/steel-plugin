use crate::sdk::command::{
    ArgumentDefinition, ArgumentKind, CommandDefinition, CommandNode, CommandNodeKind,
};

use std::sync::Arc;

use super::set::CommandHandler;

/// A nested command node that is flattened when its definition is built.
pub struct CommandNodeBuilder {
    kind: CommandNodeKind,
    children: Vec<Self>,
    handler: Option<CommandHandler>,
}

impl CommandNodeBuilder {
    /// Creates a literal command node.
    #[must_use]
    pub fn literal(name: impl Into<String>) -> Self {
        Self {
            kind: CommandNodeKind::Literal(name.into()),
            children: Vec::new(),
            handler: None,
        }
    }

    /// Creates a typed argument node.
    #[must_use]
    pub fn argument(name: impl Into<String>, kind: ArgumentKind) -> Self {
        Self {
            kind: CommandNodeKind::Argument(ArgumentDefinition {
                name: name.into(),
                kind,
            }),
            children: Vec::new(),
            handler: None,
        }
    }

    /// Adds a child node.
    #[must_use]
    pub fn then(mut self, child: Self) -> Self {
        self.children.push(child);
        self
    }

    /// Attaches a terminal executor, matching Steel Core's command-node API.
    #[must_use]
    pub fn executes(
        mut self,
        executor: impl Fn(&super::set::CommandContext) -> Result<i32, String> + Send + Sync + 'static,
    ) -> Self {
        self.handler = Some(Arc::new(executor));
        self
    }
}

/// Builds a command definition and its handler table from nested nodes.
pub struct CommandDefinitionBuilder {
    id: String,
    aliases: Vec<String>,
    default_access: bool,
    root: CommandNodeBuilder,
}

impl CommandDefinitionBuilder {
    /// Creates a command definition with its stable identifier and root node.
    #[must_use]
    pub fn new(id: impl Into<String>, root: CommandNodeBuilder) -> Self {
        Self {
            id: id.into(),
            aliases: Vec::new(),
            default_access: false,
            root,
        }
    }

    /// Adds an unqualified alias.
    #[must_use]
    pub fn alias(mut self, alias: impl Into<String>) -> Self {
        self.aliases.push(alias.into());
        self
    }

    /// Sets whether this command is accessible when no explicit permission is configured.
    #[must_use]
    pub const fn default_access(mut self) -> Self {
        self.default_access = true;
        self
    }

    /// Produces a flat command definition and its handler table for a command set.
    ///
    /// Nodes are emitted in preorder, so the root is always index zero.
    pub fn build(self) -> Result<RegisteredCommand, CommandDefinitionBuildError> {
        let mut nodes = Vec::new();
        let mut handlers = Vec::new();
        let root = flatten_node(self.root, &mut nodes, &mut handlers)?;
        Ok(RegisteredCommand {
            definition: CommandDefinition {
                id: self.id,
                aliases: self.aliases,
                default_access: self.default_access,
                nodes,
                root,
            },
            handlers,
        })
    }
}

/// A built command definition and its handler table.
pub struct RegisteredCommand {
    pub(crate) definition: CommandDefinition,
    pub(crate) handlers: Vec<CommandHandler>,
}

fn flatten_node(
    node: CommandNodeBuilder,
    nodes: &mut Vec<CommandNode>,
    handlers: &mut Vec<CommandHandler>,
) -> Result<u32, CommandDefinitionBuildError> {
    let node_index = u32::try_from(nodes.len()).map_err(|_| CommandDefinitionBuildError)?;
    let index = nodes.len();
    let CommandNodeBuilder {
        kind,
        children,
        handler,
    } = node;
    let handler_id = handler
        .map(|handler| {
            let handler_id =
                u32::try_from(handlers.len()).map_err(|_| CommandDefinitionBuildError)?;
            handlers.push(handler);
            Ok(handler_id)
        })
        .transpose()?;
    nodes.push(CommandNode {
        kind,
        children: Vec::with_capacity(children.len()),
        handler_id,
    });

    for child in children {
        let child_index = flatten_node(child, nodes, handlers)?;
        nodes[index].children.push(child_index);
    }

    Ok(node_index)
}

/// The nested command tree exceeds the maximum number of WIT-indexed nodes.
#[derive(Debug, thiserror::Error)]
#[error("command definition contains more nodes than fit in u32 indexes")]
pub struct CommandDefinitionBuildError;

#[cfg(test)]
mod tests {
    use crate::command::{
        ArgumentKind, CommandContext, CommandDefinitionBuilder, CommandNodeBuilder,
        CommandNodeKind, CommandSet,
    };

    fn handler(context: &CommandContext) -> Result<i32, String> {
        if context.arguments().is_empty() && context.executor().is_none() {
            Ok(1)
        } else {
            Err("unexpected arguments".to_owned())
        }
    }

    #[test]
    fn builder_flattens_nested_nodes_in_preorder() {
        let command = CommandDefinitionBuilder::new(
            "example:greet",
            CommandNodeBuilder::literal("greet")
                .then(CommandNodeBuilder::argument("name", ArgumentKind::Word).executes(handler))
                .then(CommandNodeBuilder::literal("all").executes(handler)),
        )
        .alias("hello")
        .default_access()
        .build()
        .expect("small command tree should fit WIT indexes");
        let command_set =
            CommandSet::new([command]).expect("small command set should fit WIT indexes");
        let definition = &command_set.definitions()[0];

        assert_eq!(definition.root, 0);
        assert_eq!(definition.nodes.len(), 3);
        assert_eq!(definition.nodes[0].children, [1, 2]);
        assert!(matches!(
            &definition.nodes[0].kind,
            CommandNodeKind::Literal(name) if name == "greet"
        ));
        assert_eq!(definition.nodes[1].handler_id, Some(0));
        assert_eq!(definition.nodes[2].handler_id, Some(1));
        assert_eq!(definition.aliases, ["hello"]);
        assert!(definition.default_access);
    }

    #[test]
    fn executor_closures_can_capture_registration_state() {
        let expected = 3;
        let command = CommandDefinitionBuilder::new(
            "example:captured",
            CommandNodeBuilder::literal("captured").executes(move |context| {
                if context.source().player().is_none() {
                    Ok(expected)
                } else {
                    Err("unexpected player executor".to_owned())
                }
            }),
        )
        .build()
        .expect("small command tree should fit WIT indexes");
        let commands =
            CommandSet::new([command]).expect("small command set should fit WIT indexes");

        assert_eq!(commands.dispatch(0, Vec::new(), None), Ok(expected));
    }
}
