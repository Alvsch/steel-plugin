use std::{str::FromStr, sync::Arc};

use steel_protocol::packets::game::{CGameEvent, GameEventType};
use steel_registry::{REGISTRY, RegistryExt};
use steel_utils::{
    BlockPos, BlockStateId, ChunkPos, Identifier,
    types::{Difficulty, UpdateFlags},
};
use wasmtime::component::Resource;

use crate::linker::{
    BlockStateRep, ChunkRep, WorldRep,
    host::plugin_sdk::{
        data::{BlockPos as WitBlockPos, ChunkPos as WitChunkPos},
        world::{self, BlockStateError, HostBlockState, HostChunk, HostWorld},
    },
};
use crate::plugin::PluginState;

fn upgrade_world(
    state: &PluginState,
    res: &Resource<WorldRep>,
) -> wasmtime::Result<Arc<steel_core::world::World>> {
    state
        .resources
        .table
        .get(res)?
        .upgrade()
        .ok_or_else(|| wasmtime::Error::msg("world is no longer available"))
}

const fn block_pos(pos: WitBlockPos) -> BlockPos {
    BlockPos::new(pos.x, pos.y, pos.z)
}

const fn wit_block_pos(pos: BlockPos) -> WitBlockPos {
    WitBlockPos {
        x: pos.x(),
        y: pos.y(),
        z: pos.z(),
    }
}

const fn chunk_pos(pos: WitChunkPos) -> ChunkPos {
    ChunkPos::new(pos.x, pos.z)
}

const fn wit_chunk_pos(pos: ChunkPos) -> WitChunkPos {
    WitChunkPos {
        x: pos.0.x,
        z: pos.0.y,
    }
}

fn parse_block_state(input: &str) -> Result<BlockStateId, BlockStateError> {
    let (key, properties) = match input.split_once('[') {
        Some((key, rest)) if rest.ends_with(']') => {
            let properties = &rest[..rest.len() - 1];
            let mut parsed = Vec::new();
            if !properties.is_empty() {
                for property in properties.split(',') {
                    let Some((name, value)) = property.split_once('=') else {
                        return Err(BlockStateError::InvalidProperty(property.to_owned()));
                    };
                    if name.is_empty() || value.is_empty() {
                        return Err(BlockStateError::InvalidProperty(property.to_owned()));
                    }
                    parsed.push((name, value));
                }
            }
            (key, parsed)
        }
        Some(_) => return Err(BlockStateError::InvalidProperty(input.to_owned())),
        None => (input, Vec::new()),
    };

    let key =
        Identifier::from_str(key).map_err(|_| BlockStateError::UnknownBlock(key.to_owned()))?;
    let Some(block) = REGISTRY.blocks.by_key(&key) else {
        return Err(BlockStateError::UnknownBlock(key.to_string()));
    };
    let invalid_properties = properties
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect::<Vec<_>>()
        .join(",");
    REGISTRY
        .blocks
        .state_id_from_block_defaulted_properties(block, properties)
        .ok_or(BlockStateError::InvalidProperty(invalid_properties))
}

impl world::Host for PluginState {}

impl HostBlockState for PluginState {
    fn parse(
        &mut self,
        input: String,
    ) -> wasmtime::Result<Result<Resource<BlockStateRep>, BlockStateError>> {
        let state = match parse_block_state(&input) {
            Ok(state) => state,
            Err(error) => return Ok(Err(error)),
        };
        Ok(Ok(self.resources.table.push(state)?))
    }

    fn default_state(&mut self, this: Resource<BlockStateRep>) -> wasmtime::Result<u16> {
        let state = *self.resources.table.get(&this)?;
        let block = REGISTRY
            .blocks
            .by_state_id(state)
            .ok_or_else(|| wasmtime::Error::msg("invalid block-state resource"))?;
        Ok(block.default_state().0)
    }

    fn block(&mut self, this: Resource<BlockStateRep>) -> wasmtime::Result<String> {
        let state = *self.resources.table.get(&this)?;
        let block = REGISTRY
            .blocks
            .by_state_id(state)
            .ok_or_else(|| wasmtime::Error::msg("invalid block-state resource"))?;
        Ok(block.key.to_string())
    }

