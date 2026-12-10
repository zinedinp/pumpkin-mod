//! The sequential bindgen on pumpkin-mod's own worlds (`wit/client`, `wit/server`), configured as
//! the hosts configure it: the bindings must compile and load nothing from a missing library.
#![expect(
    clippy::unimplemented,
    reason = "the hosts here only satisfy the import traits; no library runs to call them"
)]

use std::path::Path;

/// Melon's client modules: `mod-client:module/module`, imports plain.
mod client {
    wasmtime::component::bindgen!({
        path: "../wit/client",
        world: "mod-client:module/module",
        exports: { default: async | store | trappable },
    });

    pub mod native {
        pumpkin_mod_native::bindgen!({
            path: "../wit/client",
            world: "mod-client:module/module",
            store_data: super::HostState,
        });
    }

    pub struct HostState;

    mod mod_client_config_config {
        use super::mod_client::config::config::*;

        impl Host for super::HostState {
            fn get(&mut self, _id: String) -> Option<Value> {
                unimplemented!()
            }
            fn set(&mut self, _id: String, _value: Value) -> Result<(), String> {
                unimplemented!()
            }
        }
    }

    mod mod_client_gui_text {
        use super::mod_client::gui::text::*;

        impl Host for super::HostState {
            fn width(&mut self, _text: String) -> f32 {
                unimplemented!()
            }
            fn translate(&mut self, _key: String, _args: Vec<String>) -> String {
                unimplemented!()
            }
            fn language(&mut self) -> String {
                unimplemented!()
            }
        }
    }

    mod mod_client_gui_text_field {
        use super::mod_client::gui::text_field::*;

        impl Host for super::HostState {
            fn create(&mut self, _spec: FieldSpec) -> u32 {
                unimplemented!()
            }
            fn remove(&mut self, _field: u32) {
                unimplemented!()
            }
            fn value(&mut self, _field: u32) -> String {
                unimplemented!()
            }
            fn set_value(&mut self, _field: u32, _value: String) {
                unimplemented!()
            }
            fn focus(&mut self, _field: u32, _focused: bool) {
                unimplemented!()
            }
            fn set_color(&mut self, _field: u32, _color: u32) {
                unimplemented!()
            }
            fn set_hint(&mut self, _field: u32, _hint: String) {
                unimplemented!()
            }
        }
    }

    mod mod_client_gui_menu {
        use super::mod_client::gui::menu::*;

        impl Host for super::HostState {
            fn current(&mut self) -> Option<MenuInfo> {
                unimplemented!()
            }
            fn slots(&mut self) -> Vec<ItemStack> {
                unimplemented!()
            }
        }
    }

    mod mod_client_gui_key_mappings {
        use super::mod_client::gui::key_mappings::*;

        impl Host for super::HostState {
            fn bound_key(&mut self, _name: String) -> Option<String> {
                unimplemented!()
            }
        }
    }

    mod mod_client_gui_panel {
        use super::mod_client::gui::panel::*;

        impl Host for super::HostState {
            fn set(&mut self, _layer: Layer, _content: Content) {
                unimplemented!()
            }
            fn clear(&mut self, _layer: Layer) {
                unimplemented!()
            }
        }
    }

    mod mod_client_items_catalog {
        use super::mod_client::items::catalog::*;

        impl Host for super::HostState {
            fn revision(&mut self) -> u64 {
                unimplemented!()
            }
            fn entries(&mut self) -> Vec<Entry> {
                unimplemented!()
            }
            fn display_name(&mut self, _stack: ItemStack) -> String {
                unimplemented!()
            }
        }
    }

    mod mod_client_items_icons {
        use super::mod_client::items::icons::*;

        impl Host for super::HostState {
            fn warm(&mut self, _stacks: Vec<ItemStack>) {
                unimplemented!()
            }
        }
    }

    mod mod_client_loot_loot_tables {
        use super::mod_client::loot::loot_tables::*;

        impl Host for super::HostState {
            fn tables(&mut self) -> Vec<Table> {
                unimplemented!()
            }
        }
    }

    mod mod_client_mods_data {
        use super::mod_client::mods::data::*;

        impl Host for super::HostState {
            fn files(&mut self, _kind: String) -> Vec<DataFile> {
                unimplemented!()
            }
        }
    }

    mod mod_client_player_inventory {
        use super::mod_client::player::inventory::*;

        impl Host for super::HostState {
            fn main(&mut self) -> Vec<ItemStack> {
                unimplemented!()
            }
            fn mode(&mut self) -> GameMode {
                unimplemented!()
            }
            fn has_command(&mut self, _name: String) -> bool {
                unimplemented!()
            }
        }
    }

    mod mod_client_player_actions {
        use super::mod_client::player::actions::*;

        impl Host for super::HostState {
            fn place_recipe(
                &mut self,
                _container: u32,
                _recipe: u32,
                _max: bool,
            ) -> Result<(), String> {
                unimplemented!()
            }
            fn ghost(&mut self, _container: u32, _slots: Vec<GhostSlot>) {
                unimplemented!()
            }
            fn creative_slot(&mut self, _slot: u32, _stack: ItemStack) -> Result<(), String> {
                unimplemented!()
            }
            fn carry(&mut self, _stack: ItemStack) -> Result<(), String> {
                unimplemented!()
            }
            fn open_config(&mut self) -> Result<(), String> {
                unimplemented!()
            }
            fn command(&mut self, _command: String) -> Result<(), String> {
                unimplemented!()
            }
            fn sound(&mut self, _id: String) {
                unimplemented!()
            }
        }
    }

    mod mod_client_recipes_registry {
        use super::mod_client::recipes::registry::*;

