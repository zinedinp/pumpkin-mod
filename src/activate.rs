//! Puts prepared mods' data into the process: the block/item registry. One
//! path for Pumpkin and Melon, so both sides assign the same ids. Modules
//! (WASM or native) are loaded by the hosts' module runtimes, not here.
//!
//! Order is part of the protocol: the ids come from registration order,
//! every `data/<ns>/blocks/*.json` of all mods, sorted. Calling this again
//! (integrated server plus client in one process) changes nothing.
//!
//! Data files see the config values loaded before (`prepare` or
//! [`crate::live::load_all`]): `{"$config": "<option>"}` takes the value.

use crate::prepare::PreparedMod;
use pumpkin_data::mod_registry::load_extracted_dir;
use std::path::{Path, PathBuf};

/// Registers the JSON blocks of already extracted mod folders.
/// Repeating a folder is a no-op.
pub fn register_data(extracted: impl IntoIterator<Item = impl AsRef<Path>>) {
    pumpkin_data::mod_registry::set_json_hook(crate::live::resolve_file);
    for dir in extracted {
        load_extracted_dir(dir.as_ref());
    }
}

/// [`register_data`] for the folders of `mods`.
pub fn activate(mods: &[PreparedMod]) {
    let dirs: Vec<PathBuf> = mods.iter().map(|m| m.extracted.clone()).collect();
    register_data(&dirs);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_files_take_config_values() {
        let game = tempfile::tempdir().unwrap();
        let dir = game.path().join("mods/.cache/act_cfg");
        std::fs::create_dir_all(dir.join("data/act_cfg/blocks")).unwrap();
        std::fs::write(
            dir.join("melon-mod.toml"),
            "[mod]\nid = \"act_cfg\"\nversion = \"1.0.0\"\napi = 1\n[provides]\ndatapack = true\nconfig = true\n[origin]\nai = \"none\"\nkind = \"original\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("config.toml"),
            "[[category]]\nid = \"c\"\nname = \"C\"\n[[category.option]]\nid = \"hardness\"\ntype = \"float\"\nmin = 1\nmax = 50\ndefault = 5\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("data/act_cfg/blocks/b.json"),
            r#"{"id":"act_cfg:b","hardness":{"$config":"hardness"}}"#,
        )
        .unwrap();
        std::fs::create_dir_all(game.path().join("config")).unwrap();
        std::fs::write(game.path().join("config/act_cfg.toml"), "hardness = 12.5\n").unwrap();
        crate::live::load_all(game.path(), [&dir]);
        register_data([&dir]);
        let block = pumpkin_data::Block::from_registry_key("act_cfg:b").unwrap();
        assert!((block.hardness - 12.5).abs() < f32::EPSILON);
    }

    #[test]
    fn json_blocks_register_once_for_repeated_activation() {
        let dir = tempfile::tempdir().unwrap();
        let blocks = dir.path().join("data/act/blocks");
        std::fs::create_dir_all(&blocks).unwrap();
        std::fs::write(blocks.join("b.json"), r#"{"id":"act:b"}"#).unwrap();
        register_data([dir.path()]);
        let first = pumpkin_data::Block::from_registry_key("act:b").unwrap().id;
        register_data([dir.path()]);
        assert_eq!(
            pumpkin_data::Block::from_registry_key("act:b").unwrap().id,
            first
        );
    }
}