    fn is_air(&mut self, this: Resource<BlockStateRep>) -> wasmtime::Result<bool> {
        let state = *self.resources.table.get(&this)?;
        REGISTRY
            .blocks
            .get_ticking_metadata(state)
            .map(steel_registry::blocks::BlockStateTickingMetadata::is_air)
            .ok_or_else(|| wasmtime::Error::msg("invalid block-state resource"))
    }

    fn property(
        &mut self,
        this: Resource<BlockStateRep>,
        name: String,
    ) -> wasmtime::Result<Option<String>> {
        let state = *self.resources.table.get(&this)?;
        let _ = REGISTRY
            .blocks
            .by_state_id(state)
            .ok_or_else(|| wasmtime::Error::msg("invalid block-state resource"))?;
        Ok(REGISTRY
            .blocks
            .get_property_str(state, &name)
            .map(str::to_owned))
    }

    fn properties(
        &mut self,
        this: Resource<BlockStateRep>,
    ) -> wasmtime::Result<Vec<(String, String)>> {
        let state = *self.resources.table.get(&this)?;
        let _ = REGISTRY
            .blocks
            .by_state_id(state)
            .ok_or_else(|| wasmtime::Error::msg("invalid block-state resource"))?;
        Ok(REGISTRY
            .blocks
            .properties(state)
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect())
    }

    fn with_property(
        &mut self,
        this: Resource<BlockStateRep>,
        name: String,
        value: String,
    ) -> wasmtime::Result<Result<Resource<BlockStateRep>, BlockStateError>> {
        let state = *self.resources.table.get(&this)?;
        let _ = REGISTRY
            .blocks
            .by_state_id(state)
            .ok_or_else(|| wasmtime::Error::msg("invalid block-state resource"))?;
        let Some(updated) = REGISTRY
            .blocks
            .try_set_property_by_name(state, &name, &value)
        else {
            return Ok(Err(BlockStateError::InvalidProperty(format!(
                "{name}={value}"
            ))));
        };
        Ok(Ok(self.resources.table.push(updated)?))
    }

    fn drop(&mut self, rep: Resource<BlockStateRep>) -> wasmtime::Result<()> {
        if rep.owned() {
            self.resources.table.delete(rep)?;
        }
        Ok(())
    }
}

impl HostChunk for PluginState {
    fn pos(&mut self, this: Resource<ChunkRep>) -> wasmtime::Result<WitChunkPos> {
        Ok(wit_chunk_pos(self.resources.table.get(&this)?.pos))
    }

    fn is_loaded(&mut self, this: Resource<ChunkRep>) -> wasmtime::Result<bool> {
        let chunk = self.resources.table.get(&this)?;
        let Some(world) = chunk.world.upgrade() else {
            return Ok(false);
        };
        Ok(world.chunk_map.with_full_chunk(chunk.pos, |_| ()).is_some())
    }

    fn get_block(
        &mut self,
        this: Resource<ChunkRep>,
        pos: WitBlockPos,
    ) -> wasmtime::Result<Resource<BlockStateRep>> {
        let chunk = self.resources.table.get(&this)?;
        let world = chunk
            .world
            .upgrade()
            .ok_or_else(|| wasmtime::Error::msg("world is no longer available"))?;
        let state = world.get_block_state(block_pos(pos));
        self.resources.table.push(state).map_err(Into::into)
    }

    fn drop(&mut self, rep: Resource<ChunkRep>) -> wasmtime::Result<()> {
        if rep.owned() {
            self.resources.table.delete(rep)?;
        }
        Ok(())
    }
}

impl HostWorld for PluginState {
    fn key(&mut self, this: Resource<WorldRep>) -> wasmtime::Result<String> {
        Ok(upgrade_world(self, &this)?.key.to_string())
    }

    fn dimension(&mut self, this: Resource<WorldRep>) -> wasmtime::Result<String> {
        Ok(upgrade_world(self, &this)?.dimension_type.key.to_string())
    }

    fn is_valid(&mut self, this: Resource<WorldRep>) -> wasmtime::Result<bool> {
        Ok(self.resources.table.get(&this)?.upgrade().is_some())
    }

    fn min_y(&mut self, this: Resource<WorldRep>) -> wasmtime::Result<i32> {
        Ok(upgrade_world(self, &this)?.get_min_y())
    }

