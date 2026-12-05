use std::sync::Arc;

use steel_core::command::{
    CommandArgument, CommandContext, CommandError, CommandNode, CommandRegistration,
    argument as core_argument, literal as core_literal,
};
use steel_core::player::Player as CorePlayer;
use steel_utils::Identifier;

use crate::{
    linker::host::plugin_sdk::command::{
        self as wit_command, ArgumentDefinition, ArgumentKind, ArgumentValue, CommandDefinition,
        CommandNodeKind,
    },
    plugin::{Plugin, PluginRuntime, PluginStatus},
};

pub(super) fn convert_definitions(
    plugin: &Arc<Plugin>,
    definitions: Vec<CommandDefinition>,
) -> Result<Vec<CommandRegistration>, String> {
    definitions
        .into_iter()
        .map(|definition| convert_definition(plugin, definition))
        .collect()
}

fn convert_definition(
    plugin: &Arc<Plugin>,
    definition: CommandDefinition,
) -> Result<CommandRegistration, String> {
    let root_node = &definition.nodes[definition.root as usize];
    let command_name = match &root_node.kind {
        CommandNodeKind::Literal(name) => name.clone(),
        CommandNodeKind::Argument(_) => return Err("root node must be a literal".into()),
    };
    let id_string = format!("{}:{}", plugin.name, command_name);
    let identifier = id_string
        .parse::<Identifier>()
        .map_err(|error| format!("invalid command identifier {id_string:?}: {error}"))?;

    let mut visited = vec![false; definition.nodes.len()];
    let root = build_node(
        plugin,
        &definition,
        definition.root,
        Vec::new(),
        &mut visited,
    )?;
    if let Some(index) = visited.iter().position(|visited| !visited) {
        return Err(format!(
            "command contains unreachable node at index {index}"
        ));
    }

    let mut registration = CommandRegistration::new(identifier, move || root);
    for alias in definition.aliases {
        registration = registration.alias(alias);
    }
    if definition.default_access {
        registration = registration.default_access();
    }
    Ok(registration)
}

fn build_node(
    plugin: &Arc<Plugin>,
    definition: &CommandDefinition,
    node_index: u32,
    mut arguments: Vec<ArgumentDefinition>,
    visited: &mut [bool],
) -> Result<CommandNode, String> {
    let index = usize::try_from(node_index)
        .map_err(|_| format!("command node index {node_index} is invalid"))?;
    let node = definition
        .nodes
        .get(index)
        .ok_or_else(|| format!("command node index {node_index} is out of bounds"))?;
    if std::mem::replace(&mut visited[index], true) {
        return Err(format!(
            "command node index {node_index} is referenced more than once"
        ));
    }

    let mut result = match &node.kind {
        CommandNodeKind::Literal(name) => core_literal(name.clone()),
        CommandNodeKind::Argument(argument) => {
            arguments.push(argument.clone());
            core_argument(argument.name.clone(), core_argument_type(argument.kind))
        }
    };

    if let Some(handler_id) = node.handler_id {
        let plugin = Arc::clone(plugin);
        let arguments = arguments.clone();
        result = result.executes(move |context| {
            let executor = context.source().player().map(Arc::clone);
            let arguments = lower_arguments(*context, &arguments)?;
            invoke_handler(&plugin, handler_id, arguments, executor)
        });
    }

    for child in &node.children {
        let child_node = build_node(plugin, definition, *child, arguments.clone(), visited)?;
        result = result.then(child_node);
    }

    Ok(result)
}

fn core_argument_type(kind: ArgumentKind) -> CommandArgument {
    match kind {
        ArgumentKind::Boolean => CommandArgument::boolean(),
        ArgumentKind::Integer((min, max)) => CommandArgument::integer(min, max),
        ArgumentKind::Long((min, max)) => CommandArgument::long(min, max),
        ArgumentKind::Float((min, max)) => CommandArgument::float(min, max),
        ArgumentKind::Double((min, max)) => CommandArgument::double(min, max),
        ArgumentKind::Word => CommandArgument::word(),
        ArgumentKind::Phrase => CommandArgument::string(),
        ArgumentKind::GreedyString => CommandArgument::greedy_string(),
    }
}

fn lower_arguments(
    context: CommandContext<'_>,
    definitions: &[ArgumentDefinition],
) -> Result<Vec<wit_command::CommandArgument>, CommandError> {
    definitions
        .iter()
        .map(|argument| {
            let value = match argument.kind {
                ArgumentKind::Boolean => ArgumentValue::Boolean(context.boolean(&argument.name)?),
                ArgumentKind::Integer(..) => {
                    ArgumentValue::Integer(context.integer(&argument.name)?)
                }
                ArgumentKind::Long(..) => ArgumentValue::Long(context.long(&argument.name)?),
                ArgumentKind::Float(..) => ArgumentValue::Float(context.float(&argument.name)?),
                ArgumentKind::Double(..) => ArgumentValue::Double(context.double(&argument.name)?),
                ArgumentKind::Word | ArgumentKind::Phrase | ArgumentKind::GreedyString => {
                    ArgumentValue::Text(context.string(&argument.name)?.to_owned())
                }
            };
            Ok(wit_command::CommandArgument {
                name: argument.name.clone(),
                value,
            })
        })
        .collect()
}

fn invoke_handler(
    plugin: &Plugin,
    handler_id: u32,
    arguments: Vec<wit_command::CommandArgument>,
    executor: Option<Arc<CorePlayer>>,
) -> Result<i32, CommandError> {
    if plugin.status() != PluginStatus::Enabled {
        return Err(CommandError::from("plugin is not enabled"));
    }
    let mut runtime = plugin.runtime.lock();
    let PluginRuntime { store, bindings } = &mut *runtime;
    let executor = executor
        .map(|player| {
            store
                .data_mut()
                .resources
                .table
                .push(Arc::downgrade(&player))
        })
        .transpose()
        .map_err(|error| CommandError::from(error.to_string()))?;
    let result = bindings
        .host_plugin_sdk_plugin_api()
        .call_command_handler(store, handler_id, &arguments, executor)
        .map_err(|error| CommandError::from(error.to_string()))?;
    result.map_err(CommandError::from)
}
