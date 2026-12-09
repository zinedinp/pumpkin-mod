//! Points a mod's module crates at local pumpkin-mod and Pumpkin checkouts
//! while they change together, and back to git: a marked `[patch]` block in
//! each module's `Cargo.toml`, then `cargo fetch` to update its lock.

use std::path::{Component, Path, PathBuf};
use std::process::Command;

use super::ModuleCrate;

/// The git source the guest crates come from.
pub const PUMPKIN_MOD_GIT: &str = "https://github.com/zinedinp/pumpkin-mod";
/// The git source of `pumpkin-plugin-api-v0_2` (server modules).
pub const PUMPKIN_GIT: &str = "https://github.com/zinedinp/Pumpkin";

const BEGIN: &str = "# pumpkin-mod link: local checkouts. `pumpkin-mod unlink` removes this block.";
const END: &str = "# end of pumpkin-mod link";

/// The checkouts to link to.
#[derive(Debug, Clone, Copy)]
pub struct Checkouts<'a> {
    /// A pumpkin-mod checkout (has `guest/`).
    pub pumpkin_mod: &'a Path,
    /// A Pumpkin checkout (has `crates/pumpkin-plugin-api-v0_2`), for server
    /// modules that use the plugin API.
    pub pumpkin: Option<&'a Path>,
}

/// Whether `manifest` (a `Cargo.toml`'s text) has a link block.
#[must_use]
pub fn is_linked(manifest: &str) -> bool {
    manifest.contains(BEGIN)
}

/// Whether `manifest` patches pumpkin-mod or Pumpkin, linked or by hand.
/// A packed mod must not: its source would not build elsewhere.
#[must_use]
pub fn has_local_patch(manifest: &str) -> bool {
    [PUMPKIN_MOD_GIT, PUMPKIN_GIT]
        .iter()
        .any(|git| manifest.contains(&format!("[patch.\"{git}\"]")))
}

/// The link block for a module crate at `crate_dir`; `None` when it uses
/// none of the crates the checkouts have.
#[must_use]
pub fn link_block(manifest: &str, crate_dir: &Path, checkouts: Checkouts<'_>) -> Option<String> {
    let path = |to: PathBuf| {
        relative(crate_dir, &to)
            .to_string_lossy()
            .replace('\\', "/")
    };
    let mut mod_patches = Vec::new();
    for (name, guest) in [
        ("pumpkin-mod-client", "client"),
        ("pumpkin-mod-server", "server"),
    ] {
        if uses(manifest, name) {
            let dir = path(checkouts.pumpkin_mod.join("guest").join(guest));
            mod_patches.push(format!("{name} = {{ path = \"{dir}\" }}"));
        }
    }
    let mut block = vec![BEGIN.to_owned()];
    if !mod_patches.is_empty() {
        block.push(format!("[patch.\"{PUMPKIN_MOD_GIT}\"]"));
        block.extend(mod_patches);
    }
    // The server guest crate forwards the plugin API with its feature
    // `plugin`: patch it with it.
    let plugin = uses(manifest, "pumpkin-plugin-api-v0_2")
        || (uses(manifest, "pumpkin-mod-server") && manifest.contains("\"plugin\""));
    if let Some(pumpkin) = checkouts.pumpkin
        && plugin
    {
        let dir = path(pumpkin.join("crates").join("pumpkin-plugin-api-v0_2"));
        block.push(format!("[patch.\"{PUMPKIN_GIT}\"]"));
        block.push(format!("pumpkin-plugin-api-v0_2 = {{ path = \"{dir}\" }}"));
    }
    if block.len() == 1 {
        return None;
    }
    block.push(END.to_owned());
    Some(block.join("\n"))
}

fn uses(manifest: &str, name: &str) -> bool {
    manifest
        .lines()
        .any(|line| line.trim_start().starts_with(&format!("{name} =")))
}

/// `manifest` with `block` at its end, replacing an older link block.
///
/// # Errors
/// It patches pumpkin-mod or Pumpkin by hand already.
pub fn linked(manifest: &str, block: &str) -> Result<String, String> {
    let base = unlinked(manifest);
    if has_local_patch(&base) {
        return Err(
            "it has a [patch] for pumpkin-mod or Pumpkin of its own: remove that first".into(),
        );
    }
    let newline = if base.contains("\r\n") { "\r\n" } else { "\n" };
    let mut text = base.trim_end().to_owned();
    text.push_str(newline);
    text.push_str(newline);
    text.push_str(&block.replace('\n', newline));
    text.push_str(newline);
    Ok(text)
}

/// `manifest` without its link block.
#[must_use]
pub fn unlinked(manifest: &str) -> String {
    let (Some(start), Some(end)) = (manifest.find(BEGIN), manifest.find(END)) else {
        return manifest.to_owned();
    };
    if end < start {
        return manifest.to_owned();
    }
    let before = manifest[..start].trim_end();
    let after = manifest[end + END.len()..].trim_start();
    let newline = if manifest.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    if after.is_empty() {
        format!("{before}{newline}")
    } else {
        format!("{before}{newline}{newline}{after}")
    }
}

/// Links every crate in `modules`. Returns those it changed.
///
/// # Errors
/// A manifest can't be read or written, has its own patch, or its lock
/// can't be updated.
pub fn link(modules: &[ModuleCrate], checkouts: Checkouts<'_>) -> Result<Vec<PathBuf>, String> {
    let mut changed = Vec::new();
    for module in modules {
        let path = module.dir.join("Cargo.toml");
        let text = read(&path)?;
        let Some(block) = link_block(&text, &module.dir, checkouts) else {
            continue;
        };
        let new = linked(&text, &block).map_err(|e| format!("{}: {e}", path.display()))?;
        if new != text {
            change(&path, &text, &new, &module.dir)?;
            changed.push(path);
        }
    }
    Ok(changed)
}

