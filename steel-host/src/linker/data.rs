use crate::linker::host::plugin_sdk;

pub const fn raise_uuid(uuid: plugin_sdk::data::Uuid) -> uuid::Uuid {
    uuid::Uuid::from_u64_pair(uuid.hi, uuid.lo)
}

pub const fn lower_uuid(uuid: uuid::Uuid) -> plugin_sdk::data::Uuid {
    let (hi, lo) = uuid.as_u64_pair();
    plugin_sdk::data::Uuid { hi, lo }
}
