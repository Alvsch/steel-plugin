use steel_plugin_sdk::{
    Plugin, error,
    event::{Click, PlayerLoadedEvent},
    event_handler,
    menu::{ClickOutcome, MenuClick},
    menu_handler,
    sdk::{
        data::ItemStack,
        menu as wit_menu,
        menu::{FillDirection, SectionKind},
        text_component::TextComponent,
    },
};

fn open_inventory_menu(player: &steel_plugin_sdk::sdk::player::Player) -> Result<(), String> {
    let container = wit_menu::new_container(27, Some("main-menu"))?;
    let builder = wit_menu::new_menu_builder(player, 3)?;
    let menu_section = builder.section_all(&container, &SectionKind::Normal)?;
    let player_sections = builder.player_inventory(&SectionKind::Normal)?;

    builder.route(&menu_section, &player_sections.all, FillDirection::Backward)?;
    builder.route(&player_sections.all, &menu_section, FillDirection::Forward)?;

    let handler = steel_plugin_sdk::menu::handler(menu_click)?;
    builder.handler(&handler)?;
    let menu = builder.build()?;
    menu.open(TextComponent::plain("Example inventory"))?;
    Ok(())
}

#[event_handler]
fn player_loaded(event: &mut PlayerLoadedEvent) {
    if let Err(message) = open_inventory_menu(&event.player) {
        error!("could not open example inventory: {message}");
    }
}

#[menu_handler]
fn menu_click(event: &MenuClick) -> ClickOutcome {
    match event.click {
        Click::Pickup(click) if click.slot < 27 => {
            let current = match wit_menu::get_slot(event.player, event.container_id, click.slot) {
                Ok(item) => item,
                Err(message) => {
                    error!("could not read example inventory: {message}");
                    return ClickOutcome::Consume;
                }
            };

            let is_emerald = current.is_some_and(|item| item.item == "minecraft:emerald");

            let next = (!is_emerald).then(|| ItemStack {
                item: "minecraft:emerald".to_owned(),
                count: 1,
            });

            if let Err(message) =
                wit_menu::set_slot(event.player, event.container_id, click.slot, next.as_ref())
            {
                error!("could not update example inventory: {message}");
            }
            ClickOutcome::Consume
        }
        _ => ClickOutcome::Fallthrough,
    }
}

pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn on_enable() {}

    fn on_disable() {}
}

steel_plugin_sdk::plugin_export!(InventoryPlugin);
