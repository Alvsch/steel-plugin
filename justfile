build-plugin:
    cargo build -p command-plugin --target wasm32-wasip2 --profile profiling
    cargo build -p consumer-plugin --target wasm32-wasip2 --profile profiling
    cargo build -p inventory-plugin --target wasm32-wasip2 --profile profiling
    cargo build -p listening-plugin --target wasm32-wasip2 --profile profiling
    cargo build -p provider-plugin --target wasm32-wasip2 --profile profiling

build: build-plugin
    cargo build -p steel-host

fmt:
    cargo fmt

clippy:
    cargo clippy --workspace --all-targets

check:
    cargo check

test:
    cargo test -p steel-plugin-core
    cargo test -p steel-plugin-sdk
    cargo test -p steel-plugin-macros --lib
    cargo test -p steel-host --lib

test-integration: build-plugin
    cargo test -p steel-host --tests

test-lifecycle: build-plugin
    cargo test -p steel-host --test integration_plugin_lifecycle -- lifecycle_load_enable_disable_all_fixtures
