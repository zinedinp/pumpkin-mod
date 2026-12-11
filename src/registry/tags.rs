//! Tags of zip mods, in vanilla's tag file format:
//! `data/<ns>/tags/block/**.json` and `data/<ns>/tags/item/**.json` (the
//! plural folder names also work), each `{"values": [...]}` with ids, `#tag`
//! references and `{"id": .., "required": false}` entries. The tag's name is
//! `<ns>:<path below the registry folder>`.
//!
//! Tags only add: a mod's file adds its members to the tag, whether vanilla
//! has it or not (`replace` is read and ignored). They are kept in
//! [`pumpkin_data::extra::tags`], where vanilla's tag lookups find them.

use pumpkin_data::Block;
use pumpkin_data::extra::tags as store;
use pumpkin_data::item::Item;
use pumpkin_data::tag::{RegistryKey, get_tag_ids};
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// The registries a mod can tag, with the folder names that hold them.
const REGISTRIES: &[(RegistryKey, &[&str])] = &[
    (RegistryKey::Block, &["block", "blocks"]),
    (RegistryKey::Item, &["item", "items"]),
];

/// A tag file.
#[derive(Debug, Deserialize)]
struct TagFile {
    #[serde(default)]
    #[allow(dead_code, reason = "vanilla's field; mod tags only add")]
    replace: bool,
    values: Vec<Entry>,
}

/// One entry of a tag file's `values`.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum Entry {
    Id(String),
    Full {
        id: String,
        #[serde(default = "yes")]
        required: bool,
    },
}

const fn yes() -> bool {
    true
}

impl Entry {
    fn id(&self) -> &str {
        match self {
            Self::Id(id) | Self::Full { id, .. } => id,
        }
    }

    const fn required(&self) -> bool {
        match self {
            Self::Id(_) => true,
            Self::Full { required, .. } => *required,
        }
    }
}

/// `id` with `minecraft:` when it names no namespace.
fn full(id: &str) -> String {
    if id.contains(':') {
        id.to_owned()
    } else {
        format!("minecraft:{id}")
    }
}

/// The raw id of the block or item `name`.
fn id_of(registry: RegistryKey, name: &str) -> Option<u16> {
    match registry {
        RegistryKey::Block => Block::from_name(name).map(|block| block.id.as_u16()),
        RegistryKey::Item => Item::from_registry_key(name).map(|item| item.id),
        _ => None,
    }
}

/// The members `tag` has now: vanilla's, then what mods added.
#[must_use]
pub fn members(registry: RegistryKey, tag: &str) -> Option<Vec<u16>> {
    let tag = full(tag.strip_prefix('#').unwrap_or(tag));
    let vanilla = get_tag_ids(registry, &tag);
    let added = store::members(registry, &tag);
    if vanilla.is_none() && added.is_none() {
        return None;
    }
    let mut ids: Vec<u16> = vanilla.map(<[u16]>::to_vec).unwrap_or_default();
    for id in added.into_iter().flatten() {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Some(ids)
}

/// Adds `name` (a block or item id) to each of `tags`; a tag may start with
/// `#`. An unknown `name` is logged.
pub fn tag(registry: RegistryKey, name: &str, tags: &[String]) {
    if tags.is_empty() {
        return;
    }
    let Some(id) = id_of(registry, name) else {
        tracing::warn!("tag: no {} `{name}`", registry.identifier_string());
        return;
    };
    for tag in tags {
        store::add(registry, tag, &[id]);
    }
}

/// Every tag file of the extracted mod `dir`, by registry, then tag name.
fn tag_files(dir: &Path) -> Vec<(RegistryKey, BTreeMap<String, PathBuf>)> {
    let Ok(namespaces) = std::fs::read_dir(dir.join("data")) else {
        return Vec::new();
    };
    let mut namespaces: Vec<PathBuf> = namespaces.flatten().map(|e| e.path()).collect();
    namespaces.sort();
    REGISTRIES
        .iter()
        .map(|(registry, folders)| {
            let mut files = BTreeMap::new();
            for ns in &namespaces {
                let Some(namespace) = ns.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                for folder in *folders {
                    let root = ns.join("tags").join(folder);
                    for path in walk(&root) {
                        let Some(name) = path
                            .strip_prefix(&root)
                            .ok()
                            .and_then(|rel| rel.with_extension("").to_str().map(str::to_owned))
                        else {
                            continue;
                        };
                        let name = format!("{namespace}:{}", name.replace('\\', "/"));
                        files.insert(name, path);
                    }
                }
            }
            (*registry, files)
        })
        .collect()
}

/// The `*.json` below `root`, at any depth.
fn walk(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                todo.push(path);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                found.push(path);
            }
        }
    }
    found
}