/// Unlinks every crate in `modules`. Returns those it changed.
///
/// # Errors
/// A manifest can't be read or written, or its lock can't be updated.
pub fn unlink(modules: &[ModuleCrate]) -> Result<Vec<PathBuf>, String> {
    let mut changed = Vec::new();
    for module in modules {
        let path = module.dir.join("Cargo.toml");
        let text = read(&path)?;
        let new = unlinked(&text);
        if new != text {
            change(&path, &text, &new, &module.dir)?;
            changed.push(path);
        }
    }
    Ok(changed)
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes `new` and updates the lock; puts `old` back when that fails.
fn change(path: &Path, old: &str, new: &str, crate_dir: &Path) -> Result<(), String> {
    write(path, new)?;
    if let Err(e) = update_lock(crate_dir) {
        write(path, old)?;
        return Err(e);
    }
    Ok(())
}

/// Resolves the crate again, so its lock follows the patches.
fn update_lock(crate_dir: &Path) -> Result<(), String> {
    let output = Command::new("cargo")
        .arg("fetch")
        .current_dir(crate_dir)
        .output()
        .map_err(|e| format!("could not run cargo: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "cargo fetch in {}:\n{}",
            crate_dir.display(),
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

/// `to` relative to the folder `from`, or `to` as is when they share no root.
#[must_use]
pub fn relative(from: &Path, to: &Path) -> PathBuf {
    let from = absolute(from);
    let to = absolute(to);
    let from: Vec<Component<'_>> = from.components().collect();
    let to_parts: Vec<Component<'_>> = to.components().collect();
    if from.first() != to_parts.first() {
        return to;
    }
    let common = from
        .iter()
        .zip(&to_parts)
        .take_while(|(a, b)| a == b)
        .count();
    let mut path = PathBuf::new();
    for _ in common..from.len() {
        path.push("..");
    }
    for part in &to_parts[common..] {
        path.push(part);
    }
    path
}

/// `path` made absolute and without `.`/`..`, without touching the disk.
fn absolute(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENT: &str = "[package]\nname = \"bei\"\n\n[dependencies]\npumpkin-mod-client = { git = \"https://github.com/zinedinp/pumpkin-mod\", branch = \"main\" }\n";
    const SERVER: &str = "[package]\nname = \"look\"\n\n[target.'cfg(target_family = \"wasm\")'.dependencies]\npumpkin-mod-server = { git = \"https://github.com/zinedinp/pumpkin-mod\", branch = \"main\", features = [\"look\", \"plugin\"] }\n";

    fn checkouts(pumpkin: Option<&Path>) -> Checkouts<'_> {
        Checkouts {
            pumpkin_mod: Path::new("/work/pumpkin-mod"),
            pumpkin,
        }
    }

    #[test]
    fn paths_are_relative_to_the_crate() {
        let block = link_block(
            CLIENT,
            Path::new("/work/bei/bei/modules/client/bei"),
            checkouts(None),
        )
        .unwrap();
        assert!(
            block.contains(
                "pumpkin-mod-client = { path = \"../../../../../pumpkin-mod/guest/client\" }"
            ),
            "{block}"
        );
        assert!(!block.contains(PUMPKIN_GIT), "{block}");
    }

    #[test]
    fn server_crates_also_patch_the_plugin_api() {
        let dir = Path::new("/work/glance/glance/modules/server/look");
        let block = link_block(SERVER, dir, checkouts(Some(Path::new("/work/Pumpkin")))).unwrap();
        assert!(
            block.contains(
                "pumpkin-mod-server = { path = \"../../../../../pumpkin-mod/guest/server\" }"
            ),
            "{block}"
        );
        assert!(block.contains("pumpkin-plugin-api-v0_2 = { path = \"../../../../../Pumpkin/crates/pumpkin-plugin-api-v0_2\" }"), "{block}");
        // Without the plugin API, nothing of Pumpkin is used.
        let own = SERVER.replace(", \"plugin\"", "");
        let block = link_block(&own, dir, checkouts(Some(Path::new("/work/Pumpkin")))).unwrap();
        assert!(!block.contains(PUMPKIN_GIT), "{block}");
    }

    #[test]
    fn crates_without_guest_crates_stay_as_they_are() {
        assert!(
            link_block(
                "[package]\nname = \"x\"\n",
                Path::new("/work/x"),
                checkouts(None)
            )
            .is_none()
        );
    }

    #[test]
    fn unlink_restores_the_manifest() {
        for manifest in [CLIENT.to_owned(), CLIENT.replace('\n', "\r\n")] {
            let block = link_block(
                &manifest,
                Path::new("/work/bei/bei/modules/client/bei"),
                checkouts(None),
            )
            .unwrap();
            let linked = linked(&manifest, &block).unwrap();
            assert!(is_linked(&linked) && has_local_patch(&linked));
            assert_eq!(linked.contains("\r\n"), manifest.contains("\r\n"));
            // Linking twice keeps one block.
            assert_eq!(super::linked(&linked, &block).unwrap(), linked);
            assert_eq!(unlinked(&linked), manifest);
        }
    }

    #[test]
    fn a_patch_of_its_own_is_left_alone() {
        let own = format!(
            "{CLIENT}\n[patch.\"{PUMPKIN_MOD_GIT}\"]\npumpkin-mod-client = {{ path = \"../x\" }}\n"
        );
        let block = link_block(&own, Path::new("/work/bei"), checkouts(None)).unwrap();
        assert!(linked(&own, &block).is_err());
        assert!(has_local_patch(&own) && !is_linked(&own));
    }
}
