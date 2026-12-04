#![recursion_limit = "256"]

mod engine;
mod error;
mod host;
mod linker;
mod plugin;
mod state;
mod utils;

pub use crate::error::{PluginContractError, PluginError};
pub use crate::host::{ServerAlreadyBound, WasmHost};
pub use crate::plugin::{Plugin, PluginHandle, PluginStatus};
pub use crate::utils::discover::{DiscoveredPlugin, discover_plugins};
pub use steel_core::command::CommandRegistration as Command;
pub use wasmtime::{
    Cache as WasmtimeCache, CacheConfig as WasmtimeCacheConfig, Config as WasmtimeConfig,
};
