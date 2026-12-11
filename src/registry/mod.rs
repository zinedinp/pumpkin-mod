//! Zip-mod blocks and items: what `data/<ns>/blocks/*.json` and
//! `data/<ns>/items/*.json` say, built into pumpkin-data's blocks and items
//! and added to its extra ids ([`pumpkin_data::extra`]). Like NeoForge's
//! `DeferredRegister` plus a matching `BlockItem`.
//!
//! The ids come from registration order; [`crate::activate`] keeps that
//! order the same on both sides.

// TODO(mods): open spots, most important first.
// - Cube shapes only (full, or none to walk through): no custom shapes,
//   properties/multi-state, sounds (sound_type 27 = iron), map colour,
//   block entities. A block drops itself: the server
//   does not load mods' datapacks, so their loot tables and recipes are not
//   read.
// - Caps (`extra::BLOCK_CAP`, `STATE_CAP`: 4096, `ITEM_CAP`: 4352) are
//   fixed; `Full` is only a log line. Bedrock network ids for mod states are
//   the raw id, which Bedrock clients do not know.

mod item;
pub mod materials;
pub mod movement;
pub mod tags;

pub use item::{ItemError, WeaponSpec, register_item_json};
pub use pumpkin_data::extra::{Full, ItemTraits};

use pumpkin_data::block_properties::NoteblockInstrument;
use pumpkin_data::block_state::{
    CAN_OCCLUDE, IS_FULL_CUBE, IS_SOLID, IS_SOLID_BLOCK, IS_SOLID_RENDER, PistonBehavior,
    TOOL_REQUIRED,
};
use pumpkin_data::data_component::DataComponent;
use pumpkin_data::data_component_impl::{
    DataComponentImpl, ItemModelImpl, ItemNameImpl, MaxStackSizeImpl,
};
use pumpkin_data::extra;
use pumpkin_data::item::Item;
use pumpkin_data::tag::RegistryKey;
use pumpkin_data::{Block, BlockState};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::borrow::Cow;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// How a client draws a mod block, beyond what its block state says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RenderLayer {
    /// From the textures: opaque texels solid, clear ones cutout, partly
    /// clear ones translucent.
    #[default]
    Auto,
    Solid,
    Cutout,
    Translucent,
}

/// What a client needs to draw a mod block that its block state has no
/// field for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderHints {
    pub layer: RenderLayer,
    /// Corner shading on its faces (a model's `ambientocclusion`).
    pub ambient_occlusion: bool,
}

/// Everything a zip-mod block can say about itself. [`Default`] is a full
/// opaque cube like an iron block.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct BlockSpec {
    pub hardness: f32,
    pub blast_resistance: f32,
    pub requires_tool: bool,
    /// Entities collide with its full cube; `false` walks through it.
    pub collides: bool,
    /// Broken, it drops what the loot table `<namespace>:blocks/<name>` says, or itself when
    /// there is none. `false` drops nothing.
    pub drops: bool,
    pub render: RenderSpec,
    /// Block tags it is in, like `minecraft:mineable/pickaxe`.
    pub tags: Vec<String>,
}

/// The `render` part of a [`BlockSpec`].
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct RenderSpec {
    /// A full, opaque cube (`isSolidRender`): neighbours' faces against it
    /// are hidden and it darkens the corners next to it.
    pub solid: bool,
    /// Hides what is behind it from the client's culling (`canOcclude`).
    /// Defaults to `solid`.
    pub occludes: Option<bool>,
    /// Light it gives off, 0-15.
    pub luminance: u8,
    /// Light it takes away passing through, 0-15. Defaults to 15 for a
    /// solid block, else 0.
    pub light_opacity: Option<u8>,
    pub layer: RenderLayer,
    pub ambient_occlusion: bool,
}

impl Default for BlockSpec {
    fn default() -> Self {
        Self {
            hardness: 5.0,
            blast_resistance: 6.0,
            requires_tool: false,
            collides: true,
            drops: true,
            render: RenderSpec::default(),
            tags: Vec::new(),
        }
    }
}

