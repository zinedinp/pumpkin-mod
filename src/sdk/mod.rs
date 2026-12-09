//! What the `pumpkin-mod` tool does for mod authors: find the mod, link its
//! modules to local checkouts, and start a new mod.

pub mod link;
pub mod new;

use std::path::{Path, PathBuf};

use crate::manifest::{Manifest, ModuleKind, Side};

/// The mod folder for `start`: `start` itself when it has `melon-mod.toml`,
/// else its only subfolder that has one.
///
/// # Errors
/// No such folder, or more than one.
pub fn find_mod_dir(start: &Path) -> Result<PathBuf, String> {
    // Absolute, so messages and child processes don't depend on the current folder.
    let start = std::path::absolute(start).map_err(|e| format!("{}: {e}", start.display()))?;
    if start.join("melon-mod.toml").is_file() {
        return Ok(start);
    }
    let mut found = Vec::new();
    let entries = std::fs::read_dir(&start).map_err(|e| format!("{}: {e}", start.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.join("melon-mod.toml").is_file() {
            found.push(path);
        }
    }
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(format!(
            "no melon-mod.toml in {} or its subfolders",
            start.display()
        )),
        _ => Err(format!(
            "several mods below {}: name one of {}",
            start.display(),
            found
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// Reads and parses `mod_dir/melon-mod.toml`.
///
/// # Errors
/// The file can't be read or isn't a valid manifest.
pub fn read_manifest(mod_dir: &Path) -> Result<Manifest, String> {
    let path = mod_dir.join("melon-mod.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Manifest::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// A module crate of a mod (`modules/<side>/<name>/`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleCrate {
    pub side: Side,
    pub name: String,
    pub kind: ModuleKind,
    pub dir: PathBuf,
}

impl ModuleCrate {
    /// `modules/<side>/<name>`, for messages.
    #[must_use]
    pub fn shown(&self) -> String {
        format!("modules/{}/{}", self.side.name(), self.name)
    }
}

/// The module crates `[provides.modules]` lists that have source.
#[must_use]
pub fn module_crates(mod_dir: &Path, manifest: &Manifest) -> Vec<ModuleCrate> {
    manifest
        .provides
        .modules()
        .map(|module| ModuleCrate {
            side: module.side,
            name: module.name.to_owned(),
            kind: module.kind,
            dir: mod_dir
                .join("modules")
                .join(module.side.name())
                .join(module.name),
        })
        .filter(|module| module.dir.join("Cargo.toml").is_file())
        .collect()
}

/// Where `pack` writes when not told: `dist/<id>.zip` beside the mod folder.
#[must_use]
pub fn default_out(mod_dir: &Path, manifest: &Manifest) -> PathBuf {
    let repo = mod_dir.parent().unwrap_or(mod_dir);
    repo.join("dist").join(format!("{}.zip", manifest.id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn finds_the_mod_in_its_folder_or_the_only_subfolder() {
        let repo = tempfile::tempdir().unwrap();
        assert!(find_mod_dir(repo.path()).is_err());
        write(&repo.path().join("hello/melon-mod.toml"), "");
        let found = find_mod_dir(repo.path()).unwrap();
        assert_eq!(found, repo.path().join("hello"));
        assert_eq!(find_mod_dir(&found).unwrap(), found);
        write(&repo.path().join("other/melon-mod.toml"), "");
        assert!(
            find_mod_dir(repo.path())
                .unwrap_err()
                .contains("several mods")
        );
    }
}
