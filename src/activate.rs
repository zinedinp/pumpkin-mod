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
use crate::registry::load_extracted_dir;
use std::path::{Path, PathBuf};

/// Registers the JSON blocks of already extracted mod folders.
/// Repeating a folder is a no-op.
///
/// The ids must match between a client and its server, so the order and the
/// set do not depend on the caller: folders sorted, and only mods that run on
/// a server (a client-only mod's blocks would shift every later id).
pub fn register_data(extracted: impl IntoIterator<Item = impl AsRef<Path>>) {
    let mut dirs: Vec<PathBuf> = extracted
        .into_iter()
        .map(|dir| dir.as_ref().to_owned())
        .filter(|dir| runs_on_server(dir))
        .collect();
    dirs.sort();
    dirs.dedup();
    for dir in &dirs {
        load_extracted_dir(dir);
    }
}

/// Whether the mod extracted in `dir` runs on a server; a folder without a
/// readable manifest counts as running everywhere.
fn runs_on_server(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join(crate::prepare::MANIFEST))
        .ok()
        .and_then(|text| crate::manifest::Manifest::parse(&text).ok())
        .is_none_or(|manifest| manifest.info.side.on_server())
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
    fn a_client_only_mod_adds_no_blocks() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("data/act_client/blocks")).unwrap();
        std::fs::write(
            dir.path().join("melon-mod.toml"),
            "[mod]\nid = \"act_client\"\nversion = \"1.0.0\"\napi = 2\nside = \"client\"\n[provides]\ndatapack = true\n[origin]\nai = \"none\"\nkind = \"original\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("data/act_client/blocks/b.json"),
            r#"{"id":"act_client:b"}"#,
        )
        .unwrap();
        assert!(runs_on_server(Path::new("no/such/mod")));
        assert!(!runs_on_server(dir.path()));
        register_data([dir.path()]);
        assert!(pumpkin_data::Block::from_registry_key("act_client:b").is_none());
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