    fn max_y(&mut self, this: Resource<WorldRep>) -> wasmtime::Result<i32> {
        Ok(upgrade_world(self, &this)?.get_max_y())
    }

    fn get_block(
        &mut self,
        this: Resource<WorldRep>,
        pos: WitBlockPos,
    ) -> wasmtime::Result<Resource<BlockStateRep>> {
        let state = upgrade_world(self, &this)?.get_block_state(block_pos(pos));
        self.resources.table.push(state).map_err(Into::into)
    }

    fn set_block(
        &mut self,
        this: Resource<WorldRep>,
        pos: WitBlockPos,
        state: Resource<BlockStateRep>,
        flags: world::SetBlockFlags,
    ) -> wasmtime::Result<()> {
        let world = upgrade_world(self, &this)?;
        let state = *self.resources.table.get(&state)?;
        if REGISTRY.blocks.by_state_id(state).is_none() {
            return Err(wasmtime::Error::msg("invalid block-state resource"));
        }
        let mut update_flags = UpdateFlags::empty();
        if flags.contains(world::SetBlockFlags::NOTIFY_NEIGHBORS) {
            update_flags |= UpdateFlags::UPDATE_NEIGHBORS;
        }
        if flags.contains(world::SetBlockFlags::UPDATE_CLIENTS) {
            update_flags |= UpdateFlags::UPDATE_CLIENTS;
        }
        if flags.contains(world::SetBlockFlags::SUPPRESS_DROPS) {
            update_flags |= UpdateFlags::UPDATE_SUPPRESS_DROPS;
        }
        if !world.set_block(block_pos(pos), state, update_flags) {
            return Err(wasmtime::Error::msg(
                "block could not be set (position invalid or chunk unavailable)",
            ));
        }
        Ok(())
    }

    fn is_chunk_loaded(
        &mut self,
        this: Resource<WorldRep>,
        pos: WitChunkPos,
    ) -> wasmtime::Result<bool> {
        let world = upgrade_world(self, &this)?;
        Ok(world
            .chunk_map
            .with_full_chunk(chunk_pos(pos), |_| ())
            .is_some())
    }

    fn get_chunk(
        &mut self,
        this: Resource<WorldRep>,
        pos: WitChunkPos,
    ) -> wasmtime::Result<Option<Resource<ChunkRep>>> {
        let world = upgrade_world(self, &this)?;
        let pos = chunk_pos(pos);
        if world.chunk_map.with_full_chunk(pos, |_| ()).is_none() {
            return Ok(None);
        }
        let chunk = ChunkRep {
            world: Arc::downgrade(&world),
            pos,
        };
        Ok(Some(self.resources.table.push(chunk)?))
    }

    fn game_time(&mut self, this: Resource<WorldRep>) -> wasmtime::Result<u64> {
        u64::try_from(upgrade_world(self, &this)?.game_time())
            .map_err(|_| wasmtime::Error::msg("game time is negative"))
    }

    fn day_time(&mut self, this: Resource<WorldRep>) -> wasmtime::Result<u64> {
        let game_time = upgrade_world(self, &this)?.game_time();
        Ok(game_time.rem_euclid(24_000) as u64)
    }

    fn set_day_time(&mut self, _this: Resource<WorldRep>, _ticks: u64) -> wasmtime::Result<()> {
        Err(wasmtime::Error::msg(
            "setting day time is not supported by the current Steel world API",
        ))
    }

    fn weather(&mut self, this: Resource<WorldRep>) -> wasmtime::Result<world::Weather> {
        let world = upgrade_world(self, &this)?;
        let level_data = world.level_data.read();
        Ok(if !level_data.is_raining() {
            world::Weather::Clear
        } else if level_data.is_thundering() {
            world::Weather::Thunder
        } else {
            world::Weather::Rain
        })
    }

