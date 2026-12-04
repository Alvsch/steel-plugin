use std::{
    str::FromStr,
    sync::{Arc, OnceLock, Weak},
};

use steel_utils::Identifier;
use text_components::TextComponent;
use wasmtime::{component::Resource, error::Context};

use crate::{
    linker::{
        PlayerRep, ServerRep, WorldRep, data,
        host::plugin_sdk::{
            data::Uuid,
            server::{self, HostServer, VersionInfo},
        },
    },
    plugin::PluginState,
};

pub static SERVER: OnceLock<Weak<steel_core::server::Server>> = OnceLock::new();

fn upgrade_server(
    state: &PluginState,
    res: &Resource<ServerRep>,
) -> wasmtime::Result<Arc<steel_core::server::Server>> {
    state
        .resources
        .table
        .get(res)?
        .upgrade()
        .ok_or_else(|| wasmtime::Error::msg("server is no longer available"))
}

impl server::Host for PluginState {
    fn version(&mut self) -> wasmtime::Result<VersionInfo> {
        Ok(VersionInfo {
            minecraft: steel_utils::version::MINECRAFT_VERSION.to_string(),
            protocol: steel_core::plugin_api::CURRENT_MC_PROTOCOL,
            resource_pack: steel_utils::version::RESOURCE_PACK_VERSION.to_string(),
            data_pack: steel_utils::version::DATA_PACK_VERSION.to_string(),
            steel_version: steel_core::plugin_api::STEEL_VERSION.to_string(),
            steel_hash: steel_core::GIT_HASH_SHORT.to_string(),
        })
    }

    fn get_server(&mut self) -> wasmtime::Result<Resource<ServerRep>> {
        let server = SERVER
            .get()
            .context("no server set")?
            .upgrade()
            .context("server dropped")?;
        self.resources
            .table
            .push(Arc::downgrade(&server))
            .map_err(Into::into)
    }
}

impl HostServer for PluginState {
    fn motd(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<String> {
        let server = upgrade_server(self, &this)?;
        Ok(server.config.motd.clone())
    }

    fn max_players(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<u32> {
        let server = upgrade_server(self, &this)?;
        Ok(server.config.max_players)
    }

    fn player_count(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<u32> {
        let server = upgrade_server(self, &this)?;
        Ok(server.player_count() as u32)
    }

    fn players(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<Vec<Resource<PlayerRep>>> {
        let server = upgrade_server(self, &this)?;
        let players = server.get_players();
        let mut mapped_players = Vec::with_capacity(players.len());
        for player in players {
            mapped_players.push(self.resources.table.push(Arc::downgrade(&player))?);
        }
        Ok(mapped_players)
    }

    fn player_by_uuid(
        &mut self,
        this: Resource<ServerRep>,
        uuid: Uuid,
    ) -> wasmtime::Result<Option<Resource<PlayerRep>>> {
        let uuid = data::raise_uuid(uuid);
        let player = upgrade_server(self, &this)?
            .get_players()
            .into_iter()
            .find(|player| player.gameprofile.id() == uuid);

        Ok(player
            .map(|player| self.resources.table.push(Arc::downgrade(&player)))
            .transpose()?)
    }

    fn player_by_name(
        &mut self,
        this: Resource<ServerRep>,
        name: String,
    ) -> wasmtime::Result<Option<Resource<PlayerRep>>> {
        let server = upgrade_server(self, &this)?;
        match server
            .get_players()
            .into_iter()
            .find(|player| player.gameprofile.name() == name)
        {
            Some(player) => {
                let player = self.resources.table.push(Arc::downgrade(&player))?;
                Ok(Some(player))
            }
            None => Ok(None),
        }
    }

    fn worlds(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<Vec<Resource<WorldRep>>> {
        let server = upgrade_server(self, &this)?;
        let worlds = server
            .worlds
            .values()
            .map(Arc::downgrade)
            .collect::<Vec<_>>();
        let mut mapped_worlds = Vec::with_capacity(worlds.len());
        for world in worlds {
            mapped_worlds.push(self.resources.table.push(world)?);
        }
        Ok(mapped_worlds)
    }

    fn world_by_key(
        &mut self,
        this: Resource<ServerRep>,
        key: String,
    ) -> wasmtime::Result<Option<Resource<WorldRep>>> {
        let Ok(key) = Identifier::from_str(&key) else {
            return Ok(None);
        };
        let world = upgrade_server(self, &this)?
            .worlds
            .get(&key)
            .map(Arc::downgrade);

        Ok(world
            .map(|world| self.resources.table.push(world))
            .transpose()?)
    }

    fn tick_count(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<u64> {
        let server = upgrade_server(self, &this)?;
        Ok(server.current_tick())
    }

    fn mspt(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<f32> {
        let server = upgrade_server(self, &this)?;
        Ok(server.tick_rate_manager.read().get_average_mspt())
    }

    fn broadcast(
        &mut self,
        this: Resource<ServerRep>,
        message: Resource<TextComponent>,
    ) -> wasmtime::Result<()> {
        let server = upgrade_server(self, &this)?;
        let message = self.resources.table.get(&message)?;
        server.broadcast_system_chat(message, None);
        Ok(())
    }

    fn drop(&mut self, rep: Resource<ServerRep>) -> wasmtime::Result<()> {
        if rep.owned() {
            self.resources.table.delete(rep)?;
        }
        Ok(())
    }
}
