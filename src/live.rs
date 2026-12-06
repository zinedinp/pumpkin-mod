//! The config values of the running mods. Native libs, WASM modules and data
//! files read them here; a config screen that saves replaces them, so
//! `apply = "instant"` options reach mod code at once.

use crate::config::{CONFIG_SCHEMA, ConfigSchema, Value, Values};
use crate::manifest::Manifest;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};

/// In a data file, `{"$config": "<option id>"}` stands for the option's value.
pub const CONFIG_REF: &str = "$config";

struct Loaded {
    /// The extracted mod folder, so data files find their mod.
    dir: Option<PathBuf>,
    values: Values,
}

static LIVE: RwLock<BTreeMap<String, Loaded>> = RwLock::new(BTreeMap::new());

/// Plugin file name (`<id>.<module>.wasm`) to the mod it came from.
static PLUGINS: RwLock<BTreeMap<String, String>> = RwLock::new(BTreeMap::new());

fn read() -> std::sync::RwLockReadGuard<'static, BTreeMap<String, Loaded>> {
    LIVE.read().unwrap_or_else(PoisonError::into_inner)
}

fn write() -> std::sync::RwLockWriteGuard<'static, BTreeMap<String, Loaded>> {
    LIVE.write().unwrap_or_else(PoisonError::into_inner)
}

/// Loads the values of the extracted mod in `extracted` from
/// `game_dir/config/<id>.toml`. `None` for a mod without config; otherwise
/// what did not fit, as [`ConfigSchema::read_values`] names it.
pub fn load(game_dir: &Path, extracted: &Path) -> Option<(String, Vec<String>)> {
    let manifest = Manifest::parse(&std::fs::read_to_string(extracted.join("melon-mod.toml")).ok()?).ok()?;
    if !manifest.provides.config {
        return None;
    }
    let id = manifest.id().to_owned();
    let schema = match std::fs::read_to_string(extracted.join(CONFIG_SCHEMA))
        .map_err(|e| e.to_string())
        .and_then(|text| ConfigSchema::parse(&text).map_err(|e| e.to_string()))
    {
        Ok(schema) => schema,
        Err(e) => return Some((id, vec![e])),
    };
    let (values, problems) = schema.load(game_dir, &id);
    write().insert(id.clone(), Loaded { dir: Some(extracted.to_path_buf()), values });
    Some((id, problems))
}

/// [`load`] for every folder of `extracted`; problems are logged.
pub fn load_all(game_dir: &Path, extracted: impl IntoIterator<Item = impl AsRef<Path>>) {
    for dir in extracted {
        if let Some((id, problems)) = load(game_dir, dir.as_ref()) {
            for problem in problems {
                tracing::warn!(target: "pumpkin_mod", "config of {id}: {problem}");
            }
        }
    }
}

/// Replaces the values of mod `id`, as a config screen saved them.
pub fn publish(id: &str, values: Values) {
    let mut live = write();
    match live.get_mut(id) {
        Some(loaded) => loaded.values = values,
        None => {
            live.insert(id.to_owned(), Loaded { dir: None, values });
        }
    }
}

/// Notes that the plugin file `path` is a WASM module of mod `id`.
pub fn register_plugin(path: &Path, id: &str) {
    if let Some(name) = path.file_name() {
        PLUGINS
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name.to_string_lossy().into_owned(), id.to_owned());
    }
}

/// The mod whose WASM module the plugin file `path` is; `None` for a plain plugin.
#[must_use]
pub fn plugin_mod(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy();
    PLUGINS.read().unwrap_or_else(PoisonError::into_inner).get(name.as_ref()).cloned()
}

/// The value of option `key` of mod `id`.
#[must_use]
pub fn value(id: &str, key: &str) -> Option<Value> {
    read().get(id)?.values.get(key).cloned()
}

/// Every value of mod `id`.
#[must_use]
pub fn values(id: &str) -> Option<Values> {
    read().get(id).map(|loaded| loaded.values.clone())
}

/// A value as plain text: floats in full precision, list entries one per line.
#[must_use]
pub fn plain_text(value: &Value) -> String {
    match value {
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Text(s) => s.clone(),
        Value::List(items) => items.iter().map(plain_text).collect::<Vec<_>>().join("\n"),
    }
}

/// A value as JSON: lists become arrays.
#[must_use]
pub fn to_json(value: &Value) -> serde_json::Value {
    match value {
        Value::Bool(b) => serde_json::Value::Bool(*b),
        Value::Int(i) => serde_json::Value::from(*i),
        Value::Float(f) => serde_json::Number::from_f64(*f).map_or(serde_json::Value::Null, serde_json::Value::Number),
        Value::Text(s) => serde_json::Value::String(s.clone()),
        Value::List(items) => serde_json::Value::Array(items.iter().map(to_json).collect()),
    }
}

/// The option id when `json` is `{"$config": "<id>"}`.
fn config_ref(json: &serde_json::Value) -> Option<&str> {
    let object = json.as_object()?;
    if object.len() != 1 {
        return None;
    }
    object.get(CONFIG_REF)?.as_str()
}

