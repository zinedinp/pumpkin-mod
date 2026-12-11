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

use crate::manifest::Manifest;
use crate::prepare::PreparedMod;
use crate::proto::mods::ModEntry;
use crate::registry::{adds_ids, load_extracted_dir};
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

/// The mods of the last [`register_data`], for the mod check at login.
static ACTIVE: RwLock<Vec<ModEntry>> = RwLock::new(Vec::new());

/// Registers the JSON blocks of already extracted mod folders.
/// Repeating a folder is a no-op.
///
/// The ids must match between a client and its server, so the order and the
/// set do not depend on the caller: folders sorted, and only mods that run on
/// a server (a client-only mod's blocks would shift every later id).
///
/// It also records the mods, by id, for [`active`], and returns them, and
/// their channels for [`crate::channel::local`].
pub fn register_data(extracted: impl IntoIterator<Item = impl AsRef<Path>>) -> Vec<ModEntry> {
    let mut dirs: Vec<PathBuf> = extracted
        .into_iter()
        .map(|dir| dir.as_ref().to_owned())
        .collect();
    dirs.sort();
    dirs.dedup();
    let mut active = Vec::new();
    let mut channels = Vec::new();
    for dir in &dirs {
        let manifest = read_manifest(dir);
        // A folder without a readable manifest counts as running everywhere.
        let on_server = manifest
            .as_ref()
            .is_none_or(|manifest| manifest.info.side.on_server());
        if on_server {
            load_extracted_dir(dir);
        }
        if let Some(manifest) = manifest {
            channels.extend(crate::channel::load_dir(dir, manifest.id()));
            active.push(ModEntry::of(&manifest, on_server && adds_ids(dir)));
        }
    }
    crate::channel::set_local(channels);
    active.sort_by(|a, b| a.id.cmp(&b.id));
    ACTIVE
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .clone_from(&active);
    active
}

/// The mods the last [`register_data`] saw, by id: what this process runs.
#[must_use]
pub fn active() -> Vec<ModEntry> {
    ACTIVE
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn read_manifest(dir: &Path) -> Option<Manifest> {
    let text = std::fs::read_to_string(dir.join(crate::prepare::MANIFEST)).ok()?;
    Manifest::parse(&text).ok()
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
        let active = register_data([dir.path()]);
        assert!(pumpkin_data::Block::from_registry_key("act_client:b").is_none());
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].side, crate::manifest::Side::Client);
        assert!(!active[0].adds_ids, "its blocks are not registered");
    }

    #[test]
    fn a_mod_with_blocks_is_recorded_as_adding_ids() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("data/act_ids/blocks")).unwrap();
        std::fs::write(
            dir.path().join("melon-mod.toml"),
            "[mod]\nid = \"act_ids\"\nversion = \"1.0.0\"\napi = 2\n[provides]\ndatapack = true\n[origin]\nai = \"none\"\nkind = \"original\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("data/act_ids/blocks/b.json"),
            r#"{"id":"act_ids:b"}"#,
        )
        .unwrap();
        let active = register_data([dir.path()]);
        assert_eq!(active.len(), 1);
        assert!(active[0].adds_ids);
        assert!(active[0].shared());
        assert_ne!(crate::registry::fingerprint(), 0);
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