/// Reads the tag files of the extracted mod `dir` and adds them. A
/// reference resolves to the same mod's tag files first, then to the tags
/// there are already (vanilla's and earlier mods'). A file that does not
/// read, a required entry that names nothing and a reference cycle are
/// logged.
pub fn load_dir(dir: &Path) {
    for (registry, files) in tag_files(dir) {
        let mut parsed = BTreeMap::new();
        for (name, path) in &files {
            match super::read_data_file::<TagFile>(path) {
                Ok(file) => {
                    parsed.insert(name.clone(), file.values);
                }
                Err(e) => tracing::warn!("mod tag {}: {e}", path.display()),
            }
        }
        let mut resolver = Resolver {
            registry,
            files: &parsed,
            done: BTreeMap::new(),
            open: HashSet::new(),
        };
        for name in parsed.keys() {
            let ids = resolver.resolve(name);
            store::add(registry, name, &ids);
        }
    }
}

/// Resolves the tag files of one mod and registry, each once.
struct Resolver<'a> {
    registry: RegistryKey,
    files: &'a BTreeMap<String, Vec<Entry>>,
    done: BTreeMap<String, Vec<u16>>,
    /// The tags being resolved, to see a cycle.
    open: HashSet<String>,
}

impl Resolver<'_> {
    fn resolve(&mut self, name: &str) -> Vec<u16> {
        if let Some(ids) = self.done.get(name) {
            return ids.clone();
        }
        let Some(entries) = self.files.get(name) else {
            return Vec::new();
        };
        self.open.insert(name.to_owned());
        let mut ids = Vec::new();
        for entry in entries {
            let found = if let Some(tag) = entry.id().strip_prefix('#') {
                let tag = full(tag);
                if self.open.contains(&tag) {
                    tracing::warn!("mod tag {name}: `#{tag}` refers back to itself");
                    continue;
                }
                if self.files.contains_key(&tag) {
                    Some(self.resolve(&tag))
                } else {
                    members(self.registry, &tag)
                }
            } else {
                id_of(self.registry, &full(entry.id())).map(|id| vec![id])
            };
            match found {
                Some(found) => {
                    for id in found {
                        if !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                }
                None if entry.required() => {
                    tracing::warn!("mod tag {name}: `{}` names nothing", entry.id());
                }
                None => {}
            }
        }
        self.open.remove(name);
        self.done.insert(name.to_owned(), ids.clone());
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn tag_files_resolve_references_at_any_depth() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "data/tagtest/tags/item/metals/shiny.json",
            r##"{"values": ["minecraft:gold_ingot", "#tagtest:base", {"id": "tagtest:nothing", "required": false}]}"##,
        );
        write(
            dir.path(),
            "data/tagtest/tags/items/base.json",
            r##"{"values": ["iron_ingot", "#minecraft:planks"]}"##,
        );
        write(
            dir.path(),
            "data/tagtest/tags/block/loop_a.json",
            r##"{"values": ["minecraft:stone", "#tagtest:loop_b"]}"##,
        );
        write(
            dir.path(),
            "data/tagtest/tags/block/loop_b.json",
            r##"{"values": ["minecraft:dirt", "#tagtest:loop_a"]}"##,
        );
        load_dir(dir.path());

        let shiny = members(RegistryKey::Item, "tagtest:metals/shiny").unwrap();
        assert!(shiny.contains(&Item::GOLD_INGOT.id));
        assert!(shiny.contains(&Item::IRON_INGOT.id));
        assert!(shiny.contains(&Item::OAK_PLANKS.id));
        let loop_a = members(RegistryKey::Block, "#tagtest:loop_a").unwrap();
        assert!(loop_a.contains(&Block::STONE.id.as_u16()));
        assert!(loop_a.contains(&Block::DIRT.id.as_u16()));
    }

    #[test]
    fn a_vanilla_tag_gets_more_members() {
        tag(
            RegistryKey::Item,
            "minecraft:diamond",
            &["minecraft:planks".to_owned()],
        );
        let planks = members(RegistryKey::Item, "planks").unwrap();
        assert!(planks.contains(&Item::DIAMOND.id) && planks.contains(&Item::OAK_PLANKS.id));
        assert!(members(RegistryKey::Item, "tagtest:none").is_none());
    }
}