/// Every option id `json` refers to, in document order.
#[must_use]
pub fn config_refs(json: &serde_json::Value) -> Vec<String> {
    let mut refs = Vec::new();
    collect_refs(json, &mut refs);
    refs
}

fn collect_refs(json: &serde_json::Value, refs: &mut Vec<String>) {
    if let Some(key) = config_ref(json) {
        refs.push(key.to_owned());
        return;
    }
    match json {
        serde_json::Value::Array(items) => items.iter().for_each(|item| collect_refs(item, refs)),
        serde_json::Value::Object(map) => map.values().for_each(|item| collect_refs(item, refs)),
        _ => {}
    }
}

/// Replaces every `{"$config": "<id>"}` in `json` with the value from `values`.
pub fn resolve(json: &mut serde_json::Value, values: &Values) -> Result<(), String> {
    if let Some(key) = config_ref(json) {
        let value = values.get(key).ok_or_else(|| format!("{CONFIG_REF}: no option '{key}'"))?;
        *json = to_json(value);
        return Ok(());
    }
    match json {
        serde_json::Value::Array(items) => items.iter_mut().try_for_each(|item| resolve(item, values)),
        serde_json::Value::Object(map) => map.values_mut().try_for_each(|item| resolve(item, values)),
        _ => Ok(()),
    }
}

/// Fills in the config values of the mod whose extracted folder holds `path`.
/// A file without references stays as it is.
pub fn resolve_file(path: &Path, json: &mut serde_json::Value) -> Result<(), String> {
    if config_refs(json).is_empty() {
        return Ok(());
    }
    let live = read();
    let loaded = live
        .values()
        .find(|loaded| loaded.dir.as_ref().is_some_and(|dir| path.starts_with(dir)))
        .ok_or_else(|| format!("{CONFIG_REF}: the mod has no loaded config"))?;
    resolve(json, &loaded.values)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values() -> Values {
        Values::from([
            ("hardness".to_owned(), Value::Float(7.5)),
            ("glows".to_owned(), Value::Bool(true)),
            ("tags".to_owned(), Value::List(vec![Value::Text("a".into()), Value::Text("b".into())])),
        ])
    }

    #[test]
    fn references_take_the_value_and_its_json_type() {
        let mut json = serde_json::json!({
            "id": "t:b",
            "hardness": {"$config": "hardness"},
            "render": {"solid": {"$config": "glows"}},
            "tags": {"$config": "tags"},
        });
        resolve(&mut json, &values()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"id": "t:b", "hardness": 7.5, "render": {"solid": true}, "tags": ["a", "b"]})
        );
    }

    #[test]
    fn an_unknown_option_is_an_error_and_other_objects_stay() {
        let mut json = serde_json::json!({"a": {"$config": "nope"}});
        assert!(resolve(&mut json, &values()).is_err());
        let mut json = serde_json::json!({"a": {"$config": "glows", "b": 1}});
        resolve(&mut json, &values()).unwrap();
        assert_eq!(json, serde_json::json!({"a": {"$config": "glows", "b": 1}}));
    }

    #[test]
    fn files_find_their_mod_by_folder() {
        let game = tempfile::tempdir().unwrap();
        let dir = game.path().join("mods/.cache/live_t");
        std::fs::create_dir_all(dir.join("data/live_t/blocks")).unwrap();
        std::fs::write(
            dir.join("melon-mod.toml"),
            "[mod]\nid = \"live_t\"\nversion = \"1.0.0\"\napi = 1\n[provides]\nconfig = true\n[origin]\nai = \"none\"\nkind = \"original\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join(CONFIG_SCHEMA),
            "[[category]]\nid = \"c\"\nname = \"C\"\n[[category.option]]\nid = \"size\"\ntype = \"int\"\nmin = 1\nmax = 9\ndefault = 3\n",
        )
        .unwrap();
        std::fs::create_dir_all(game.path().join("config")).unwrap();
        std::fs::write(game.path().join("config/live_t.toml"), "size = 5\n").unwrap();
        let (id, problems) = load(game.path(), &dir).unwrap();
        assert_eq!((id.as_str(), problems.len()), ("live_t", 0), "{problems:?}");
        let file = dir.join("data/live_t/blocks/b.json");
        let mut json = serde_json::json!({"n": {"$config": "size"}});
        resolve_file(&file, &mut json).unwrap();
        assert_eq!(json, serde_json::json!({"n": 5}));
        publish("live_t", Values::from([("size".to_owned(), Value::Int(8))]));
        register_plugin(Path::new("plugins/live_t.server.wasm"), "live_t");
        assert_eq!(plugin_mod(Path::new("other/live_t.server.wasm")).as_deref(), Some("live_t"));
        assert_eq!(plugin_mod(Path::new("plugins/plain.wasm")), None);
        assert_eq!(value("live_t", "size"), Some(Value::Int(8)));
        let mut json = serde_json::json!({"n": {"$config": "size"}});
        assert!(resolve_file(Path::new("elsewhere/b.json"), &mut json).is_err());
    }
}
