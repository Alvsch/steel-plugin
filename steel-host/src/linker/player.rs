use glam::DVec3;
use std::str::FromStr;
use std::sync::Arc;
use steel_core::entity::{Entity, LivingEntity};
use steel_core::inventory::container::Container;
use steel_registry::sound_event::SoundEventHolder;
use steel_utils::{Identifier, types::GameType};
use wasmtime::component::Resource;

use crate::linker::host::plugin_sdk::data::{self as wit_data, Vector3};
use crate::linker::host::plugin_sdk::world::World;
use crate::linker::{
    data,
    host::plugin_sdk::{player, text_component},
};
use crate::plugin::PluginState;

fn upgrade_player(
    state: &PluginState,
    res: &Resource<player::Player>,
) -> wasmtime::Result<Arc<steel_core::player::Player>> {
    state
        .resources
        .table
        .get(res)?
        .upgrade()
        .ok_or_else(|| wasmtime::Error::msg("player is no longer available"))
}

impl player::Host for PluginState {}

impl player::HostPlayer for PluginState {
    fn uuid(&mut self, res: Resource<player::Player>) -> wasmtime::Result<wit_data::Uuid> {
        let player = upgrade_player(self, &res)?;
        Ok(data::lower_uuid(player.gameprofile.id()))
    }

    fn name(&mut self, res: Resource<player::Player>) -> wasmtime::Result<String> {
        let player = upgrade_player(self, &res)?;
        Ok(player.gameprofile.name().to_owned())
    }

    fn world(&mut self, res: Resource<player::Player>) -> wasmtime::Result<Resource<World>> {
        let player = upgrade_player(self, &res)?;
        self.resources
            .table
            .push(Arc::downgrade(&player.get_world()))
            .map_err(Into::into)
    }

    fn location(&mut self, res: Resource<player::Player>) -> wasmtime::Result<wit_data::Location> {
        let player = upgrade_player(self, &res)?;

        let world = player.get_world();
        let position = player.position();
        let (yaw, pitch) = player.rotation();
        Ok(wit_data::Location {
            world_key: world.key.to_string(),
            dimension: world.dimension_type.key.to_string(),
            position: wit_data::Vector3 {
                x: position.x,
                y: position.y,
                z: position.z,
            },
            rotation: wit_data::Rotation { yaw, pitch },
        })
    }

    fn gamemode(&mut self, res: Resource<player::Player>) -> wasmtime::Result<wit_data::GameMode> {
        let player = upgrade_player(self, &res)?;
        Ok(lower_game_mode(player.game_mode()))
    }

    fn set_gamemode(
        &mut self,
        res: Resource<player::Player>,
        mode: wit_data::GameMode,
    ) -> wasmtime::Result<()> {
        let player = upgrade_player(self, &res)?;
        let mode = raise_game_mode(mode);
        player.set_game_mode(mode);
        Ok(())
    }

    fn health(&mut self, res: Resource<player::Player>) -> wasmtime::Result<f32> {
        let player = upgrade_player(self, &res)?;
        Ok(player.get_health())
    }

    fn set_health(&mut self, res: Resource<player::Player>, value: f32) -> wasmtime::Result<()> {
        let player = upgrade_player(self, &res)?;
        if !value.is_finite() {
            return Err(wasmtime::Error::msg("health must be finite"));
        }
        player.set_health(value);
        Ok(())
    }

    fn food_level(&mut self, res: Resource<player::Player>) -> wasmtime::Result<u8> {
        let player = upgrade_player(self, &res)?;
        let food_level = player.food_data.lock().food_level;
        let food_level = u8::try_from(food_level)
            .map_err(|_| wasmtime::Error::msg("player food level is outside the WIT u8 range"))?;
        Ok(food_level)
    }

    fn set_food_level(&mut self, res: Resource<player::Player>, value: u8) -> wasmtime::Result<()> {
        let player = upgrade_player(self, &res)?;

        let mut food = player.food_data.lock();
        food.food_level = i32::from(value.min(20));
        food.saturation_level = food.saturation_level.min(food.food_level as f32);
        Ok(())
    }

    fn inventory_item(
        &mut self,
        res: Resource<player::Player>,
        slot: u32,
    ) -> wasmtime::Result<Result<Option<wit_data::ItemStack>, String>> {
        let player = upgrade_player(self, &res)?;
        let slot = usize::try_from(slot).map_err(|_| wasmtime::Error::msg("slot out of range"))?;
        let inventory = player.inventory.lock();
        if slot >= inventory.get_container_size() {
            return Ok(Err("player inventory slot is out of range".to_owned()));
        }
        Ok(Ok(data::lower_item_stack(inventory.get_item(slot))))
    }

    fn set_inventory_item(
        &mut self,
        res: Resource<player::Player>,
        slot: u32,
        item: Option<wit_data::ItemStack>,
    ) -> wasmtime::Result<Result<(), String>> {
        let player = upgrade_player(self, &res)?;
        let item = match data::raise_item_stack(item) {
            Ok(item) => item,
            Err(error) => return Ok(Err(error)),
        };

        let Ok(slot) = usize::try_from(slot) else {
            return Ok(Err("player inventory slot is out of range".to_owned()));
        };
        {
            let mut inventory = player.inventory.lock();
            if slot >= inventory.get_container_size() {
                return Ok(Err("player inventory slot is out of range".to_owned()));
            }
            inventory.set_item(slot, item);
        }
        Ok(Ok(()))
    }

