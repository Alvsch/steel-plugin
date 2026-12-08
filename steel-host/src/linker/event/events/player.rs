use std::str::FromStr;
use std::sync::Arc;

use steel_core::{
    level_data::RespawnData,
    plugin_api::event::player::{
        PlayerChatEvent, PlayerDeathEvent, PlayerGamemodeChangeEvent, PlayerInteractEntityEvent,
        PlayerInteractEvent, PlayerJoinEvent, PlayerLeaveEvent, PlayerLoadedEvent, PlayerMoveEvent,
        PlayerRespawnEvent, PlayerTeleportEvent,
    },
};
use steel_utils::{
    BlockPos, Direction, Identifier,
    types::{GameType, InteractionHand},
};
use text_components::TextComponent;

use crate::{
    linker::{
        data::{lower_item_stack, raise_item_stack},
        event::WasmEvent,
        host::plugin_sdk::event,
    },
    plugin::PluginResources,
};

const fn lower_position(x: f64, y: f64, z: f64) -> event::Vector3 {
    event::Vector3 { x, y, z }
}

const fn lower_rotation(rotation: (f32, f32)) -> event::Rotation {
    event::Rotation {
        yaw: rotation.0,
        pitch: rotation.1,
    }
}

const fn lower_game_mode(game_mode: GameType) -> event::GameMode {
    match game_mode {
        GameType::Survival => event::GameMode::Survival,
        GameType::Creative => event::GameMode::Creative,
        GameType::Adventure => event::GameMode::Adventure,
        GameType::Spectator => event::GameMode::Spectator,
    }
}

const fn raise_game_mode(game_mode: event::GameMode) -> GameType {
    match game_mode {
        event::GameMode::Survival => GameType::Survival,
        event::GameMode::Creative => GameType::Creative,
        event::GameMode::Adventure => GameType::Adventure,
        event::GameMode::Spectator => GameType::Spectator,
    }
}

const fn lower_hand(hand: InteractionHand) -> event::InteractionHand {
    match hand {
        InteractionHand::MainHand => event::InteractionHand::MainHand,
        InteractionHand::OffHand => event::InteractionHand::OffHand,
    }
}

const fn lower_direction(direction: Direction) -> event::Direction {
    match direction {
        Direction::Down => event::Direction::Down,
        Direction::Up => event::Direction::Up,
        Direction::North => event::Direction::North,
        Direction::South => event::Direction::South,
        Direction::West => event::Direction::West,
        Direction::East => event::Direction::East,
    }
}

impl WasmEvent for PlayerChatEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::PlayerChatEvent(event::PlayerChatEvent {
            player: resources.table.push(Arc::downgrade(self.player()))?,
            message: self.message.clone(),
            cancelled: self.cancelled,
        }))
    }

    fn raise(
        &mut self,
        _resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::PlayerChatEvent(returned) = returned else {
            return Ok(());
        };

        self.message = returned.message;
        self.cancelled = returned.cancelled;

        Ok(())
    }
}

impl WasmEvent for PlayerMoveEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::PlayerMoveEvent(event::PlayerMoveEvent {
            player: resources.table.push(Arc::downgrade(self.player()))?,
            start: {
                let from = self.from();
                lower_position(from.x, from.y, from.z)
            },
            to: lower_position(self.to.x, self.to.y, self.to.z),
            start_rotation: lower_rotation(self.starting_rotation()),
            to_rotation: lower_rotation(self.to_rotation),
            cancelled: self.cancelled,
        }))
    }

    fn raise(
        &mut self,
        _resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::PlayerMoveEvent(returned) = returned else {
            return Ok(());
        };

        self.to.x = returned.to.x;
        self.to.y = returned.to.y;
        self.to.z = returned.to.z;
        self.to_rotation = (returned.to_rotation.yaw, returned.to_rotation.pitch);
        self.cancelled = returned.cancelled;

        Ok(())
    }
}

impl WasmEvent for PlayerTeleportEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::PlayerTeleportEvent(
            event::PlayerTeleportEvent {
                player: resources.table.push(Arc::downgrade(self.player()))?,
                start: {
                    let from = self.from();
                    lower_position(from.x, from.y, from.z)
                },
                to: lower_position(self.to.x, self.to.y, self.to.z),
                start_rotation: lower_rotation(self.starting_rotation()),
                to_rotation: lower_rotation(self.to_rotation),
                cancelled: self.cancelled,
            },
        ))
    }

    fn raise(
        &mut self,
        _resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::PlayerTeleportEvent(returned) = returned else {
            return Ok(());
        };

        self.to.x = returned.to.x;
        self.to.y = returned.to.y;
        self.to.z = returned.to.z;
        self.to_rotation = (returned.to_rotation.yaw, returned.to_rotation.pitch);
        self.cancelled = returned.cancelled;

        Ok(())
    }
}

impl WasmEvent for PlayerInteractEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        let block_hit = self.block_hit.as_ref().map(|hit| event::BlockHitResult {
            location: lower_position(hit.location.x, hit.location.y, hit.location.z),
            direction: lower_direction(hit.direction),
            block_pos: super::block::lower_block_pos(hit.block_pos),
            miss: hit.miss,
            inside: hit.inside,
            world_border_hit: hit.world_border_hit,
        });

        Ok(event::Event::PlayerInteractEvent(
            event::PlayerInteractEvent {
                player: resources.table.push(Arc::downgrade(self.player()))?,
                hand: lower_hand(self.hand()),
                item: lower_item_stack(resources, &self.item)?,
                block_hit,
                cancelled: self.cancelled,
            },
        ))
    }

    fn raise(
        &mut self,
        resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::PlayerInteractEvent(returned) = returned else {
            return Ok(());
        };

        self.item = raise_item_stack(resources, returned.item)?;
        self.cancelled = returned.cancelled;

        Ok(())
    }
}