        impl Host for super::HostState {
            fn revision(&mut self) -> u64 {
                unimplemented!()
            }
            fn all(&mut self) -> Vec<Recipe> {
                unimplemented!()
            }
        }
    }

    mod mod_client_recipes_item_uses {
        use super::mod_client::recipes::item_uses::*;

        impl Host for super::HostState {
            fn fuels(&mut self) -> Vec<Fuel> {
                unimplemented!()
            }
            fn compostables(&mut self) -> Vec<Compostable> {
                unimplemented!()
            }
            fn anvil(&mut self) -> Vec<StationUse> {
                unimplemented!()
            }
            fn grindstone(&mut self) -> Vec<StationUse> {
                unimplemented!()
            }
        }
    }

    mod mod_client_trading_trades {
        use super::mod_client::trading::trades::*;

        impl Host for super::HostState {
            fn offers(&mut self) -> Vec<Offer> {
                unimplemented!()
            }
        }
    }

    mod mod_client_world_generation_ore_generation {
        use super::mod_client::world_generation::ore_generation::*;

        impl Host for super::HostState {
            fn ores(&mut self) -> Vec<Ore> {
                unimplemented!()
            }
        }
    }
}

/// Pumpkin's server modules: `mod-server:module/module`, imports trappable.
mod server {
    wasmtime::component::bindgen!({
        path: "../wit/server",
        world: "mod-server:module/module",
        imports: { default: trappable },
        exports: { default: async | store | trappable },
    });

    pub mod native {
        pumpkin_mod_native::bindgen!({
            path: "../wit/server",
            world: "mod-server:module/module",
            store_data: super::HostState,
            imports: { default: trappable },
        });
    }

    pub struct HostState;

    mod mod_server_config_config {
        use super::mod_server::config::config::*;

        impl Host for super::HostState {
            fn get(&mut self, _id: String) -> wasmtime::Result<Option<Value>> {
                unimplemented!()
            }
        }
    }
}

/// The look panel export next to a server module: no imports.
mod look_provider {
    wasmtime::component::bindgen!({
        path: "../wit/server",
        world: "mod-server:module/look-provider",
        imports: { default: trappable },
        exports: { default: async | store | trappable },
    });

    pub mod native {
        pumpkin_mod_native::bindgen!({
            path: "../wit/server",
            world: "mod-server:module/look-provider",
            store_data: super::HostState,
            imports: { default: trappable },
        });
    }

    pub struct HostState;
}

/// A small world with imported resources, owned and borrowed, in imports and exports.
mod resources {
    wasmtime::component::bindgen!({
        path: "tests/wit/resources",
        world: "test:resources/host",
        imports: { default: trappable },
        exports: { default: async | store | trappable },
        with: { "test:resources/things.thing": HostedThing },
    });

    /// The host's side of `thing`.
    pub struct HostedThing;

    pub mod native {
        pumpkin_mod_native::bindgen!({
            path: "tests/wit/resources",
            world: "test:resources/host",
            store_data: super::HostState,
            imports: { default: trappable },
        });
    }

    pub struct HostState;

    mod things {
        use super::HostedThing;
        use super::test::resources::things::{Host, HostThing};
        use wasmtime::component::Resource;

        impl HostThing for super::HostState {
            fn new(&mut self, _n: u32) -> wasmtime::Result<Resource<HostedThing>> {
                unimplemented!()
            }
            fn get(&mut self, _self_: Resource<HostedThing>) -> wasmtime::Result<u32> {
                unimplemented!()
            }
            fn merge(
                &mut self,
                _a: Resource<HostedThing>,
                _b: Resource<HostedThing>,
            ) -> wasmtime::Result<Resource<HostedThing>> {
                unimplemented!()
            }
            fn drop(&mut self, _rep: Resource<HostedThing>) -> wasmtime::Result<()> {
                unimplemented!()
            }
        }

        impl Host for super::HostState {
            fn make(&mut self, _n: u32) -> wasmtime::Result<Resource<HostedThing>> {
                unimplemented!()
            }
            fn peek(&mut self, _t: Resource<HostedThing>) -> wasmtime::Result<u32> {
                unimplemented!()
            }
            fn all(&mut self) -> wasmtime::Result<Vec<Resource<HostedThing>>> {
                unimplemented!()
            }
        }
    }
}

const MISSING: &str = "/nonexistent/pumpkin-mod-native/module.so";

#[test]
fn client_module_reports_a_missing_library() {
    // SAFETY: the path does not exist, so no library code runs.
    let loaded = unsafe { client::native::Module::new(Path::new(MISSING)) };
    assert!(loaded.is_err_and(|e| e.to_string().contains("failed to load native WIT library")));
}

#[test]
fn server_module_reports_a_missing_library() {
    // SAFETY: the path does not exist, so no library code runs.
    let loaded = unsafe { server::native::Module::new(Path::new(MISSING)) };
    assert!(loaded.is_err_and(|e| e.to_string().contains("failed to load native WIT library")));
}

#[test]
fn resources_world_reports_a_missing_library() {
    // SAFETY: the path does not exist, so no library code runs.
    let loaded = unsafe { resources::native::Host::new(Path::new(MISSING)) };
    assert!(loaded.is_err_and(|e| e.to_string().contains("failed to load native WIT library")));
}

#[test]
fn look_provider_reports_a_missing_library() {
    // SAFETY: the path does not exist, so no library code runs.
    let loaded = unsafe { look_provider::native::LookProvider::new(Path::new(MISSING)) };
    assert!(loaded.is_err_and(|e| e.to_string().contains("failed to load native WIT library")));
}