    fn ender_chest_item(
        &mut self,
        res: Resource<player::Player>,
        slot: u32,
    ) -> wasmtime::Result<Result<Option<wit_data::ItemStack>, String>> {
        let player = upgrade_player(self, &res)?;
        let Ok(slot) = usize::try_from(slot) else {
            return Ok(Err("ender chest slot is out of range".to_owned()));
        };
        let inventory = player.ender_chest_inventory.lock();
        if slot >= inventory.get_container_size() {
            return Ok(Err("ender chest slot is out of range".to_owned()));
        }
        Ok(Ok(data::lower_item_stack(inventory.get_item(slot))))
    }

    fn set_ender_chest_item(
        &mut self,
        res: Resource<player::Player>,
        slot: u32,
        item: Option<wit_data::ItemStack>,
    ) -> wasmtime::Result<Result<(), String>> {
        let player = upgrade_player(self, &res)?;
        let item = match data::raise_item_stack(item) {
            Ok(item) => item,
            Err(error) => return Ok(Err(error)),
        };
        let Ok(slot) = usize::try_from(slot) else {
            return Ok(Err("ender chest slot is out of range".to_owned()));
        };
        {
            let mut inventory = player.ender_chest_inventory.lock();
            if slot >= inventory.get_container_size() {
                return Ok(Err("ender chest slot is out of range".to_owned()));
            }
            inventory.set_item(slot, item);
            inventory.set_changed();
        }
        Ok(Ok(()))
    }

    fn teleport(
        &mut self,
        res: Resource<player::Player>,
        to: wit_data::Location,
    ) -> wasmtime::Result<()> {
        let player = upgrade_player(self, &res)?;

        let world = player.get_world();
        if to.world_key != world.key.to_string()
            || to.dimension != world.dimension_type.key.to_string()
        {
            return Err(wasmtime::Error::msg(
                "teleporting to another world or dimension is not supported",
            ));
        }

        let position = player.position();
        let target = position
            .with_x(to.position.x)
            .with_y(to.position.y)
            .with_z(to.position.z);
        player
            .teleport(target, to.rotation.yaw, to.rotation.pitch)
            .map_err(|error| wasmtime::Error::msg(format!("teleport failed: {error:?}")))?;
        Ok(())
    }

    fn send_message(
        &mut self,
        res: Resource<player::Player>,
        text: Resource<text_component::TextComponent>,
    ) -> wasmtime::Result<()> {
        let player = upgrade_player(self, &res)?;
        let text = self.resources.table.get(&text)?;
        player.send_message(text);
        Ok(())
    }

    fn kick(
        &mut self,
        res: Resource<player::Player>,
        reason: Resource<text_component::TextComponent>,
    ) -> wasmtime::Result<()> {
        let player = upgrade_player(self, &res)?;
        let reason = self.resources.table.get(&reason)?.clone();
        player.disconnect(reason);
        Ok(())
    }

    fn play_sound(
        &mut self,
        res: Resource<player::Player>,
        sound: String,
        volume: f32,
        pitch: f32,
    ) -> wasmtime::Result<()> {
        let player = upgrade_player(self, &res)?;
        if !volume.is_finite() || volume < 0.0 || !pitch.is_finite() || pitch < 0.0 {
            return Err(wasmtime::Error::msg(
                "sound volume and pitch must be finite and non-negative",
            ));
        }
        let sound_id =
            Identifier::from_str(&sound).map_err(|error| wasmtime::Error::msg(error.to_owned()))?;

        let world = player.get_world();
        let sound = SoundEventHolder::Direct {
            sound_id,
            fixed_range: None,
        };
        world.play_sound_to_players(
            &sound,
            steel_protocol::packets::game::SoundSource::Master,
            player.position(),
            volume,
            pitch,
            0.0,
            std::slice::from_ref(&player),
        );
        Ok(())
    }

    fn play_sound_at(
        &mut self,
        res: Resource<player::Player>,
        sound: String,
        position: Vector3,
        volume: f32,
        pitch: f32,
    ) -> wasmtime::Result<()> {
        let player = upgrade_player(self, &res)?;
        if !volume.is_finite() || volume < 0.0 || !pitch.is_finite() || pitch < 0.0 {
            return Err(wasmtime::Error::msg(
                "sound volume and pitch must be finite and non-negative",
            ));
        }
        let sound_id =
            Identifier::from_str(&sound).map_err(|error| wasmtime::Error::msg(error.to_owned()))?;

        let world = player.get_world();
        let sound = SoundEventHolder::Direct {
            sound_id,
            fixed_range: None,
        };
        world.play_sound_to_players(
            &sound,
            steel_protocol::packets::game::SoundSource::Master,
            raise_pos(position),
            volume,
            pitch,
            0.0,
            std::slice::from_ref(&player),
        );
        Ok(())
    }

    fn drop(&mut self, res: Resource<player::Player>) -> wasmtime::Result<()> {
        if res.owned() {
            self.resources.table.delete(res)?;
        }
        Ok(())
    }
}

const fn lower_game_mode(mode: GameType) -> wit_data::GameMode {
    match mode {
        GameType::Survival => wit_data::GameMode::Survival,
        GameType::Creative => wit_data::GameMode::Creative,
        GameType::Adventure => wit_data::GameMode::Adventure,
        GameType::Spectator => wit_data::GameMode::Spectator,
    }
}

const fn raise_pos(pos: wit_data::Vector3) -> DVec3 {
    DVec3::new(pos.x, pos.y, pos.z)
}

const fn raise_game_mode(mode: wit_data::GameMode) -> GameType {
    match mode {
        wit_data::GameMode::Survival => GameType::Survival,
        wit_data::GameMode::Creative => GameType::Creative,
        wit_data::GameMode::Adventure => GameType::Adventure,
        wit_data::GameMode::Spectator => GameType::Spectator,
    }
}