impl WasmEvent for PlayerInteractEntityEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        let uuid = self.entity.uuid().as_u128();

        Ok(event::Event::PlayerInteractEntityEvent(
            event::PlayerInteractEntityEvent {
                player: resources.table.push(Arc::downgrade(self.player()))?,
                entity: event::Uuid {
                    hi: (uuid >> 64) as u64,
                    lo: uuid as u64,
                },
                hand: lower_hand(self.hand()),
                item: lower_item_stack(resources, &self.item)?,
                cancelled: self.cancelled,
            },
        ))
    }

    fn raise(
        &mut self,
        resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::PlayerInteractEntityEvent(returned) = returned else {
            return Ok(());
        };

        self.item = raise_item_stack(resources, returned.item)?;
        self.cancelled = returned.cancelled;

        Ok(())
    }
}

impl WasmEvent for PlayerDeathEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        let death_message = self
            .death_message
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;

        Ok(event::Event::PlayerDeathEvent(event::PlayerDeathEvent {
            player: resources.table.push(Arc::downgrade(self.player()))?,
            death_message,
            keep_inventory: self.keep_inventory,
            drops: self
                .drops
                .iter()
                .map(|stack| lower_item_stack(resources, stack))
                .collect::<wasmtime::Result<Vec<_>>>()?,
            dropped_experience: self.dropped_experience,
        }))
    }

    fn raise(
        &mut self,
        resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::PlayerDeathEvent(returned) = returned else {
            return Ok(());
        };

        self.death_message = returned.death_message.map(|message| {
            serde_json::from_str(&message).unwrap_or_else(|error| {
                tracing::warn!(
                    %error,
                    "invalid death message returned by plugin; using plain text"
                );
                TextComponent::plain(message)
            })
        });

        self.keep_inventory = returned.keep_inventory;

        self.drops = returned
            .drops
            .into_iter()
            .map(|stack| raise_item_stack(resources, stack))
            .collect::<wasmtime::Result<Vec<_>>>()?;

        self.dropped_experience = returned.dropped_experience;

        Ok(())
    }
}

impl WasmEvent for PlayerRespawnEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        let pos = self.respawn_data.pos();

        Ok(event::Event::PlayerRespawnEvent(
            event::PlayerRespawnEvent {
                player: resources.table.push(Arc::downgrade(self.player()))?,
                world_key: self.world().key.to_string(),
                dimension: self.respawn_data.dimension().to_string(),
                pos: super::block::lower_block_pos(pos),
                yaw: self.respawn_data.yaw,
                pitch: self.respawn_data.pitch,
                forced: self.forced(),
            },
        ))
    }

    fn raise(
        &mut self,
        _resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::PlayerRespawnEvent(returned) = returned else {
            return Ok(());
        };

        let dimension = match Identifier::from_str(&returned.dimension) {
            Ok(dimension) => dimension,
            Err(error) => {
                tracing::warn!(
                    dimension = %returned.dimension,
                    %error,
                    "plugin returned an invalid respawn dimension"
                );
                self.respawn_data.dimension().clone()
            }
        };

        self.respawn_data = RespawnData::of(
            dimension,
            BlockPos::new(returned.pos.x, returned.pos.y, returned.pos.z),
            returned.yaw,
            returned.pitch,
        );

        Ok(())
    }
}

impl WasmEvent for PlayerGamemodeChangeEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::PlayerGamemodeChangeEvent(
            event::PlayerGamemodeChangeEvent {
                player: resources.table.push(Arc::downgrade(self.player()))?,
                current: lower_game_mode(self.from()),
                to: lower_game_mode(self.to),
                cancelled: self.cancelled,
            },
        ))
    }

    fn raise(
        &mut self,
        _resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::PlayerGamemodeChangeEvent(returned) = returned else {
            return Ok(());
        };

        self.to = raise_game_mode(returned.to);
        self.cancelled = returned.cancelled;

        Ok(())
    }
}

impl WasmEvent for PlayerJoinEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::PlayerJoinEvent(event::PlayerJoinEvent {
            player: resources.table.push(Arc::downgrade(self.player()))?,
            disconnect: None,
        }))
    }

    fn raise(
        &mut self,
        _resources: &mut PluginResources,
        returned: event::Event,
    ) -> wasmtime::Result<()> {
        let event::Event::PlayerJoinEvent(returned) = returned else {
            return Ok(());
        };

        if let Some(reason) = returned.disconnect {
            self.disconnect = Some(TextComponent::plain(reason));
        }

        Ok(())
    }
}

impl WasmEvent for PlayerLoadedEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::PlayerLoadedEvent(event::PlayerLoadedEvent {
            player: resources.table.push(Arc::downgrade(self.player()))?,
        }))
    }

    fn raise(
        &mut self,
        _resources: &mut PluginResources,
        _returned: event::Event,
    ) -> wasmtime::Result<()> {
        Ok(())
    }
}

impl WasmEvent for PlayerLeaveEvent {
    fn lower(&self, resources: &mut PluginResources) -> wasmtime::Result<event::Event> {
        Ok(event::Event::PlayerLeaveEvent(event::PlayerLeaveEvent {
            player: resources.table.push(Arc::downgrade(self.player()))?,
        }))
    }

    fn raise(
        &mut self,
        _resources: &mut PluginResources,
        _returned: event::Event,
    ) -> wasmtime::Result<()> {
        Ok(())
    }
}
