use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    sync::{
        Arc, Weak,
        atomic::{AtomicU8, Ordering},
    },
};

use steel_core::{
    inventory::{
        lock::{ContainerId, ContainerLockGuard, ContainerRef},
        menu::{FillDirection, Menu, MenuBuilder, MenuKind, SectionKind},
    },
    player::{Player, player_inventory::PlayerInventory},
};
use steel_registry::vanilla_menu_types;
use steel_utils::{DowncastType, DowncastTypeKey, locks::Shared};
use wasmtime::component::Resource;

use crate::{
    host::HostState,
    linker::{
        container::with_container,
        data::{lower_item_stack, raise_item_stack},
        host::plugin_sdk::{container, menu},
    },
    plugin::PluginState,
};

#[derive(Clone)]
pub(crate) struct MenuSlotBinding {
    pub(crate) container: ContainerRef,
    pub(crate) slot: usize,
}

#[derive(Clone)]
enum BuildOp {
    Container {
        container: ContainerRef,
        start: usize,
        count: usize,
        kind: SectionKind,
    },
    PlayerInventory {
        inventory: Shared<PlayerInventory>,
        kind: SectionKind,
    },
}

#[derive(Clone)]
pub struct SectionRep {
    builder_id: u64,
    index: usize,
    start: usize,
    len: usize,
    binding: Option<MenuSlotBinding>,
}

#[derive(Clone)]
struct RouteRep {
    source: usize,
    target: usize,
    direction: FillDirection,
}

#[derive(Clone)]
pub struct BuilderRep {
    builder_id: u64,
    player: Weak<Player>,
    rows: usize,
    operations: Vec<BuildOp>,
    sections: Vec<SectionRep>,
    container_offsets: HashMap<ContainerId, usize>,
    routes: Vec<RouteRep>,
    handler_id: Option<u32>,
    override_player_slots: bool,
    slot_count: usize,
}

#[derive(Clone)]
pub struct MenuPlan {
    player: Weak<Player>,
    rows: usize,
    operations: Vec<BuildOp>,
    sections: Vec<SectionRep>,
    routes: Vec<RouteRep>,
    handler_id: Option<u32>,
    override_player_slots: bool,
    plugin_name: String,
    host: Weak<HostState>,
    open_container_id: Arc<AtomicU8>,
}

pub struct MenuHandlerRep {
    id: u32,
}

struct PluginMenuKind {
    plugin_name: String,
    handler_id: Option<u32>,
    host: Weak<HostState>,
    open_container_id: Arc<AtomicU8>,
    slots: Vec<Option<MenuSlotBinding>>,
}

// SAFETY: This key identifies the host's adapter MenuKind implementation.
unsafe impl DowncastType for PluginMenuKind {
    const TYPE_KEY: DowncastTypeKey = DowncastTypeKey::new("steel:plugin/menu_kind");
}

impl MenuKind for PluginMenuKind {
    fn on_open(
        &mut self,
        behavior: &mut steel_core::inventory::menu::MenuBehavior,
        _guard: &mut steel_core::inventory::lock::ContainerLockGuard,
        player: &Player,
    ) {
        let container_id = behavior.container_id();
        self.open_container_id
            .store(container_id, Ordering::Release);
        if let Some(host) = self.host.upgrade() {
            host.register_menu(
                player.gameprofile.id(),
                container_id,
                self.plugin_name.clone(),
                self.handler_id,
                self.slots.clone(),
            );
        }
    }

    fn removed(
        &mut self,
        _behavior: &mut steel_core::inventory::menu::MenuBehavior,
        player: &Player,
    ) {
        let container_id = self.open_container_id.swap(0, Ordering::AcqRel);
        if container_id != 0
            && let Some(host) = self.host.upgrade()
        {
            host.unregister_menu(player.gameprofile.id(), container_id);
        }
    }
}

static NEXT_BUILDER_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn section_kind(kind: menu::SectionKind) -> SectionKind {
    match kind {
        menu::SectionKind::Normal => SectionKind::Normal,
        menu::SectionKind::Display => SectionKind::Display,
        menu::SectionKind::AllowItems(items) => {
            let allowed = items.into_iter().collect::<HashSet<_>>();
            SectionKind::restricted(move |_, stack| allowed.contains(&stack.item().key.to_string()))
        }
    }
}

