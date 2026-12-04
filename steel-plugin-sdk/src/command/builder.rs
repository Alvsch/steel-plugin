use crate::sdk::command::{
    ArgumentDefinition, ArgumentKind, CommandDefinition, CommandNode, CommandNodeKind,
};

/// A nested command node that is flattened when its definition is built.
pub struct CommandNodeBuilder {
    kind: CommandNodeKind,
    children: Vec<Self>,
    handler_id: Option<u32>,
}

impl CommandNodeBuilder {
    /// Creates a literal command node.
    #[must_use]
    pub fn literal(name: impl Into<String>) -> Self {
        Self {
            kind: CommandNodeKind::Literal(name.into()),
            children: Vec::new(),
            handler_id: None,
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
            handler_id: None,
        }
    }

    /// Adds a child node.
    #[must_use]
    pub fn then(mut self, child: Self) -> Self {
        self.children.push(child);
        self
    }

    /// Assigns the plugin handler ID invoked by this terminal node.
    #[must_use]
    pub const fn handler(mut self, handler_id: u32) -> Self {
        self.handler_id = Some(handler_id);
        self
    }
}

/// Builds a command definition from nested nodes and serializes them as WIT node indexes.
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

    /// Produces the flat command definition used by the WIT interface.
    ///
    /// Nodes are emitted in preorder, so the root is always index zero.
    pub fn build(self) -> Result<CommandDefinition, CommandDefinitionBuildError> {
        let mut nodes = Vec::new();
        let root = flatten_node(self.root, &mut nodes)?;
        Ok(CommandDefinition {
            id: self.id,
            aliases: self.aliases,
            default_access: self.default_access,
            nodes,
            root,
        })
    }
}

fn flatten_node(
    node: CommandNodeBuilder,
    nodes: &mut Vec<CommandNode>,
) -> Result<u32, CommandDefinitionBuildError> {
    let node_index = u32::try_from(nodes.len()).map_err(|_| CommandDefinitionBuildError)?;
    let index = nodes.len();
    let CommandNodeBuilder {
        kind,
        children,
        handler_id,
    } = node;
    nodes.push(CommandNode {
        kind,
        children: Vec::with_capacity(children.len()),
        handler_id,
    });

    for child in children {
        let child_index = flatten_node(child, nodes)?;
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
        ArgumentKind, CommandDefinitionBuilder, CommandNodeBuilder, CommandNodeKind,
    };

    #[test]
    fn builder_flattens_nested_nodes_in_preorder() {
        let definition = CommandDefinitionBuilder::new(
            "example:greet",
            CommandNodeBuilder::literal("greet")
                .then(CommandNodeBuilder::argument("name", ArgumentKind::Word).handler(4))
                .then(CommandNodeBuilder::literal("all").handler(5)),
        )
        .alias("hello")
        .default_access()
        .build()
        .expect("small command tree should fit WIT indexes");

        assert_eq!(definition.root, 0);
        assert_eq!(definition.nodes.len(), 3);
        assert_eq!(definition.nodes[0].children, [1, 2]);
        assert!(matches!(
            &definition.nodes[0].kind,
            CommandNodeKind::Literal(name) if name == "greet"
        ));
        assert_eq!(definition.nodes[1].handler_id, Some(4));
        assert_eq!(definition.nodes[2].handler_id, Some(5));
        assert_eq!(definition.aliases, ["hello"]);
        assert!(definition.default_access);
    }
}
