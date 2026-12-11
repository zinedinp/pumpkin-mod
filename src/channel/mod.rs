//! Mod channels: a mod defines plugin channels in
//! `data/<ns>/channels/<name>.toml` ([`spec`]), the hosts agree on them at
//! login ([`negotiate`], inside the `melon:mods` check) and encode and
//! decode their packets ([`codec`]), so modules send and receive typed
//! [`Packet`]s.

pub mod codec;
pub mod negotiate;
pub mod spec;

pub use codec::{Field, Packet, Scalar, Sender, Value, decode, encode};
pub use negotiate::{Agreed, Negotiation, Offer, negotiate};
pub use spec::{ChannelSpec, Direction, MAX_PAYLOAD};

use std::path::Path;
use std::sync::{Arc, PoisonError, RwLock};

/// The channels of the mods of the last [`crate::register_data`], by name.
static LOCAL: RwLock<Vec<Arc<ChannelSpec>>> = RwLock::new(Vec::new());

/// The specs in `data/<ns>/channels/*.toml` of the extracted mod `dir`,
/// owned by the mod `owner`. A spec that does not read, or whose name is
/// not in its folder's namespace, is logged and left out.
#[must_use]
pub fn load_dir(dir: &Path, owner: &str) -> Vec<ChannelSpec> {
    let (specs, errors) = read_dir(dir, owner);
    for error in errors {
        tracing::warn!("mod channel {error}");
    }
    specs
}

/// The specs in `data/<ns>/channels/*.toml` of the mod folder `dir`, and
/// what is wrong with the others, each starting with the file's path in
/// the mod.
#[must_use]
pub fn read_dir(dir: &Path, owner: &str) -> (Vec<ChannelSpec>, Vec<String>) {
    let mut files = Vec::new();
    if let Ok(namespaces) = std::fs::read_dir(dir.join("data")) {
        for ns in namespaces.flatten() {
            let namespace = ns.file_name().to_string_lossy().into_owned();
            let Ok(entries) = std::fs::read_dir(ns.path().join("channels")) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("toml"))
                {
                    files.push((namespace.clone(), path));
                }
            }
        }
    }
    files.sort();
    let mut specs: Vec<ChannelSpec> = Vec::new();
    let mut errors = Vec::new();
    for (namespace, path) in files {
        let read = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| ChannelSpec::parse(&text, owner))
            .and_then(|spec| {
                if spec.name.split_once(':').map(|(ns, _)| ns) != Some(namespace.as_str()) {
                    Err(format!("`{}` is not in namespace `{namespace}`", spec.name))
                } else if specs.iter().any(|s| s.name == spec.name) {
                    Err(format!("`{}` is defined twice", spec.name))
                } else {
                    Ok(spec)
                }
            });
        match read {
            Ok(spec) => specs.push(spec),
            Err(e) => {
                let shown = path.strip_prefix(dir).unwrap_or(&path);
                errors.push(format!("{}: {e}", shown.display()));
            }
        }
    }
    (specs, errors)
}

/// Sets the channels this process runs. A name twice keeps the first.
pub fn set_local(specs: Vec<ChannelSpec>) {
    let mut kept: Vec<Arc<ChannelSpec>> = Vec::new();
    for spec in specs {
        if kept.iter().any(|k| k.name == spec.name) {
            tracing::warn!("mod channel {}: defined twice, kept the first", spec.name);
        } else {
            kept.push(Arc::new(spec));
        }
    }
    kept.sort_by(|a, b| a.name.cmp(&b.name));
    *LOCAL.write().unwrap_or_else(PoisonError::into_inner) = kept;
}

/// The channels this process runs, by name.
#[must_use]
pub fn local() -> Vec<Arc<ChannelSpec>> {
    LOCAL.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The channel `name` this process runs.
#[must_use]
pub fn find(name: &str) -> Option<Arc<ChannelSpec>> {
    LOCAL
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|spec| spec.name == name)
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_load_from_their_namespace_only() {
        let dir = tempfile::tempdir().unwrap();
        let channels = dir.path().join("data/machines/channels");
        std::fs::create_dir_all(&channels).unwrap();
        std::fs::write(channels.join("energy.toml"), spec::tests::ENERGY).unwrap();
        std::fs::write(
            channels.join("stray.toml"),
            spec::tests::ENERGY.replace("machines:energy", "other:energy"),
        )
        .unwrap();
        let (specs, errors) = read_dir(dir.path(), "machines");
        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].owner, "machines");
        assert_eq!(errors.len(), 1);
        assert!(
            errors[0].starts_with("data/machines/channels/stray.toml: "),
            "{errors:?}"
        );
    }
}