fn add_container_section(
    builder: &mut BuilderRep,
    container: ContainerRef,
    count: usize,
    kind: SectionKind,
) -> Result<SectionRep, String> {
    let container_size =
        with_container(&container, |c| c.get_container_size()).map_err(|err| err.to_string())?;
    let container_id = container.container_id();
    let start = *builder.container_offsets.get(&container_id).unwrap_or(&0);
    let Some(end) = start.checked_add(count) else {
        return Err("section size exceeds the container's slot range".to_owned());
    };
    if end > container_size {
        return Err(format!(
            "section requires slots {start}..{end}, but the container has {container_size} slots"
        ));
    }
    let limit = builder.rows * 9 + 36;
    if builder.slot_count.saturating_add(count) > limit {
        return Err("menu section exceeds the menu type's slot count".to_owned());
    }

    let section = SectionRep {
        builder_id: builder.builder_id,
        index: builder.sections.len(),
        start: builder.slot_count,
        len: count,
        binding: Some(MenuSlotBinding {
            container: container.clone(),
            slot: start,
        }),
    };
    builder.operations.push(BuildOp::Container {
        container,
        start,
        count,
        kind,
    });
    builder.sections.push(section.clone());
    builder.slot_count += count;
    builder.container_offsets.insert(container_id, end);
    Ok(section)
}

fn add_player_inventory(
    builder: &mut BuilderRep,
    inventory: Shared<PlayerInventory>,
    kind: SectionKind,
) -> Result<[SectionRep; 3], String> {
    const ALL: usize = PlayerInventory::INVENTORY_SIZE;
    const MAIN: usize = 27;
    const HOTBAR: usize = 9;
    let limit = builder.rows * 9 + 36;
    if builder.slot_count.saturating_add(ALL) > limit {
        return Err("player inventory exceeds the menu type's slot count".to_owned());
    }

    let index = builder.sections.len();
    let start = builder.slot_count;
    builder
        .operations
        .push(BuildOp::PlayerInventory { inventory, kind });
    let all = SectionRep {
        builder_id: builder.builder_id,
        index,
        start,
        len: ALL,
        binding: None,
    };
    let main = SectionRep {
        builder_id: builder.builder_id,
        index: index + 1,
        start,
        len: MAIN,
        binding: None,
    };
    let hotbar = SectionRep {
        builder_id: builder.builder_id,
        index: index + 2,
        start: start + MAIN,
        len: HOTBAR,
        binding: None,
    };
    builder
        .sections
        .extend([all.clone(), main.clone(), hotbar.clone()]);
    builder.slot_count += ALL;
    Ok([all, main, hotbar])
}

fn add_route(
    builder: &mut BuilderRep,
    source: &SectionRep,
    target: &SectionRep,
    direction: FillDirection,
) -> Result<(), String> {
    if source.builder_id != builder.builder_id || target.builder_id != builder.builder_id {
        return Err("route sections must belong to this builder".to_owned());
    }
    let source_range = source.start..source.start + source.len;
    let target_range = target.start..target.start + target.len;
    let overlaps = |left: &Range<usize>, right: &Range<usize>| {
        left.start < right.end && right.start < left.end
    };
    if builder.routes.iter().any(|route| {
        let existing = &builder.sections[route.source];
        overlaps(
            &source_range,
            &(existing.start..existing.start + existing.len),
        )
    }) {
        return Err("shift-click route source overlaps an existing route".to_owned());
    }
    if overlaps(&source_range, &target_range) {
        return Err("shift-click route source overlaps its target".to_owned());
    }
    builder.routes.push(RouteRep {
        source: source.index,
        target: target.index,
        direction,
    });
    Ok(())
}

