//! Material tags, the way GregTech's `TagPrefix` × `Material` makes them:
//! a *tag prefix* is a form things come in (`melon:ingots`, form `ingot`), a
//! *material* lists the forms it comes in (`gt:steel`: ingot, plate, dust).
//! Every pair gives the tag `<prefix>/<material>` (`melon:ingots/steel`)
//! with the material's item of that form, and the prefix tag itself
//! (`melon:ingots`) holds all of them. `melon` takes the place of Forge's
//! `forge` and the common `c` namespace.
//!
//! - `data/<ns>/tag_prefixes/*.json`:
//!   `{"id": "melon:ingots", "form": "ingot", "item": "{ns}:{material}_ingot", "generate": true, "model": "gt:ingot"}`.
//!   `item` is the pattern a material's item id follows (`{ns}` and
//!   `{material}` are the material's namespace and name). With `generate`,
//!   a material that has no such item gets one, drawn with `model` tinted in
//!   the material's colour (`custom_model_data.colors`). A file with the id
//!   of a prefix there is already changes it.
//! - `data/<ns>/materials/*.json`:
//!   `{"id": "gt:steel", "color": "#B4B4B4", "forms": ["ingot", "plate"], "items": {"ingot": "gt:steel_ingot"}}`.
//!   `items` names a form's item (or a list of them) where the pattern
//!   does not fit.
//!
//! Built in are the `melon` prefixes for the usual forms and vanilla's
//! metals and gems, so `minecraft:iron_ingot` is in `melon:ingots/iron`.
//! Built-in prefixes make no items until a mod gives them a `model`.

use pumpkin_data::Block;
use pumpkin_data::extra::tags as store;
use pumpkin_data::item::Item;
use pumpkin_data::tag::RegistryKey;
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

/// `data/<ns>/tag_prefixes/*.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prefix {
    pub id: String,
    pub form: String,
    #[serde(default)]
    pub item: Option<String>,
    #[serde(default)]
    pub generate: bool,
    #[serde(default)]
    pub model: Option<String>,
}

/// One item id or several.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Items {
    One(String),
    Many(Vec<String>),
}

impl Items {
    fn ids(&self) -> Vec<&str> {
        match self {
            Self::One(id) => vec![id],
            Self::Many(ids) => ids.iter().map(String::as_str).collect(),
        }
    }
}

/// `data/<ns>/materials/*.json`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub id: String,
    /// `#RRGGBB`.
    #[serde(default)]
    pub color: Option<String>,
    pub forms: Vec<String>,
    #[serde(default)]
    pub items: HashMap<String, Items>,
}

impl Material {
    fn split(&self) -> (&str, &str) {
        self.id.split_once(':').unwrap_or(("minecraft", &self.id))
    }

    fn rgb(&self) -> Option<i32> {
        let hex = self.color.as_deref()?.trim_start_matches('#');
        i32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6)
    }
}

/// The built-in prefixes: id path, form, item pattern.
const PREFIXES: &[(&str, &str, &str)] = &[
    ("ingots", "ingot", "{ns}:{material}_ingot"),
    ("nuggets", "nugget", "{ns}:{material}_nugget"),
    ("dusts", "dust", "{ns}:{material}_dust"),
    ("plates", "plate", "{ns}:{material}_plate"),
    ("gears", "gear", "{ns}:{material}_gear"),
    ("rods", "rod", "{ns}:{material}_rod"),
    ("gems", "gem", "{ns}:{material}"),
    ("raw_materials", "raw", "{ns}:raw_{material}"),
    ("ores", "ore", "{ns}:{material}_ore"),
    ("storage_blocks", "block", "{ns}:{material}_block"),
];

/// A form and its items; none where the pattern fits.
type Forms = &'static [(&'static str, &'static [&'static str])];

