use std::sync::{OnceLock, Weak};

use text_components::TextComponent;
use wasmtime::{component::Resource, error::Context};

use crate::{
    linker::{
        PlayerRep, ServerRep,
        host::plugin_sdk::server::{self, HostServer},
    },
    plugin::PluginState,
};

pub static SERVER: OnceLock<Weak<steel_core::server::Server>> = OnceLock::new();

impl server::Host for PluginState {
    fn get_server(&mut self) -> wasmtime::Result<Resource<ServerRep>> {
        let server = SERVER
            .get()
            .context("no server set")?
            .upgrade()
            .context("server dropped")?;
        self.resources.table.push(server).map_err(Into::into)
    }
}

impl HostServer for PluginState {
    fn motd(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<String> {
        let server = self.resources.table.get(&this)?;
        Ok(server.config.motd.clone())
    }

    fn max_players(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<u32> {
        let server = self.resources.table.get(&this)?;
        Ok(server.config.max_players)
    }

    fn player_count(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<u32> {
        let server = self.resources.table.get(&this)?;
        Ok(server.player_count() as u32)
    }

    fn players(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<Vec<Resource<PlayerRep>>> {
        let server = self.resources.table.get(&this)?;
        let players = server.get_players();
        let mut mapped_players = Vec::with_capacity(players.len());
        for player in players {
            mapped_players.push(self.resources.table.push(player)?);
        }
        Ok(mapped_players)
    }

    fn player_by_name(
        &mut self,
        this: Resource<ServerRep>,
        name: String,
    ) -> wasmtime::Result<Option<Resource<PlayerRep>>> {
        let server = self.resources.table.get(&this)?;
        match server
            .get_players()
            .into_iter()
            .find(|player| player.gameprofile.name() == name)
        {
            Some(player) => {
                let player = self.resources.table.push(player)?;
                Ok(Some(player))
            }
            None => Ok(None),
        }
    }

    fn tick_count(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<u64> {
        let server = self.resources.table.get(&this)?;
        Ok(server.current_tick())
    }

    fn mspt(&mut self, this: Resource<ServerRep>) -> wasmtime::Result<f32> {
        let server = self.resources.table.get(&this)?;
        Ok(server.tick_rate_manager.read().get_average_mspt())
    }

    fn broadcast(
        &mut self,
        this: Resource<ServerRep>,
        message: Resource<TextComponent>,
    ) -> wasmtime::Result<()> {
        let server = self.resources.table.get(&this)?;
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