fn menu_type(rows: usize) -> steel_registry::menu_type::MenuTypeRef {
    match rows {
        1 => &vanilla_menu_types::GENERIC_9X1,
        2 => &vanilla_menu_types::GENERIC_9X2,
        3 => &vanilla_menu_types::GENERIC_9X3,
        4 => &vanilla_menu_types::GENERIC_9X4,
        5 => &vanilla_menu_types::GENERIC_9X5,
        6 => &vanilla_menu_types::GENERIC_9X6,
        _ => unreachable!("rows are checked when the builder is created"),
    }
}

fn build_menu(plan: &MenuPlan, container_id: u8) -> Menu {
    let mut builder = MenuBuilder::new(menu_type(plan.rows), container_id);
    let mut built_sections = Vec::new();
    for operation in &plan.operations {
        match operation {
            BuildOp::Container {
                container,
                start,
                count,
                kind,
            } => built_sections.push(builder.section_at(
                container.clone(),
                *start..(*start + *count),
                kind.clone(),
            )),
            BuildOp::PlayerInventory { inventory, kind } => {
                let player_sections = builder.player_inventory_with(inventory, kind.clone());
                built_sections.push(player_sections.all());
                built_sections.push(player_sections.main());
                built_sections.push(player_sections.hotbar());
            }
        }
    }
    for route in &plan.routes {
        builder.route(
            built_sections[route.source],
            built_sections[route.target],
            route.direction,
        );
    }
    if plan.override_player_slots {
        builder.override_player_slots();
    }
    let mut slots = vec![None; plan.rows * 9 + 36];
    for section in &plan.sections {
        if let Some(binding) = &section.binding {
            for offset in 0..section.len {
                let slot = section.start + offset;
                let mut binding = binding.clone();
                binding.slot += offset;
                slots[slot] = Some(binding);
            }
        }
    }
    builder.build(PluginMenuKind {
        plugin_name: plan.plugin_name.clone(),
        handler_id: plan.handler_id,
        host: plan.host.clone(),
        open_container_id: Arc::clone(&plan.open_container_id),
        slots,
    })
}

impl menu::Host for PluginState {
    fn register_menu_handler(&mut self, handler_id: u32) -> wasmtime::Result<()> {
        self.registered_menu_handlers.insert(handler_id);
        Ok(())
    }
}

impl menu::HostMenuView for PluginState {
    fn size(&mut self, this: Resource<menu::MenuView>) -> wasmtime::Result<u32> {
        let view = self.resources.table.get(&this)?;
        Ok(view.menu.behavior().slots().len() as u32)
    }

    fn get_item(
        &mut self,
        this: Resource<menu::MenuView>,
        slot: u32,
    ) -> wasmtime::Result<menu::ItemStack> {
        let view = self.resources.table.get(&this)?;
        let guard = ContainerLockGuard::lock_all(&view.container_ref)?;
        let item = view
            .menu
            .behavior()
            .slots()
            .get(slot as usize)
            .ok_or_else(|| wasmtime::Error::msg("slot out of bounds"))?
            .get_item(&guard);
        lower_item_stack(&mut self.resources, item)
    }

    fn set_item(
        &mut self,
        this: Resource<menu::MenuView>,
        slot: u32,
        stack: menu::ItemStack,
    ) -> wasmtime::Result<bool> {
        let stack = raise_item_stack(&mut self.resources, stack)?;
        let view = self.resources.table.get(&this)?;
        let mut guard = ContainerLockGuard::lock_all(&view.container_ref)?;
        let Some(s) = view.menu.behavior().slots().get(slot as usize) else {
            return Ok(false);
        };
        s.set_item(&mut guard, stack);
        Ok(true)
    }

    fn drop(&mut self, rep: Resource<menu::MenuView>) -> wasmtime::Result<()> {
        if rep.owned() {
            self.resources.table.delete(rep)?;
        }
        Ok(())
    }
}

impl menu::HostSection for PluginState {
    fn drop(&mut self, section: Resource<SectionRep>) -> wasmtime::Result<()> {
        if section.owned() {
            self.resources.table.delete(section)?;
        }
        Ok(())
    }
}