    fn set_weather(
        &mut self,
        this: Resource<WorldRep>,
        weather: world::Weather,
        duration_ticks: Option<u32>,
    ) -> wasmtime::Result<()> {
        let world = upgrade_world(self, &this)?;
        let (raining, thundering) = match weather {
            world::Weather::Clear => (false, false),
            world::Weather::Rain => (true, false),
            world::Weather::Thunder => (true, true),
        };
        let duration = duration_ticks
            .map(i32::try_from)
            .transpose()
            .map_err(|_| wasmtime::Error::msg("weather duration exceeds the supported range"))?
            .unwrap_or(0);
        {
            let mut level_data = world.level_data.write();
            level_data.set_clear_weather_time(if raining { 0 } else { duration });
            level_data.set_rain_time(duration);
            level_data.set_thunder_time(duration);
            level_data.set_raining(raining);
            level_data.set_thundering(thundering);
        }
        let old_raining = {
            let mut current = world.weather.lock();
            let old = current.rain_level > 0.2;
            current.rain_level = if raining { 1.0 } else { 0.0 };
            current.thunder_level = if thundering { 1.0 } else { 0.0 };
            old
        };
        if old_raining != raining {
            world.broadcast_to_all(CGameEvent {
                event: if raining {
                    GameEventType::StartRaining
                } else {
                    GameEventType::StopRaining
                },
                data: 0.0,
            });
        }
        world.broadcast_to_all(CGameEvent {
            event: GameEventType::RainLevelChange,
            data: if raining { 1.0 } else { 0.0 },
        });
        world.broadcast_to_all(CGameEvent {
            event: GameEventType::ThunderLevelChange,
            data: if thundering { 1.0 } else { 0.0 },
        });
        Ok(())
    }

    fn spawn_pos(&mut self, this: Resource<WorldRep>) -> wasmtime::Result<WitBlockPos> {
        let world = upgrade_world(self, &this)?;
        Ok(wit_block_pos(world.level_data.read().data().spawn_pos()))
    }

    fn set_spawn_pos(
        &mut self,
        this: Resource<WorldRep>,
        pos: WitBlockPos,
    ) -> wasmtime::Result<()> {
        let world = upgrade_world(self, &this)?;
        world
            .level_data
            .write()
            .data_mut()
            .set_spawn_pos(block_pos(pos));
        Ok(())
    }

    fn difficulty(&mut self, this: Resource<WorldRep>) -> wasmtime::Result<world::Difficulty> {
        Ok(lower_difficulty(upgrade_world(self, &this)?.difficulty()))
    }

    fn set_difficulty(
        &mut self,
        this: Resource<WorldRep>,
        difficulty: world::Difficulty,
    ) -> wasmtime::Result<()> {
        let world = upgrade_world(self, &this)?;
        let difficulty = raise_difficulty(difficulty);
        let locked = {
            let mut level_data = world.level_data.write();
            level_data.data_mut().difficulty = difficulty;
            level_data.data().difficulty_locked
        };
        world.broadcast_to_all(steel_protocol::packets::game::CChangeDifficulty {
            difficulty,
            locked,
        });
        Ok(())
    }

    fn drop(&mut self, rep: Resource<WorldRep>) -> wasmtime::Result<()> {
        if rep.owned() {
            self.resources.table.delete(rep)?;
        }
        Ok(())
    }
}

const fn lower_difficulty(difficulty: Difficulty) -> world::Difficulty {
    match difficulty {
        Difficulty::Peaceful => world::Difficulty::Peaceful,
        Difficulty::Easy => world::Difficulty::Easy,
        Difficulty::Normal => world::Difficulty::Normal,
        Difficulty::Hard => world::Difficulty::Hard,
    }
}

const fn raise_difficulty(difficulty: world::Difficulty) -> Difficulty {
    match difficulty {
        world::Difficulty::Peaceful => Difficulty::Peaceful,
        world::Difficulty::Easy => Difficulty::Easy,
        world::Difficulty::Normal => Difficulty::Normal,
        world::Difficulty::Hard => Difficulty::Hard,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_state_parser_validates_blocks_and_properties() {
        steel_registry::init_vanilla_registry();

        assert!(parse_block_state("minecraft:stone").is_ok());
        assert!(matches!(
            parse_block_state("minecraft:steel_plugin_missing_block"),
            Err(BlockStateError::UnknownBlock(_))
        ));
        assert!(matches!(
            parse_block_state("minecraft:stone[facing=north]"),
            Err(BlockStateError::InvalidProperty(_))
        ));
    }
}
