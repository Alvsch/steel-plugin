use std::{
    collections::{HashMap, HashSet},
    fs,
    ops::Range,
    path::{Path, PathBuf},
    str::FromStr,
    sync::{
        Arc, Weak,
        atomic::{AtomicU8, Ordering},
    },
};

use serde::{Deserialize, Serialize};
use steel_core::{
    inventory::{
        container::Container,
        menu::{FillDirection, Menu, MenuBuilder, MenuKind, SectionKind},
    },
    player::{Player, player_inventory::PlayerInventory},
};
use steel_registry::{item_stack::ItemStack as RegistryItemStack, vanilla_menu_types};
use steel_utils::{
    DowncastType, DowncastTypeKey,
    locks::{Shared, SyncMutex},
};
use wasmtime::component::Resource;

use crate::{
    host::HostState,
    linker::{data, host::plugin_sdk::menu},
    plugin::PluginState,
};

pub type MenuContainer = Shared<PluginContainer>;

#[derive(Clone)]
pub(crate) struct MenuSlotBinding {
    pub(crate) container: MenuContainer,
    pub(crate) slot: usize,
}

#[derive(Serialize, Deserialize)]
struct StoredStack {
    item: String,
    count: i32,
}

pub struct PluginContainer {
    id: u64,
    items: Vec<RegistryItemStack>,
    persistence: Option<PathBuf>,
    persistence_error: Option<String>,
}

// SAFETY: This key is unique to plugin-owned menu containers.
unsafe impl DowncastType for PluginContainer {
    const TYPE_KEY: DowncastTypeKey = DowncastTypeKey::new("steel:plugin/menu_container");
}

impl PluginContainer {
    fn new(size: usize, persistence: Option<PathBuf>) -> Result<Self, String> {
        static NEXT_CONTAINER_ID: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(1);
        let items = if let Some(path) = &persistence {
            match fs::read(path) {
                Ok(bytes) => {
                    let stored: Vec<Option<StoredStack>> = serde_json::from_slice(&bytes)
                        .map_err(|error| format!("invalid persistent inventory: {error}"))?;
                    if stored.len() != size {
                        return Err(format!(
                            "persistent inventory has {} slots; expected {size}",
                            stored.len()
                        ));
                    }
                    stored
                        .into_iter()
                        .map(|stack| {
                            stack.map_or_else(|| Ok(RegistryItemStack::empty()), raise_stack)
                        })
                        .collect::<Result<Vec<_>, _>>()?
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    vec![RegistryItemStack::empty(); size]
                }
                Err(error) => return Err(format!("could not read persistent inventory: {error}")),
            }
        } else {
            vec![RegistryItemStack::empty(); size]
        };
        Ok(Self {
            id: NEXT_CONTAINER_ID.fetch_add(1, Ordering::Relaxed),
            items,
            persistence,
            persistence_error: None,
        })
    }

    fn persist(&mut self) {
        let Some(path) = self.persistence.as_ref() else {
            return;
        };
        let stored = self
            .items
            .iter()
            .map(|stack| {
                (!stack.is_empty()).then(|| StoredStack {
                    item: stack.item().key.to_string(),
                    count: stack.count(),
                })
            })
            .collect::<Vec<_>>();
        let result = serde_json::to_vec(&stored)
            .map_err(|error| error.to_string())
            .and_then(|bytes| atomic_write(path, &bytes).map_err(|error| error.to_string()));
        match result {
            Ok(()) => self.persistence_error = None,
            Err(error) => {
                self.persistence_error = Some(error.clone());
                tracing::error!(path = %path.display(), %error, "could not save plugin inventory");
            }
        }
    }

    const fn take_persistence_error(&mut self) -> Option<String> {
        self.persistence_error.take()
    }
}

impl Container for PluginContainer {
    fn items(&self) -> &[RegistryItemStack] {
        &self.items
    }

    fn items_mut(&mut self) -> &mut [RegistryItemStack] {
        &mut self.items
    }

    fn set_changed(&mut self) {
        self.persist();
    }
}

fn raise_stack(stack: StoredStack) -> Result<RegistryItemStack, String> {
    let identifier = steel_utils::Identifier::from_str(&stack.item)
        .map_err(|error| format!("invalid item identifier: {error}"))?;
    if stack.count <= 0 {
        return Err("persistent item count must be positive".to_owned());
    }
    let mut item = RegistryItemStack::empty();
    item.set_item(&identifier);
    item.set_count(stack.count);
    if item.item().key != identifier {
        return Err(format!("unknown item identifier: {}", stack.item));
    }
    Ok(item)
}

fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, bytes)?;
    fs::rename(temporary, path)
}

