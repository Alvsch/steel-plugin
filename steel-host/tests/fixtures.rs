#![allow(unused)]
use std::path::PathBuf;

use anyhow::{Context, bail};
use tempfile::TempDir;
use tokio::fs::{copy, create_dir_all};

const FIXTURE_WASM_FILES: [&str; 5] = [
    "command_plugin.wasm",
    "consumer_plugin.wasm",
    "inventory_plugin.wasm",
    "provider_plugin.wasm",
    "listening_plugin.wasm",
];

pub struct FixtureLayout {
    _temp: TempDir,
    pub plugin: PathBuf,
    pub data: PathBuf,
}

#[must_use]
pub fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("steel-host should be under the workspace root")
        .to_path_buf()
}

pub fn setup_layout() -> anyhow::Result<FixtureLayout> {
    let temp_dir = TempDir::new().context("failed to create temporary directory")?;
    let root = temp_dir.path().to_path_buf();
    let plugin_dir = root.join("plugins");
    let data_dir = root.join("data");

    std::fs::create_dir_all(&plugin_dir).context("failed to create plugin fixture directory")?;
    std::fs::create_dir_all(&data_dir).context("failed to create plugin data directory")?;

    let artifact_dir = workspace_root().join("target/wasm32-wasip2/profiling");
    for file_name in FIXTURE_WASM_FILES {
        let src = artifact_dir.join(file_name);
        if !src.exists() {
            bail!(
                "missing wasm fixture at '{}'; run `just build-plugin` before integration tests",
                src.display()
            );
        }

        let dst = plugin_dir.join(file_name);
        println!("{}", dst.display());
        std::fs::copy(&src, &dst).with_context(|| {
            format!(
                "failed to copy wasm fixture from '{}' to '{}'",
                src.display(),
                dst.display()
            )
        })?;
    }

    Ok(FixtureLayout {
        _temp: temp_dir,
        plugin: plugin_dir,
        data: data_dir,
    })
}
