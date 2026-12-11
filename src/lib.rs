//! Zip mods for Pumpkin and Melon: manifest, dependencies, and each module
//! of a mod built or picked for this host (a WASM component, or a native
//! WIT library per OS/Arch). Does not rebuild Pumpkin.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

#[cfg(feature = "host")]
pub mod activate;
pub mod channel;
pub mod config;
pub mod deps;
pub mod error;
pub mod installed;
pub mod live;
pub mod manifest;
pub mod pack;
pub mod prepare;
pub mod proto;
#[cfg(feature = "host")]
pub mod registry;
pub mod sdk;
#[cfg(feature = "host")]
pub mod server;
pub mod target;
pub mod wit;

#[cfg(feature = "host")]
pub use activate::{activate, register_data};
pub use config::{CONFIG_SCHEMA, ConfigError, ConfigSchema, values_path};
pub use deps::Problem;
pub use error::ModError;
pub use installed::{InstalledMod, installed_mods};
pub use manifest::{
    Ai, ClientNeed, Dependency, HOST_API, MODULES_API, Manifest, ManifestError, ModInfo, ModsState,
    ModuleKind, ModuleRef, Modules, Native, Origin, OriginKind, Permission, Provides, Side,
};
pub use pack::{PackStep, compile_crate, default_targets, pack_dir};
pub use prepare::{
    PrepareEvent, PrepareOpts, PrepareReport, PreparedMod, PreparedModule, TimedStep,
    content_issues, extracted_mods, list_mods, modules_of, prepare, save_state,
};
#[cfg(feature = "host")]
pub use server::{ModsConfig, prepare_server};
pub use target::{
    CompilePlan, TARGETS, cargo_target_var, compile_plan, host_triple, lib_file_name, min_rustc,
    resolve_target, rustc_version,
};