impl menu::HostMenuHandler for PluginState {
    fn new(
        &mut self,
        handler_id: u32,
    ) -> wasmtime::Result<Result<Resource<MenuHandlerRep>, String>> {
        if !self.registered_menu_handlers.contains(&handler_id) {
            return Ok(Err(format!(
                "menu handler {handler_id} was not registered by this plugin"
            )));
        }
        Ok(Ok(self
            .resources
            .table
            .push(MenuHandlerRep { id: handler_id })?))
    }

    fn drop(&mut self, handler: Resource<MenuHandlerRep>) -> wasmtime::Result<()> {
        if handler.owned() {
            self.resources.table.delete(handler)?;
        }
        Ok(())
    }
}

impl menu::HostMenuBuilder for PluginState {
    fn new(
        &mut self,
        player: Resource<menu::Player>,
        rows: u8,
    ) -> wasmtime::Result<Result<Resource<BuilderRep>, String>> {
        if !(1..=6).contains(&rows) {
            return Ok(Err("menu rows must be between 1 and 6".to_owned()));
        }
        let player = self
            .resources
            .table
            .get(&player)?
            .upgrade()
            .ok_or_else(|| wasmtime::Error::msg("player is no longer available"))?;
        let builder_id = NEXT_BUILDER_ID.fetch_add(1, Ordering::Relaxed);
        let builder = BuilderRep {
            builder_id,
            player: Arc::downgrade(&player),
            rows: usize::from(rows),
            operations: Vec::new(),
            sections: Vec::new(),
            container_offsets: HashMap::new(),
            routes: Vec::new(),
            handler_id: None,
            override_player_slots: false,
            slot_count: 0,
        };
        Ok(Ok(self.resources.table.push(builder)?))
    }

    fn section(
        &mut self,
        builder: Resource<BuilderRep>,
        container: Resource<container::Container>,
        count: u32,
        kind: menu::SectionKind,
    ) -> wasmtime::Result<Result<Resource<SectionRep>, String>> {
        let container = self.resources.table.get(&container)?.clone();
        let Ok(count) = usize::try_from(count) else {
            return Ok(Err("section size is too large".to_owned()));
        };
        let kind = section_kind(kind);
        let section = match add_container_section(
            self.resources.table.get_mut(&builder)?,
            container,
            count,
            kind,
        ) {
            Ok(section) => section,
            Err(error) => return Ok(Err(error)),
        };
        Ok(Ok(self.resources.table.push(section)?))
    }

    fn section_all(
        &mut self,
        builder: Resource<BuilderRep>,
        container: Resource<ContainerRef>,
        kind: menu::SectionKind,
    ) -> wasmtime::Result<Result<Resource<SectionRep>, String>> {
        let container = self.resources.table.get(&container)?.clone();
        let count = with_container(&container, |c| c.get_container_size())?;
        let kind = section_kind(kind);
        let section = match add_container_section(
            self.resources.table.get_mut(&builder)?,
            container,
            count,
            kind,
        ) {
            Ok(section) => section,
            Err(error) => return Ok(Err(error)),
        };
        Ok(Ok(self.resources.table.push(section)?))
    }

    fn player_inventory(
        &mut self,
        builder: Resource<BuilderRep>,
        kind: menu::SectionKind,
    ) -> wasmtime::Result<Result<menu::PlayerInventorySections, String>> {
        let builder_rep = self.resources.table.get(&builder)?;
        let Some(player) = builder_rep.player.upgrade() else {
            return Ok(Err("player is no longer available".to_owned()));
        };
        let inventory = Arc::clone(&player.inventory);
        let kind = section_kind(kind);
        let sections =
            match add_player_inventory(self.resources.table.get_mut(&builder)?, inventory, kind) {
                Ok(sections) => sections,
                Err(error) => return Ok(Err(error)),
            };
        let [all, main, hotbar] = sections;
        Ok(Ok(menu::PlayerInventorySections {
            all: self.resources.table.push(all)?,
            main: self.resources.table.push(main)?,
            hotbar: self.resources.table.push(hotbar)?,
        }))
    }