impl Default for RenderSpec {
    fn default() -> Self {
        Self {
            solid: true,
            occludes: None,
            luminance: 0,
            light_opacity: None,
            layer: RenderLayer::Auto,
            ambient_occlusion: true,
        }
    }
}

impl BlockSpec {
    /// `BlockState::state_flags` for this block.
    #[must_use]
    pub fn state_flags(&self) -> u16 {
        let render = &self.render;
        let mut flags = 0;
        if self.requires_tool {
            flags |= TOOL_REQUIRED;
        }
        if self.collides {
            flags |= IS_SOLID | IS_FULL_CUBE;
            if render.solid {
                flags |= IS_SOLID_BLOCK;
            }
        }
        if render.solid {
            flags |= IS_SOLID_RENDER;
        }
        if render.occludes.unwrap_or(render.solid) {
            flags |= CAN_OCCLUDE;
        }
        flags
    }

    /// `BlockState::opacity`.
    #[must_use]
    pub fn light_opacity(&self) -> u8 {
        self.render
            .light_opacity
            .unwrap_or(if self.render.solid { 15 } else { 0 })
            .min(15)
    }

    #[must_use]
    pub fn hints(&self) -> RenderHints {
        RenderHints {
            layer: self.render.layer,
            ambient_occlusion: self.render.ambient_occlusion,
        }
    }
}

/// Render hints by extra state id; read while baking models, not per frame.
static HINTS: Mutex<Option<HashMap<u16, RenderHints>>> = Mutex::new(None);

/// How a client draws the mod block state `state_id`; `None` for vanilla
/// states.
#[must_use]
pub fn render_hints(state_id: u16) -> Option<RenderHints> {
    HINTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()?
        .get(&state_id)
        .copied()
}

/// Registers a block as `spec` says, and its item. Same `id` a second time
/// returns the first one.
///
/// # Errors
/// An empty `id`, or no extra id left.
pub fn register_block(id: &str, spec: &BlockSpec) -> Result<&'static Block, RegisterError> {
    if id.is_empty() {
        return Err(RegisterError::EmptyId);
    }
    let block = extra::add_block(id, 1, |ids| {
        let registry_key: &'static str = Box::leak(id.to_owned().into_boxed_str());
        let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
        let item_name = format!("block.{namespace}.{}", path.replace('/', "."));
        let components: &'static [(DataComponent, &'static dyn DataComponentImpl)] =
            Box::leak(Box::new([
                (
                    DataComponent::MaxStackSize,
                    &*Box::leak(Box::new(MaxStackSizeImpl { size: 64 })) as _,
                ),
                (
                    DataComponent::ItemName,
                    &*Box::leak(Box::new(ItemNameImpl {
                        name: Cow::Owned(item_name),
                    })) as _,
                ),
                (
                    DataComponent::ItemModel,
                    &*Box::leak(Box::new(ItemModelImpl {
                        id: Cow::Borrowed(registry_key),
                    })) as _,
                ),
            ]));
        let item: &'static Item = Box::leak(Box::new(Item {
            id: ids.item,
            registry_key,
            components,
            crafting_remainder: None,
        }));
        // Shape 0 is the full cube.
        const FULL_CUBE: &[u16] = &[0];
        let state: &'static BlockState = Box::leak(Box::new(BlockState {
            id: ids.first_state,
            state_flags: spec.state_flags(),
            side_flags: if spec.collides { 255 } else { 0 },
            instrument: NoteblockInstrument::IronXylophone,
            luminance: spec.render.luminance.min(15),
            piston_behavior: PistonBehavior::Normal,
            hardness: spec.hardness,
            collision_shapes: if spec.collides { FULL_CUBE } else { &[] },
            outline_shapes: FULL_CUBE,
            opacity: spec.light_opacity(),
            sound_type: 27,
            block_entity_type: u16::MAX,
        }));
        let block: &'static Block = Box::leak(Box::new(Block {
            id: ids.block,
            name: registry_key,
            hardness: spec.hardness,
            blast_resistance: spec.blast_resistance,
            map_color: 6,
            slipperiness: 0.6,
            velocity_multiplier: 1.0,
            jump_velocity_multiplier: 1.0,
            bounce_restitution: 0.0,
            fall_distance_reduction: 0.0,
            item_id: ids.item,
            default_state: state,
            states: std::slice::from_ref(state),
            flammable: None,
            experience: None,
            loot_table: spec
                .drops
                .then(|| &*Box::leak(format!("{namespace}:blocks/{path}").into_boxed_str())),
            property_slots: &[],
        }));
        HINTS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_default()
            .insert(ids.first_state.as_u16(), spec.hints());
        (block, item)
    })?;
    tags::tag(RegistryKey::Block, id, &spec.tags);
    Ok(block)
}