/// Vanilla's materials: name, then form and items where the pattern does
/// not fit (or names one of several).
const VANILLA: &[(&str, Forms)] = &[
    (
        "iron",
        &[
            ("ingot", &[]),
            ("nugget", &[]),
            ("raw", &[]),
            (
                "ore",
                &["minecraft:iron_ore", "minecraft:deepslate_iron_ore"],
            ),
            ("block", &[]),
        ],
    ),
    (
        "gold",
        &[
            ("ingot", &[]),
            ("nugget", &[]),
            ("raw", &[]),
            (
                "ore",
                &[
                    "minecraft:gold_ore",
                    "minecraft:deepslate_gold_ore",
                    "minecraft:nether_gold_ore",
                ],
            ),
            ("block", &[]),
        ],
    ),
    (
        "copper",
        &[
            ("ingot", &[]),
            ("nugget", &[]),
            ("raw", &[]),
            (
                "ore",
                &["minecraft:copper_ore", "minecraft:deepslate_copper_ore"],
            ),
            ("block", &[]),
        ],
    ),
    (
        "netherite",
        &[
            ("ingot", &[]),
            ("block", &[]),
            ("ore", &["minecraft:ancient_debris"]),
        ],
    ),
    (
        "diamond",
        &[
            ("gem", &[]),
            (
                "ore",
                &["minecraft:diamond_ore", "minecraft:deepslate_diamond_ore"],
            ),
            ("block", &[]),
        ],
    ),
    (
        "emerald",
        &[
            ("gem", &[]),
            (
                "ore",
                &["minecraft:emerald_ore", "minecraft:deepslate_emerald_ore"],
            ),
            ("block", &[]),
        ],
    ),
    (
        "lapis",
        &[
            ("gem", &["minecraft:lapis_lazuli"]),
            (
                "ore",
                &["minecraft:lapis_ore", "minecraft:deepslate_lapis_ore"],
            ),
            ("block", &[]),
        ],
    ),
    (
        "redstone",
        &[
            ("dust", &["minecraft:redstone"]),
            (
                "ore",
                &["minecraft:redstone_ore", "minecraft:deepslate_redstone_ore"],
            ),
            ("block", &[]),
        ],
    ),
    (
        "quartz",
        &[
            ("gem", &[]),
            ("ore", &["minecraft:nether_quartz_ore"]),
            ("block", &[]),
        ],
    ),
    (
        "amethyst",
        &[("gem", &["minecraft:amethyst_shard"]), ("block", &[])],
    ),
    (
        "coal",
        &[
            ("gem", &[]),
            (
                "ore",
                &["minecraft:coal_ore", "minecraft:deepslate_coal_ore"],
            ),
            ("block", &[]),
        ],
    ),
];