    fn route(
        &mut self,
        builder: Resource<BuilderRep>,
        source: Resource<SectionRep>,
        target: Resource<SectionRep>,
        direction: menu::FillDirection,
    ) -> wasmtime::Result<Result<(), String>> {
        let source = self.resources.table.get(&source)?.clone();
        let target = self.resources.table.get(&target)?.clone();
        let direction = match direction {
            menu::FillDirection::Forward => FillDirection::Forward,
            menu::FillDirection::Backward => FillDirection::Backward,
        };
        match add_route(
            self.resources.table.get_mut(&builder)?,
            &source,
            &target,
            direction,
        ) {
            Ok(()) => Ok(Ok(())),
            Err(error) => Ok(Err(error)),
        }
    }

    fn handler(
        &mut self,
        builder: Resource<BuilderRep>,
        handler: Resource<MenuHandlerRep>,
    ) -> wasmtime::Result<Result<(), String>> {
        let handler_id = self.resources.table.get(&handler)?.id;
        self.resources.table.get_mut(&builder)?.handler_id = Some(handler_id);
        Ok(Ok(()))
    }

    fn override_player_slots(&mut self, builder: Resource<BuilderRep>) -> wasmtime::Result<()> {
        self.resources
            .table
            .get_mut(&builder)?
            .override_player_slots = true;
        Ok(())
    }

    fn build(
        &mut self,
        builder: Resource<BuilderRep>,
    ) -> wasmtime::Result<Result<Resource<MenuPlan>, String>> {
        let builder = self.resources.table.get(&builder)?;
        let expected = builder.rows * 9 + 36;
        if builder.slot_count != expected {
            return Ok(Err(format!(
                "menu type expects {expected} slots, but the builder has {}",
                builder.slot_count
            )));
        }
        let Some(host) = self.host.upgrade() else {
            return Ok(Err("plugin host is unavailable".to_owned()));
        };
        let plan = MenuPlan {
            player: builder.player.clone(),
            rows: builder.rows,
            operations: builder.operations.clone(),
            sections: builder.sections.clone(),
            routes: builder.routes.clone(),
            handler_id: builder.handler_id,
            override_player_slots: builder.override_player_slots,
            plugin_name: self.meta.name.clone(),
            host: Arc::downgrade(&host),
            open_container_id: Arc::new(AtomicU8::new(0)),
        };
        Ok(Ok(self.resources.table.push(plan)?))
    }

    fn drop(&mut self, builder: Resource<BuilderRep>) -> wasmtime::Result<()> {
        if builder.owned() {
            self.resources.table.delete(builder)?;
        }
        Ok(())
    }
}

impl menu::HostMenu for PluginState {
    fn open(
        &mut self,
        menu: Resource<MenuPlan>,
        title: Resource<crate::linker::host::plugin_sdk::text_component::TextComponent>,
    ) -> wasmtime::Result<Result<(), String>> {
        let plan = self.resources.table.get(&menu)?.clone();
        let Some(player) = plan.player.upgrade() else {
            return Ok(Err("player is no longer available".to_owned()));
        };
        let title = self.resources.table.get(&title)?.clone();
        if !player.has_joined_world() {
            return Ok(Err("client has not finished loading yet".to_string()));
        }
        player.open_menu(title, move |context| {
            build_menu(&plan, context.container_id)
        });
        Ok(Ok(()))
    }

    fn close(&mut self, menu: Resource<MenuPlan>) -> wasmtime::Result<Result<(), String>> {
        let plan = self.resources.table.get(&menu)?;
        let Some(player) = plan.player.upgrade() else {
            return Ok(Err("player is no longer available".to_owned()));
        };
        let container_id = plan.open_container_id.load(Ordering::Acquire);
        let Some(host) = self.host_state() else {
            return Ok(Err("plugin host is unavailable".to_owned()));
        };
        if container_id == 0 || !host.has_menu(player.gameprofile.id(), container_id) {
            return Ok(Err("this menu is not currently open".to_owned()));
        }
        player.close_container();
        Ok(Ok(()))
    }

    fn drop(&mut self, menu: Resource<MenuPlan>) -> wasmtime::Result<()> {
        if menu.owned() {
            self.resources.table.delete(menu)?;
        }
        Ok(())
    }
}