/// Why a block was not registered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterError {
    EmptyId,
    Full,
}

impl From<Full> for RegisterError {
    fn from(_: Full) -> Self {
        Self::Full
    }
}

/// A mod data file, its `{"$config": ..}` values filled in
/// ([`crate::live::resolve_file`]).
fn read_data_file<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut value: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    crate::live::resolve_file(path, &mut value)?;
    serde_json::from_value(value).map_err(|e| e.to_string())
}

/// `data/<ns>/blocks/*.json`: an id, a name, and the rest of a
/// [`BlockSpec`] (every field optional).
#[derive(Deserialize)]
struct BlockFile {
    id: String,
    #[serde(flatten)]
    spec: BlockSpec,
}

/// Whether the mod extracted in `dir` adds blocks or items (its materials
/// may make items).
#[must_use]
pub fn adds_ids(dir: &Path) -> bool {
    ["blocks", "items", "materials"]
        .iter()
        .any(|kind| !data_files(dir, kind).is_empty())
}

/// A hash of every extra block (with its state count) and item, in id order; 0 when there are
/// none. A client and its server must agree on it: equal hashes mean equal ids.
#[must_use]
pub fn fingerprint() -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = OFFSET;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(PRIME);
        }
    };
    let mut any = false;
    let mut last: Option<&str> = None;
    for state in extra::state_ids() {
        let name = extra::block_of_state(state).map_or("?", |block| block.name);
        if last != Some(name) {
            feed(b"b");
            feed(name.as_bytes());
            last = Some(name);
        }
        feed(b".");
        any = true;
    }
    for item in (extra::ITEM_BASE..).map_while(extra::item) {
        feed(b"i");
        feed(item.registry_key.as_bytes());
        any = true;
    }
    match hash {
        _ if !any => 0,
        0 => 1,
        hash => hash,
    }
}