fn persistence_path(state: &PluginState, key: &str) -> Result<PathBuf, String> {
    if key.is_empty()
        || key.len() > 128
        || !key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
    {
        return Err(
            "storage key must be 1–128 ASCII letters, digits, '.', '_', '-' or ':'".to_owned(),
        );
    }
    let host = state
        .host_state()
        .ok_or_else(|| "plugin host is unavailable".to_owned())?;
    let directory = host
        .plugin_data_folder(&state.meta.name)
        .join("inventories");
    fs::create_dir_all(&directory)
        .map_err(|error| format!("could not create inventory storage: {error}"))?;
    let encoded = key.bytes().fold(String::new(), |mut acc, byte| {
        use std::fmt::Write;
        let _ = write!(acc, "{byte:02x}");
        acc
    });
    Ok(directory.join(format!("{encoded}.json")))
}

#[derive(Clone)]
enum BuildOp {
    Container {
        container: MenuContainer,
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
    container_offsets: HashMap<u64, usize>,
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
    container: MenuContainer,
    count: usize,
    kind: SectionKind,
) -> Result<SectionRep, String> {
    let container_guard = container.lock();
    let container_size = container_guard.get_container_size();
    let container_id = container_guard.id;
    drop(container_guard);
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
            container: Arc::clone(&container),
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
                Arc::clone(container),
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
    fn new_container(
        &mut self,
        size: u32,
        storage_key: Option<String>,
    ) -> wasmtime::Result<Result<Resource<MenuContainer>, String>> {
        let Ok(size) = usize::try_from(size) else {
            return Ok(Err("container size is too large".to_owned()));
        };
        if size == 0 || size > 1_024 {
            return Ok(Err("container size must be between 1 and 1024".to_owned()));
        }

        let container = if let Some(key) = storage_key {
            let path = match persistence_path(self, &key) {
                Ok(path) => path,
                Err(error) => return Ok(Err(error)),
            };
            if let Some(existing) = self.persistent_container(&key) {
                let existing_size = existing.lock().get_container_size();
                if existing_size != size {
                    return Ok(Err(format!(
                        "persistent inventory has {existing_size} slots; requested {size}"
                    )));
                }
                existing
            } else {
                let container = match PluginContainer::new(size, Some(path)) {
                    Ok(container) => Arc::new(SyncMutex::new(container)),
                    Err(error) => return Ok(Err(error)),
                };
                self.remember_persistent_container(key, &container);
                container
            }
        } else {
            Arc::new(SyncMutex::new(
                PluginContainer::new(size, None).map_err(wasmtime::Error::msg)?,
            ))
        };
        Ok(Ok(self.resources.table.push(container)?))
    }

    fn new_menu_handler(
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

    fn register_menu_handler(&mut self, handler_id: u32) -> wasmtime::Result<()> {
        self.registered_menu_handlers.insert(handler_id);
        Ok(())
    }

    fn get_slot(
        &mut self,
        player: Resource<crate::linker::PlayerRep>,
        container_id: u8,
        slot: u32,
    ) -> wasmtime::Result<Result<Option<crate::linker::host::plugin_sdk::data::ItemStack>, String>>
    {
        let Some(player) = self.resources.table.get(&player)?.upgrade() else {
            return Ok(Err("player is no longer available".to_owned()));
        };
        let Ok(slot) = usize::try_from(slot) else {
            return Ok(Err("menu slot is out of range".to_owned()));
        };
        let Some(host) = self.host_state() else {
            return Ok(Err("plugin host is unavailable".to_owned()));
        };
        let Some(binding) = host.menu_slot(player.gameprofile.id(), container_id, slot) else {
            return Ok(Err("menu slot has no plugin container backing".to_owned()));
        };
        let container = binding.container.lock();
        if binding.slot >= container.get_container_size() {
            return Ok(Err("menu slot backing index is out of range".to_owned()));
        }
        Ok(Ok(data::lower_item_stack(container.get_item(binding.slot))))
    }

    fn set_slot(
        &mut self,
        player: Resource<crate::linker::PlayerRep>,
        container_id: u8,
        slot: u32,
        item: Option<crate::linker::host::plugin_sdk::data::ItemStack>,
    ) -> wasmtime::Result<Result<(), String>> {
        let Some(player) = self.resources.table.get(&player)?.upgrade() else {
            return Ok(Err("player is no longer available".to_owned()));
        };
        let item = match data::raise_item_stack(item) {
            Ok(item) => item,
            Err(error) => return Ok(Err(error)),
        };
        let Ok(slot) = usize::try_from(slot) else {
            return Ok(Err("menu slot is out of range".to_owned()));
        };
        let Some(host) = self.host_state() else {
            return Ok(Err("plugin host is unavailable".to_owned()));
        };
        let Some(binding) = host.menu_slot(player.gameprofile.id(), container_id, slot) else {
            return Ok(Err("menu slot has no plugin container backing".to_owned()));
        };
        let persistence_error = {
            let mut container = binding.container.lock();
            if binding.slot >= container.get_container_size() {
                return Ok(Err("menu slot backing index is out of range".to_owned()));
            }
            container.set_item(binding.slot, item);
            container.set_changed();
            container.take_persistence_error()
        };
        if let Some(error) = persistence_error {
            return Ok(Err(format!("could not persist menu item: {error}")));
        }
        player.broadcast_inventory_changes();
        Ok(Ok(()))
    }

    fn new_menu_builder(
        &mut self,
        player: Resource<crate::linker::PlayerRep>,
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
}

impl menu::HostContainer for PluginState {
    fn size(&mut self, container: Resource<MenuContainer>) -> wasmtime::Result<u32> {
        let container = self.resources.table.get(&container)?;
        u32::try_from(container.lock().get_container_size())
            .map_err(|_| wasmtime::Error::msg("container size exceeds the WIT u32 range"))
    }

    fn get(
        &mut self,
        container: Resource<MenuContainer>,
        slot: u32,
    ) -> wasmtime::Result<Result<Option<crate::linker::host::plugin_sdk::data::ItemStack>, String>>
    {
        let Ok(slot) = usize::try_from(slot) else {
            return Ok(Err("container slot is out of range".to_owned()));
        };
        let container = self.resources.table.get(&container)?;
        let container = container.lock();
        if slot >= container.get_container_size() {
            return Ok(Err("container slot is out of range".to_owned()));
        }
        Ok(Ok(data::lower_item_stack(container.get_item(slot))))
    }

    fn set(
        &mut self,
        container: Resource<MenuContainer>,
        slot: u32,
        item: Option<crate::linker::host::plugin_sdk::data::ItemStack>,
    ) -> wasmtime::Result<Result<(), String>> {
        let item = match data::raise_item_stack(item) {
            Ok(item) => item,
            Err(error) => return Ok(Err(error)),
        };
        let Ok(slot) = usize::try_from(slot) else {
            return Ok(Err("container slot is out of range".to_owned()));
        };
        let container = self.resources.table.get(&container)?;
        let persistence_error = {
            let mut container = container.lock();
            if slot >= container.get_container_size() {
                return Ok(Err("container slot is out of range".to_owned()));
            }
            container.set_item(slot, item);
            container.set_changed();
            container.take_persistence_error()
        };
        match persistence_error {
            Some(error) => Ok(Err(format!("could not persist container: {error}"))),
            None => Ok(Ok(())),
        }
    }

    fn drop(&mut self, container: Resource<MenuContainer>) -> wasmtime::Result<()> {
        if container.owned() {
            self.resources.table.delete(container)?;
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
    fn drop(&mut self, handler: Resource<MenuHandlerRep>) -> wasmtime::Result<()> {
        if handler.owned() {
            self.resources.table.delete(handler)?;
        }
        Ok(())
    }
}

impl menu::HostMenuBuilder for PluginState {
    fn section(
        &mut self,
        builder: Resource<BuilderRep>,
        container: Resource<MenuContainer>,
        count: u32,
        kind: menu::SectionKind,
    ) -> wasmtime::Result<Result<Resource<SectionRep>, String>> {
        let container = Arc::clone(self.resources.table.get(&container)?);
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
        container: Resource<MenuContainer>,
        kind: menu::SectionKind,
    ) -> wasmtime::Result<Result<Resource<SectionRep>, String>> {
        let container = Arc::clone(self.resources.table.get(&container)?);
        let count = container.lock().get_container_size();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persistent_container_round_trips_empty_slots() {
        let directory = tempfile::tempdir().expect("temporary directory should be created");
        let path = directory.path().join("inventory.json");
        let mut container =
            PluginContainer::new(1, Some(path.clone())).expect("container should load");
        container.set_changed();

        let loaded = PluginContainer::new(1, Some(path)).expect("container should reload");
        assert!(loaded.get_item(0).is_empty());
    }

    #[test]
    fn container_sections_use_disjoint_backing_ranges() {
        let container = Arc::new(SyncMutex::new(
            PluginContainer::new(4, None).expect("container should be created"),
        ));
        let mut builder = BuilderRep {
            builder_id: 1,
            player: Weak::new(),
            rows: 1,
            operations: Vec::new(),
            sections: Vec::new(),
            container_offsets: HashMap::new(),
            routes: Vec::new(),
            handler_id: None,
            override_player_slots: false,
            slot_count: 0,
        };
        let first =
            add_container_section(&mut builder, Arc::clone(&container), 2, SectionKind::Normal)
                .expect("first section should fit");
        let second =
            add_container_section(&mut builder, Arc::clone(&container), 2, SectionKind::Normal)
                .expect("second section should fit");

        assert_eq!(first.binding.expect("container binding").slot, 0);
        assert_eq!(second.binding.expect("container binding").slot, 2);
        assert!(add_container_section(&mut builder, container, 1, SectionKind::Normal).is_err());
    }
}
