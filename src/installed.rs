//! The zips in a game folder's `mods/` as the mods screens show them, in
//! Melon and in the launcher: manifest, on or off, icon and config schema.

use crate::config::{CONFIG_SCHEMA, ConfigError, ConfigSchema};
use crate::manifest::{Manifest, ModsState};
use crate::prepare::{list_mods, load_state};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

/// Icon used when the manifest names none.
const DEFAULT_ICON: &str = "icon.png";
/// Largest file read out of a zip for a screen (icons, `config.toml`).
const MAX_ENTRY: u64 = 4 << 20;

/// One zip of `mods/`.
#[derive(Debug, Clone)]
pub struct InstalledMod {
    pub zip_path: PathBuf,
    /// The manifest, or why it does not read.
    pub manifest: Result<Manifest, String>,
    /// Not switched off in `mods.json`.
    pub enabled: bool,
}

impl InstalledMod {
    /// The mod's id; `None` when the manifest does not read.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.manifest.as_ref().ok().map(Manifest::id)
    }

    /// A file of the zip, up to 4 MiB.
    #[must_use]
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let mut archive = ZipArchive::new(File::open(&self.zip_path).ok()?).ok()?;
        let entry = archive.by_name(name).ok()?;
        if entry.size() > MAX_ENTRY {
            return None;
        }
        let mut bytes = Vec::new();
        entry.take(MAX_ENTRY).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }

    /// The icon's PNG bytes: the manifest's `icon`, else `icon.png`.
    #[must_use]
    pub fn icon_png(&self) -> Option<Vec<u8>> {
        let manifest = self.manifest.as_ref().ok()?;
        self.read(manifest.info.icon.as_deref().unwrap_or(DEFAULT_ICON))
    }

    /// The config schema of a mod that provides one.
    #[must_use]
    pub fn config_schema(&self) -> Option<Result<ConfigSchema, ConfigError>> {
        let manifest = self.manifest.as_ref().ok()?;
        if !manifest.provides.config {
            return None;
        }
        let Some(bytes) = self.read(CONFIG_SCHEMA) else {
            return Some(Err(ConfigError::Invalid(vec![
                "missing from the zip".into(),
            ])));
        };
        Some(ConfigSchema::parse(&String::from_utf8_lossy(&bytes)))
    }
}

/// Every zip of `<game_dir>/mods`, by file name, with its state from `mods.json`.
#[must_use]
pub fn installed_mods(game_dir: &Path) -> Vec<InstalledMod> {
    let state: ModsState = load_state(game_dir).unwrap_or_default();
    list_mods(&game_dir.join("mods"))
        .into_iter()
        .map(|(zip_path, manifest)| {
            let enabled = manifest.as_ref().map_or(true, |m| state.is_enabled(m.id()));
            InstalledMod {
                zip_path,
                manifest,
                enabled,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in files {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }

    const MANIFEST: &str = r#"
[mod]
id = "probe"
version = "1.0.0"
api = 1

[provides]
config = true

[origin]
ai = "none"
kind = "original"
"#;

    #[test]
    fn a_mod_shows_its_icon_config_and_state() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("mods")).unwrap();
        let schema = b"[[category]]\nid = \"c\"\nname = \"c\"\n[[category.option]]\nid = \"on\"\ntype = \"bool\"\n";
        zip(
            &dir.path().join("mods/probe.zip"),
            &[
                ("melon-mod.toml", MANIFEST.as_bytes()),
                ("icon.png", b"png"),
                ("config.toml", schema),
            ],
        );
        zip(
            &dir.path().join("mods/broken.zip"),
            &[("readme.txt", b"no manifest")],
        );

        let mods = installed_mods(dir.path());
        assert_eq!(mods.len(), 2);
        let broken = &mods[0];
        assert!(broken.manifest.is_err() && broken.enabled && broken.icon_png().is_none());
        let probe = &mods[1];
        assert_eq!(probe.id(), Some("probe"));
        assert!(probe.enabled);
        assert_eq!(probe.icon_png().as_deref(), Some(&b"png"[..]));
        let schema = probe.config_schema().unwrap().unwrap();
        assert!(schema.option("on").is_some());

        let state = ModsState {
            disabled: vec!["probe".into()],
        };
        crate::save_state(dir.path(), &state).unwrap();
        assert!(!installed_mods(dir.path())[1].enabled);
    }
}
