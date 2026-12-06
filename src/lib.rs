//! Zip mods for Pumpkin and Melon: manifest, rustc of `src/` or prebuilt
//! libs per OS/Arch, C ABI intake. Does not rebuild Pumpkin.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

#[cfg(feature = "host")]
pub mod activate;
pub mod cabi;
pub mod config;
pub mod deps;
pub mod error;
pub mod installed;
pub mod live;
pub mod manifest;
pub mod pack;
pub mod prepare;
pub mod sdk;
pub mod target;
pub mod wit;

#[cfg(feature = "host")]
pub use activate::{activate, register_data};
pub use cabi::{
    CFG_MISSING, CFG_NULL, CFG_OK, CFG_TOO_SMALL, CFG_WRONG_TYPE, HostVTable, INIT_ABI_MISMATCH, INIT_NULL_HOST, INIT_OK, INIT_REGISTER_FAILED, MAX_ABI_STRING,
    MAX_LOG, PUMPKIN_MOD_ABI, REG_DUPLICATE, REG_EMPTY_ID, REG_NULL, REG_OK, REG_TOO_LONG,
    RegisteredBlock, load_native, registered_blocks,
};
pub use error::ModError;
pub use installed::{InstalledMod, installed_mods};
pub use config::{CONFIG_SCHEMA, ConfigError, ConfigSchema, values_path};
pub use deps::Problem;
pub use manifest::{
    Ai, Dependency, HOST_API, Manifest, ManifestError, ModInfo, ModsState, Native, Origin,
    OriginKind, Permission, Provides, Side, WasmModules,
};
pub use pack::{PackStep, compile_crate, default_targets, pack_dir};
pub use prepare::{
    PrepareEvent, PrepareOpts, PrepareReport, PreparedMod, PreparedWasm, TimedStep, content_issues, extracted_mods, list_mods,
    prepare, save_state,
};
pub use target::{
    CompilePlan, TARGETS, cargo_target_var, compile_plan, host_triple, lib_file_name, min_rustc,
    resolve_target, rustc_version,
};
