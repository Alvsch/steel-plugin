use steel_plugin_sdk::{
    Plugin, error,
    event::{Click, PlayerLoadedEvent},
    event_handler,
    menu::{ClickOutcome, MenuClick},
    menu_handler,
    sdk::{
        item::{DataComponentPatch, ItemStack},
        menu::{Container, FillDirection, MenuBuilder, SectionKind},
        text_component::TextComponent,
    },
};

fn open_inventory_menu(player: &steel_plugin_sdk::sdk::player::Player) -> Result<(), String> {
    let container = Container::new(27, Some("main-menu"))?;
    let builder = MenuBuilder::new(player, 3)?;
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
            let current = event.container.get_item(click.slot);
            let next = if current.item == "minecraft:emerald" {
                ItemStack {
                    item: "minecraft:air".to_string(),
                    count: 0,
                    patch: DataComponentPatch::new(),
                }
            } else {
                ItemStack {
                    item: "minecraft:emerald".to_string(),
                    count: 1,
                    patch: DataComponentPatch::new(),
                }
            };
            event.container.set_item(click.slot, next);
        }
        _ => (),
    }
    ClickOutcome::Consume
}

pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn on_enable() {}

    fn on_disable() {}
}

steel_plugin_sdk::plugin_export!(InventoryPlugin);