/// The prefixes and materials of the mods registered so far, and which
/// pairs are done.
#[derive(Default)]
struct State {
    prefixes: Vec<Prefix>,
    materials: Vec<Material>,
    /// `(prefix id, material id)`.
    done: BTreeSet<(String, String)>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn built_in() -> State {
    let prefixes = PREFIXES
        .iter()
        .map(|(path, form, item)| Prefix {
            id: format!("melon:{path}"),
            form: (*form).to_owned(),
            item: Some((*item).to_owned()),
            generate: false,
            model: None,
        })
        .collect();
    let materials = VANILLA
        .iter()
        .map(|(name, forms)| Material {
            id: format!("minecraft:{name}"),
            color: None,
            forms: forms.iter().map(|(form, _)| (*form).to_owned()).collect(),
            items: forms
                .iter()
                .filter(|(_, items)| !items.is_empty())
                .map(|(form, items)| {
                    (
                        (*form).to_owned(),
                        Items::Many(items.iter().map(|&id| id.to_owned()).collect()),
                    )
                })
                .collect(),
        })
        .collect();
    State {
        prefixes,
        materials,
        done: BTreeSet::new(),
    }
}

/// Reads the prefixes and materials of the extracted mod `dir`, then makes
/// the tags (and items) of every pair not made yet. The first call also
/// makes the built-in ones.
pub fn load_dir(dir: &Path) {
    let mut prefixes = Vec::new();
    for path in super::data_files(dir, "tag_prefixes") {
        match super::read_data_file::<Prefix>(&path) {
            Ok(prefix) => prefixes.push(prefix),
            Err(e) => tracing::warn!("mod tag prefix {}: {e}", path.display()),
        }
    }
    let mut materials = Vec::new();
    for path in super::data_files(dir, "materials") {
        match super::read_data_file::<Material>(&path) {
            Ok(material) => materials.push(material),
            Err(e) => tracing::warn!("mod material {}: {e}", path.display()),
        }
    }
    add(prefixes, materials);
}

/// Adds `prefixes` (one with a known id replaces it) and `materials`, then
/// makes what is new.
pub fn add(prefixes: Vec<Prefix>, materials: Vec<Material>) {
    let mut guard = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let state = guard.get_or_insert_with(built_in);
    for prefix in prefixes {
        if let Some(known) = state.prefixes.iter_mut().find(|p| p.id == prefix.id) {
            *known = prefix;
        } else {
            state.prefixes.push(prefix);
        }
    }
    for material in materials {
        if let Some(known) = state.materials.iter_mut().find(|m| m.id == material.id) {
            for form in material.forms {
                if !known.forms.contains(&form) {
                    known.forms.push(form);
                }
            }
            known.items.extend(material.items);
            known.color = material.color.or(known.color.take());
        } else {
            state.materials.push(material);
        }
    }
    let State {
        prefixes,
        materials,
        done,
    } = state;
    for material in materials.iter() {
        for prefix in prefixes.iter() {
            if !material.forms.contains(&prefix.form) {
                continue;
            }
            let key = (prefix.id.clone(), material.id.clone());
            if done.contains(&key) {
                continue;
            }
            if make(prefix, material) {
                done.insert(key);
            }
        }
    }
}

/// Makes the tags of `material` in the form of `prefix`; whether there was
/// an item for it.
fn make(prefix: &Prefix, material: &Material) -> bool {
    let (namespace, name) = material.split();
    let pattern = prefix.item.as_deref().map(|pattern| {
        pattern
            .replace("{ns}", namespace)
            .replace("{material}", name)
    });
    let mut ids: Vec<String> = material
        .items
        .get(&prefix.form)
        .map(|items| items.ids().into_iter().map(str::to_owned).collect())
        .unwrap_or_default();
    if ids.is_empty() {
        ids.extend(pattern.clone());
    }
    let mut items: Vec<u16> = ids
        .iter()
        .filter_map(|id| Item::from_registry_key(id).map(|item| item.id))
        .collect();
    if items.is_empty()
        && prefix.generate
        && let (Some(id), Some(model)) = (&pattern, &prefix.model)
    {
        match generate(id, model, material.rgb()) {
            Ok(item) => items.push(item.id),
            Err(e) => tracing::warn!("material {} as {}: {e}", material.id, prefix.id),
        }
    }
    if items.is_empty() {
        return false;
    }
    let tag = format!("{}/{name}", prefix.id);
    store::add(RegistryKey::Item, &tag, &items);
    store::add(RegistryKey::Item, &prefix.id, &items);
    let blocks: Vec<u16> = ids
        .iter()
        .filter_map(|id| Block::from_name(id).map(|block| block.id.as_u16()))
        .collect();
    if !blocks.is_empty() {
        store::add(RegistryKey::Block, &tag, &blocks);
        store::add(RegistryKey::Block, &prefix.id, &blocks);
    }
    true
}

/// A material's item of one form: `model` in the material's colour.
fn generate(id: &str, model: &str, rgb: Option<i32>) -> Result<&'static Item, super::ItemError> {
    let mut components = serde_json::Map::new();
    components.insert("item_model".to_owned(), model.into());
    if let Some(rgb) = rgb {
        components.insert(
            "custom_model_data".to_owned(),
            serde_json::json!({ "colors": [rgb] }),
        );
    }
    super::register_item_json(
        &serde_json::json!({ "id": id, "components": components }).to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::super::tags;
    use super::*;

    #[test]
    fn vanilla_metals_get_material_tags() {
        add(Vec::new(), Vec::new());
        let iron = tags::members(RegistryKey::Item, "melon:ingots/iron").unwrap();
        assert_eq!(iron, vec![Item::IRON_INGOT.id]);
        let ingots = tags::members(RegistryKey::Item, "melon:ingots").unwrap();
        assert!(
            ingots.contains(&Item::GOLD_INGOT.id) && ingots.contains(&Item::NETHERITE_INGOT.id)
        );
        let ores = tags::members(RegistryKey::Block, "melon:ores/iron").unwrap();
        assert!(ores.contains(&Block::DEEPSLATE_IRON_ORE.id.as_u16()));
        assert_eq!(
            tags::members(RegistryKey::Item, "melon:dusts/redstone"),
            Some(vec![Item::REDSTONE.id])
        );
    }

    #[test]
    fn a_mod_material_takes_explicit_pattern_and_generated_items() {
        super::super::register_item_json(r#"{"id": "mattest:tin_ingot"}"#).unwrap();
        super::super::register_item_json(r#"{"id": "mattest:odd_tin_plate"}"#).unwrap();
        let prefixes = vec![Prefix {
            id: "melon:wires".to_owned(),
            form: "wire".to_owned(),
            item: Some("{ns}:{material}_wire".to_owned()),
            generate: true,
            model: Some("mattest:wire".to_owned()),
        }];
        let material: Material = serde_json::from_str(
            r##"{"id": "mattest:tin", "color": "#C0C0D0", "forms": ["ingot", "plate", "wire", "gear"],
                "items": {"plate": "mattest:odd_tin_plate"}}"##,
        )
        .unwrap();
        add(prefixes, vec![material]);

        let ingot = Item::from_registry_key("mattest:tin_ingot").unwrap();
        assert_eq!(
            tags::members(RegistryKey::Item, "melon:ingots/tin"),
            Some(vec![ingot.id])
        );
        let plate = Item::from_registry_key("mattest:odd_tin_plate").unwrap();
        assert_eq!(
            tags::members(RegistryKey::Item, "melon:plates/tin"),
            Some(vec![plate.id])
        );
        let wire = Item::from_registry_key("mattest:tin_wire").expect("generated");
        assert_eq!(
            tags::members(RegistryKey::Item, "melon:wires/tin"),
            Some(vec![wire.id])
        );
        assert!(
            tags::members(RegistryKey::Item, "melon:wires")
                .unwrap()
                .contains(&wire.id)
        );
        // No gear item and `melon:gears` generates nothing.
        assert!(tags::members(RegistryKey::Item, "melon:gears/tin").is_none());
        let has = |id| wire.components.iter().any(|(c, _)| *c == id);
        assert!(has(
            pumpkin_data::data_component::DataComponent::CustomModelData
        ));
    }
}