/// The `*.json` of `data/<ns>/<kind>/` in every namespace, sorted.
fn data_files(dir: &Path, kind: &str) -> Vec<PathBuf> {
    let Ok(namespaces) = std::fs::read_dir(dir.join("data")) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for ns in namespaces.flatten() {
        let Ok(entries) = std::fs::read_dir(ns.path().join(kind)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// Registers `data/<ns>/blocks/*.json`, `data/<ns>/items/*.json`, the
/// materials ([`materials`]), the tags ([`tags`]) and
/// `data/<ns>/movements/*.json` of an extracted mod folder, in that order.
/// A file that does not read is logged and skipped.
pub fn load_extracted_dir(dir: &Path) {
    for path in data_files(dir, "blocks") {
        let registered = read_data_file::<BlockFile>(&path)
            .and_then(|file| register_block(&file.id, &file.spec).map_err(|e| format!("{e:?}")));
        if let Err(e) = registered {
            tracing::warn!("mod block {}: {e}", path.display());
        }
    }
    for path in data_files(dir, "items") {
        if let Err(e) = item::load_file(&path) {
            tracing::warn!("mod item {}: {e}", path.display());
        }
    }
    materials::load_dir(dir);
    tags::load_dir(dir);
    for path in data_files(dir, "movements") {
        let registered = read_data_file::<movement::MovementSpec>(&path)
            .and_then(|spec| movement::register_movement(spec).map_err(|e| format!("{e:?}")));
        if let Err(e) = registered {
            tracing::warn!("mod movement {}: {e}", path.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pumpkin_data::{BlockId, BlockStateId};

    #[test]
    fn a_block_registers_with_a_placeable_item() {
        let spec = BlockSpec {
            requires_tool: true,
            ..BlockSpec::default()
        };
        let block = register_block("hello:stealframe", &spec).unwrap();
        assert_eq!(block.name, "hello:stealframe");
        let item = Item::from_registry_key("hello:stealframe").unwrap();
        assert_eq!(
            Block::from_item_id(item.id).map(|b| b.name),
            Some("hello:stealframe")
        );
        assert!(BlockId::new(block.id.as_u16()).is_some());
        assert!(BlockStateId::new(block.default_state.id.as_u16()).is_some());
        assert_eq!(Block::from_id(block.id).name, "hello:stealframe");
        assert!(block.default_state.is_solid_render() && !block.default_state.is_air());
        assert_eq!(
            register_block("hello:stealframe", &spec).unwrap().id,
            block.id
        );
        assert_eq!(register_block("", &spec), Err(RegisterError::EmptyId));
        assert_eq!(block.loot_table, Some("hello:blocks/stealframe"));
    }

    #[test]
    fn a_block_without_drops_has_no_loot_table() {
        let spec = BlockSpec {
            drops: false,
            ..BlockSpec::default()
        };
        let block = register_block("hello:no_drops", &spec).unwrap();
        assert_eq!(block.loot_table, None);
    }

    #[test]
    fn load_extracted_dir_reads_blocks_json() {
        let dir = tempfile::tempdir().unwrap();
        let blocks = dir.path().join("data/hello/blocks");
        std::fs::create_dir_all(&blocks).unwrap();
        std::fs::write(
            blocks.join("frame.json"),
            r#"{"id":"hello:frame","name":"Frame","hardness":3.0,"requires_tool":true}"#,
        )
        .unwrap();
        load_extracted_dir(dir.path());
        let block = Block::from_registry_key("hello:frame").unwrap();
        assert!((block.hardness - 3.0).abs() < f32::EPSILON);
        let item = Item::from_registry_key("hello:frame").unwrap();
        assert_eq!(Block::from_item_id(item.id).map(|b| b.id), Some(block.id));
    }

    #[test]
    fn the_default_spec_is_an_iron_block() {
        let spec = BlockSpec::default();
        let iron = Block::IRON_BLOCK.default_state;
        assert_eq!(spec.state_flags(), iron.state_flags & !TOOL_REQUIRED);
        assert_eq!(spec.light_opacity(), iron.opacity);
    }

    #[test]
    fn render_stats_reach_the_block_state() {
        let spec: BlockSpec = serde_json::from_str(
            r#"{"collides": false, "render": {"solid": false, "luminance": 12, "layer": "cutout", "ambient_occlusion": false}}"#,
        )
        .unwrap();
        let block = register_block("probe:lamp_grass", &spec).unwrap();
        let state = BlockState::from_id(block.default_state.id);
        assert_eq!(state.id, block.default_state.id);
        assert!(!state.is_solid_render() && !state.can_occlude() && !state.is_air());
        assert_eq!((state.luminance, state.opacity), (12, 0));
        assert_eq!(state.get_block_collision_shapes().count(), 0);
        assert_eq!(Block::from_state_id(state.id).name, "probe:lamp_grass");
        assert_eq!(
            render_hints(state.id.as_u16()),
            Some(RenderHints {
                layer: RenderLayer::Cutout,
                ambient_occlusion: false,
            })
        );
        assert_eq!(render_hints(Block::STONE.default_state.id.as_u16()), None);
    }
}
