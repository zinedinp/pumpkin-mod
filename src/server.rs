//! A server's side of the zip mods: its settings (`mods.toml`) and
//! the start, which prepares the mods and registers their data before the
//! worlds load.

use crate::error::ModError;
use crate::manifest::Side;
use crate::prepare::{PrepareOpts, PreparedMod, prepare};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The server's zip-mod settings, `mods.toml` beside Pumpkin's `pumpkin.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct ModsConfig {
    /// Scan `dir` for `.zip` mods at start.
    pub enabled: bool,
    /// Folder of `.zip` files, relative to the working directory.
    pub dir: PathBuf,
    /// Build a native module from the source in its zip when no prebuilt
    /// library for this OS/Arch exists.
    pub compile_source: bool,
}

impl Default for ModsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            dir: PathBuf::from("./mods"),
            compile_source: true,
        }
    }
}

impl ModsConfig {
    /// The file in the server's folder.
    pub const FILE: &str = "mods.toml";

    /// Reads `<dir>/mods.toml`, and writes the defaults there when it
    /// is missing. A file that does not read gives the defaults and a
    /// warning.
    #[must_use]
    pub fn load(dir: &Path) -> Self {
        let path = dir.join(Self::FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|e| {
                tracing::warn!("{}: {e}; using the defaults", path.display());
                Self::default()
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let config = Self::default();
                let written = toml::to_string(&config)
                    .map_err(|e| e.to_string())
                    .and_then(|text| {
                        std::fs::create_dir_all(dir)
                            .and_then(|()| std::fs::write(&path, text))
                            .map_err(|e| e.to_string())
                    });
                if let Err(e) = written {
                    tracing::warn!("{}: not written: {e}", path.display());
                }
                config
            }
            Err(e) => {
                tracing::warn!("{}: {e}; using the defaults", path.display());
                Self::default()
            }
        }
    }
}

/// Prepares the enabled mods for a server and registers their blocks and
/// items. Run it before the worlds load: chunks hold mod block ids.
///
/// # Errors
/// What [`prepare`] fails with; [`ModError::Dependencies`] means the mods do
/// not fit together.
pub fn prepare_server(config: &ModsConfig) -> Result<Vec<PreparedMod>, ModError> {
    if !config.enabled {
        return Ok(Vec::new());
    }
    let opts = PrepareOpts {
        mods_dir: config.dir.clone(),
        cache_dir: config.dir.join(".cache"),
        compile_source: config.compile_source,
        side: Side::Server,
    };
    let report = prepare(&opts, |_| {})?;
    tracing::info!(
        "Zip mods: {} ready in {}ms",
        report.mods.len(),
        report.total_millis
    );
    crate::activate(&report.mods);
    Ok(report.mods)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_gets_the_defaults_written() {
        let dir = tempfile::tempdir().unwrap();
        let config = ModsConfig::load(dir.path());
        assert_eq!(config, ModsConfig::default());
        let written = std::fs::read_to_string(dir.path().join(ModsConfig::FILE)).unwrap();
        assert_eq!(toml::from_str::<ModsConfig>(&written).unwrap(), config);
    }

    #[test]
    fn a_partial_file_keeps_the_other_defaults() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(ModsConfig::FILE),
            "compile_source = false\n",
        )
        .unwrap();
        let config = ModsConfig::load(dir.path());
        assert!(config.enabled && !config.compile_source);
        assert_eq!(config.dir, PathBuf::from("./mods"));
    }

    #[test]
    fn disabled_mods_prepare_nothing() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("broken.zip"), b"not a zip").unwrap();
        let config = ModsConfig {
            enabled: false,
            dir: dir.path().to_owned(),
            compile_source: false,
        };
        assert!(prepare_server(&config).unwrap().is_empty());
    }
}
