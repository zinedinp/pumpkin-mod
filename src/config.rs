//! A mod's `config.toml`: its options, grouped into categories and groups,
//! each with a type, a default, limits and how it is edited. The host draws
//! the config screen from it (in the launcher and in game) and keeps the
//! values in `config/<id>.toml`; a mod writes no UI code.

use crate::manifest::Side;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// The schema's file in the zip.
pub const CONFIG_SCHEMA: &str = "config.toml";

/// Why a `config.toml` is not taken.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("config.toml: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("config.toml: {}", .0.join("; "))]
    Invalid(Vec<String>),
}

/// When a changed value takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Apply {
    /// At once.
    #[default]
    Instant,
    /// After the chunks are rebuilt.
    Chunks,
    /// After the resource packs are reloaded.
    Assets,
    /// After the world is opened again.
    World,
    /// After the game is started again.
    Restart,
}

/// How a bool is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoolControl {
    #[default]
    Tickbox,
    YesNo,
    OnOff,
    TrueFalse,
}

/// How a number is edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NumberControl {
    #[default]
    Slider,
    Field,
}

/// How a choice is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChoiceControl {
    #[default]
    Cycle,
    Dropdown,
}

/// What a list holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ListEntry {
    Text,
    Int,
    Float,
}

/// A stored value.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    /// Text, a choice, a colour (`#rrggbb` / `#aarrggbb`) or a key.
    Text(String),
    List(Vec<Self>),
}

impl Value {
    fn to_toml(&self) -> toml::Value {
        match self {
            Self::Bool(b) => toml::Value::Boolean(*b),
            Self::Int(i) => toml::Value::Integer(*i),
            Self::Float(f) => toml::Value::Float(*f),
            Self::Text(s) => toml::Value::String(s.clone()),
            Self::List(l) => toml::Value::Array(l.iter().map(Self::to_toml).collect()),
        }
    }

    /// How the value reads in a text box: floats with at most three
    /// decimals, lists comma-separated.
    #[must_use]
    pub fn to_text(&self) -> String {
        match self {
            Self::Bool(b) => b.to_string(),
            Self::Int(i) => i.to_string(),
            Self::Float(f) => float_text(*f),
            Self::Text(s) => s.clone(),
            Self::List(items) => items
                .iter()
                .map(Self::to_text)
                .collect::<Vec<_>>()
                .join(", "),
        }
    }

    /// A text box's content as a value of `kind`; the option still checks
    /// its limits. `None` for kinds without a box and for text that is no
    /// number where one is wanted.
    #[must_use]
    pub fn from_text(kind: &Kind, text: &str) -> Option<Self> {
        let text = text.trim();
        let float = |s: &str| s.parse::<f64>().ok().filter(|f| f.is_finite());
        match kind {
            Kind::Int { .. } => text.parse().ok().map(Self::Int),
            Kind::Float { .. } => float(text).map(Self::Float),
            Kind::Text { .. } | Kind::Color { .. } | Kind::Key { .. } => {
                Some(Self::Text(text.to_owned()))
            }
            Kind::List { entry, .. } => text
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| match entry {
                    ListEntry::Text => Some(Self::Text(s.to_owned())),
                    ListEntry::Int => s.parse().ok().map(Self::Int),
                    ListEntry::Float => float(s).map(Self::Float),
                })
                .collect::<Option<Vec<_>>>()
                .map(Self::List),
            Kind::Bool { .. } | Kind::Choice { .. } | Kind::Label => None,
        }
    }
}

/// At most three decimals, without trailing zeros.
fn float_text(f: f64) -> String {
    let text = format!("{f:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

/// An option's type and what goes with it.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Bool {
        default: bool,
        control: BoolControl,
    },
    Int {
        default: i64,
        min: i64,
        max: i64,
        step: i64,
        control: NumberControl,
    },
    Float {
        default: f64,
        min: f64,
        max: f64,
        /// 0: any value.
        step: f64,
        control: NumberControl,
    },
    Text {
        default: String,
        max_length: Option<u32>,
    },
    Choice {
        default: String,
        values: Vec<String>,
        control: ChoiceControl,
    },
    Color {
        default: String,
        alpha: bool,
    },
    /// A key binding, as vanilla names keys (`key.keyboard.g`).
    Key {
        default: String,
    },
    List {
        entry: ListEntry,
        default: Vec<Value>,
        min_entries: u32,
        max_entries: Option<u32>,
    },
    /// Text only, no value.
    Label,
}

/// One option.
#[derive(Debug, Clone, PartialEq)]
pub struct OptionSpec {
    /// Unique in the mod; the key in `config/<id>.toml`.
    pub id: String,
    /// A translation key, or the text itself when the mod has none for it.
    pub name: String,
    pub description: Option<String>,
    /// A PNG in the zip shown with the description.
    pub image: Option<String>,
    /// Which side reads it.
    pub side: Side,
    pub apply: Apply,
    /// Only editable while this bool option is on.
    pub enabled_if: Option<String>,
    pub kind: Kind,
}

/// A group of options, folded or not.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub collapsed: bool,
    pub options: Vec<OptionSpec>,
}

/// A category: a tab of the config screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub tooltip: Option<String>,
    /// Options outside any group, shown first.
    pub options: Vec<OptionSpec>,
    pub groups: Vec<Group>,
}

/// A whole `config.toml`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigSchema {
    pub categories: Vec<Category>,
}

/// The values of a mod's options, by option id.
pub type Values = BTreeMap<String, Value>;

/// Where a mod's values live in a game or server folder.
#[must_use]
pub fn values_path(dir: &Path, id: &str) -> PathBuf {
    dir.join("config").join(format!("{id}.toml"))
}

// What the file says, before the types are checked.

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSchema {
    #[serde(default)]
    category: Vec<RawCategory>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCategory {
    id: String,
    name: String,
    #[serde(default)]
    tooltip: Option<String>,
    #[serde(default)]
    option: Vec<RawOption>,
    #[serde(default)]
    group: Vec<RawGroup>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGroup {
    id: String,
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    collapsed: bool,
    #[serde(default)]
    option: Vec<RawOption>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOption {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    image: Option<String>,
    #[serde(default)]
    side: Side,
    #[serde(default)]
    apply: Apply,
    #[serde(default)]
    enabled_if: Option<String>,
    #[serde(default)]
    default: Option<toml::Value>,
    #[serde(default)]
    min: Option<toml::Value>,
    #[serde(default)]
    max: Option<toml::Value>,
    #[serde(default)]
    step: Option<toml::Value>,
    #[serde(default)]
    control: Option<String>,
    #[serde(default)]
    values: Option<Vec<String>>,
    #[serde(default)]
    max_length: Option<u32>,
    #[serde(default)]
    alpha: Option<bool>,
    #[serde(default)]
    entry: Option<ListEntry>,
    #[serde(default)]
    min_entries: Option<u32>,
    #[serde(default)]
    max_entries: Option<u32>,
}

/// The fields each type may set, beside the common ones.
fn allowed_fields(kind: &str) -> Option<&'static [&'static str]> {
    Some(match kind {
        "bool" => &["default", "control"],
        "int" | "float" => &["default", "min", "max", "step", "control"],
        "text" => &["default", "max_length"],
        "choice" => &["default", "values", "control"],
        "color" => &["default", "alpha"],
        "key" => &["default"],
        "list" => &["default", "entry", "min_entries", "max_entries"],
        "label" => &[],
        _ => return None,
    })
}

impl RawOption {
    /// The type-specific fields this option sets.
    fn set_fields(&self) -> Vec<&'static str> {
        [
            ("default", self.default.is_some()),
            ("min", self.min.is_some()),
            ("max", self.max.is_some()),
            ("step", self.step.is_some()),
            ("control", self.control.is_some()),
            ("values", self.values.is_some()),
            ("max_length", self.max_length.is_some()),
            ("alpha", self.alpha.is_some()),
            ("entry", self.entry.is_some()),
            ("min_entries", self.min_entries.is_some()),
            ("max_entries", self.max_entries.is_some()),
        ]
        .into_iter()
        .filter(|&(_, set)| set)
        .map(|(name, _)| name)
        .collect()
    }

    fn into_spec(self, issues: &mut Vec<String>) -> Option<OptionSpec> {
        let at = format!("option {}", self.id);
        let Some(allowed) = allowed_fields(&self.kind) else {
            issues.push(format!(
                "{at}: type `{}` is not one of bool, int, float, text, choice, color, key, list, label",
                self.kind
            ));
            return None;
        };
        for field in self.set_fields() {
            if !allowed.contains(&field) {
                issues.push(format!(
                    "{at}: `{field}` does not go with type {}",
                    self.kind
                ));
            }
        }
        let kind = self.kind(&at, issues)?;
        Some(OptionSpec {
            name: self.name.unwrap_or_else(|| self.id.clone()),
            id: self.id,
            description: self.description,
            image: self.image,
            side: self.side,
            apply: self.apply,
            enabled_if: self.enabled_if,
            kind,
        })
    }

    fn kind(&self, at: &str, issues: &mut Vec<String>) -> Option<Kind> {
        let mut bad = |what: String| {
            issues.push(format!("{at}: {what}"));
            None::<Kind>
        };
        let control = self.control.as_deref();
        Some(match self.kind.as_str() {
            "bool" => Kind::Bool {
                default: match &self.default {
                    None => false,
                    Some(toml::Value::Boolean(b)) => *b,
                    Some(_) => return bad("default must be true or false".into()),
                },
                control: match parse_control(control) {
                    Ok(c) => c,
                    Err(e) => return bad(e),
                },
            },
            "int" => {
                let int = |v: &Option<toml::Value>, name: &str| match v {
                    None => Ok(None),
                    Some(toml::Value::Integer(i)) => Ok(Some(*i)),
                    Some(_) => Err(format!("{name} must be an integer")),
                };
                let (default, min, max, step) = match (
                    int(&self.default, "default"),
                    int(&self.min, "min"),
                    int(&self.max, "max"),
                    int(&self.step, "step"),
                ) {
                    (Ok(d), Ok(lo), Ok(hi), Ok(s)) => (d, lo, hi, s),
                    (Err(e), ..) | (_, Err(e), ..) | (_, _, Err(e), _) | (.., Err(e)) => {
                        return bad(e);
                    }
                };
                let (Some(min), Some(max)) = (min, max) else {
                    return bad("needs min and max".into());
                };
                let default = default.unwrap_or(min);
                let step = step.unwrap_or(1);
                if min > max || !(min..=max).contains(&default) || step < 1 {
                    return bad("needs min <= default <= max and step >= 1".into());
                }
                Kind::Int {
                    default,
                    min,
                    max,
                    step,
                    control: match parse_control(control) {
                        Ok(c) => c,
                        Err(e) => return bad(e),
                    },
                }
            }
            "float" => {
                let float = |v: &Option<toml::Value>| match v {
                    None => Ok(None),
                    Some(toml::Value::Float(f)) if f.is_finite() => Ok(Some(*f)),
                    Some(toml::Value::Integer(i)) => Ok(Some(int_to_float(*i))),
                    Some(_) => Err("numbers must be finite".to_owned()),
                };
                let (default, min, max, step) = match (
                    float(&self.default),
                    float(&self.min),
                    float(&self.max),
                    float(&self.step),
                ) {
                    (Ok(d), Ok(lo), Ok(hi), Ok(s)) => (d, lo, hi, s),
                    (Err(e), ..) | (_, Err(e), ..) | (_, _, Err(e), _) | (.., Err(e)) => {
                        return bad(e);
                    }
                };
                let (Some(min), Some(max)) = (min, max) else {
                    return bad("needs min and max".into());
                };
                let default = default.unwrap_or(min);
                let step = step.unwrap_or(0.0);
                if min > max || !(min..=max).contains(&default) || step < 0.0 {
                    return bad("needs min <= default <= max and step >= 0".into());
                }
                Kind::Float {
                    default,
                    min,
                    max,
                    step,
                    control: match parse_control(control) {
                        Ok(c) => c,
                        Err(e) => return bad(e),
                    },
                }
            }
            "text" => {
                let default = match &self.default {
                    None => String::new(),
                    Some(toml::Value::String(s)) => s.clone(),
                    Some(_) => return bad("default must be text".into()),
                };
                if self
                    .max_length
                    .is_some_and(|m| default.chars().count() > m as usize)
                {
                    return bad("default is longer than max_length".into());
                }
                Kind::Text {
                    default,
                    max_length: self.max_length,
                }
            }
            "choice" => {
                let values = self.values.clone().unwrap_or_default();
                if values.is_empty() {
                    return bad("needs values".into());
                }
                let default = match &self.default {
                    None => values[0].clone(),
                    Some(toml::Value::String(s)) if values.contains(s) => s.clone(),
                    Some(_) => return bad("default must be one of values".into()),
                };
                Kind::Choice {
                    default,
                    values,
                    control: match parse_control(control) {
                        Ok(c) => c,
                        Err(e) => return bad(e),
                    },
                }
            }
            "color" => {
                let alpha = self.alpha.unwrap_or(false);
                let default = match &self.default {
                    None if alpha => "#ffffffff".to_owned(),
                    None => "#ffffff".to_owned(),
                    Some(toml::Value::String(s)) if is_color(s, alpha) => s.to_ascii_lowercase(),
                    Some(_) => {
                        return bad(format!(
                            "default must be {}",
                            if alpha { "#aarrggbb" } else { "#rrggbb" }
                        ));
                    }
                };
                Kind::Color { default, alpha }
            }
            "key" => match &self.default {
                Some(toml::Value::String(s)) if is_key(s) => Kind::Key { default: s.clone() },
                None => Kind::Key {
                    default: "key.keyboard.unknown".into(),
                },
                Some(_) => return bad("default must be a key like key.keyboard.g".into()),
            },
            "list" => {
                let Some(entry) = self.entry else {
                    return bad("needs entry: text, int or float".into());
                };
                let default = match &self.default {
                    None => Vec::new(),
                    Some(toml::Value::Array(items)) => {
                        let mut out = Vec::new();
                        for item in items {
                            match list_item(entry, item) {
                                Some(v) => out.push(v),
                                None => return bad(format!("default holds a non-{entry:?} entry")),
                            }
                        }
                        out
                    }
                    Some(_) => return bad("default must be a list".into()),
                };
                let min_entries = self.min_entries.unwrap_or(0);
                let fits = |n: usize| {
                    n >= min_entries as usize && self.max_entries.is_none_or(|m| n <= m as usize)
                };
                if !fits(default.len()) {
                    return bad("default has fewer or more entries than allowed".into());
                }
                Kind::List {
                    entry,
                    default,
                    min_entries,
                    max_entries: self.max_entries,
                }
            }
            _ => Kind::Label,
        })
    }
}

/// A control named in the file, or the type's default.
fn parse_control<T: for<'de> Deserialize<'de> + Default>(name: Option<&str>) -> Result<T, String> {
    match name {
        None => Ok(T::default()),
        Some(name) => T::deserialize(toml::Value::String(name.to_owned()))
            .map_err(|_| format!("control `{name}` does not fit this type")),
    }
}

/// `i` as a float; integers past 2^53 lose their last digits.
fn int_to_float(i: i64) -> f64 {
    i.to_string().parse().unwrap_or(0.0)
}

fn list_item(entry: ListEntry, item: &toml::Value) -> Option<Value> {
    match (entry, item) {
        (ListEntry::Text, toml::Value::String(s)) => Some(Value::Text(s.clone())),
        (ListEntry::Int, toml::Value::Integer(i)) => Some(Value::Int(*i)),
        (ListEntry::Float, toml::Value::Float(f)) if f.is_finite() => Some(Value::Float(*f)),
        (ListEntry::Float, toml::Value::Integer(i)) => Some(Value::Float(int_to_float(*i))),
        _ => None,
    }
}

fn is_color(s: &str, alpha: bool) -> bool {
    let digits = if alpha { 8 } else { 6 };
    s.strip_prefix('#')
        .is_some_and(|hex| hex.len() == digits && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn is_key(s: &str) -> bool {
    s.strip_prefix("key.")
        .and_then(|rest| rest.split_once('.'))
        .is_some_and(|(device, name)| matches!(device, "keyboard" | "mouse") && !name.is_empty())
}

/// 1-64 of `a-z0-9_-`, as mod ids.
fn is_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

impl OptionSpec {
    /// The value it starts with; `None` for a label.
    #[must_use]
    pub fn default_value(&self) -> Option<Value> {
        Some(match &self.kind {
            Kind::Bool { default, .. } => Value::Bool(*default),
            Kind::Int { default, .. } => Value::Int(*default),
            Kind::Float { default, .. } => Value::Float(*default),
            Kind::Text { default, .. }
            | Kind::Choice { default, .. }
            | Kind::Color { default, .. }
            | Kind::Key { default } => Value::Text(default.clone()),
            Kind::List { default, .. } => Value::List(default.clone()),
            Kind::Label => return None,
        })
    }

    /// [`Self::check`] for a value a screen made.
    pub fn check_value(&self, value: &Value) -> Result<Value, String> {
        self.check(&value.to_toml())
    }

    /// `value` as this option takes it, or why not. Numbers outside the
    /// limits are refused, not clamped: a hand-edited file says so.
    pub fn check(&self, value: &toml::Value) -> Result<Value, String> {
        let wrong = || Err(format!("{}: {value} does not fit", self.id));
        match (&self.kind, value) {
            (Kind::Bool { .. }, toml::Value::Boolean(b)) => Ok(Value::Bool(*b)),
            (Kind::Int { min, max, .. }, toml::Value::Integer(i)) if (min..=max).contains(&i) => {
                Ok(Value::Int(*i))
            }
            (Kind::Float { min, max, .. }, toml::Value::Float(f)) if (min..=max).contains(&f) => {
                Ok(Value::Float(*f))
            }
            (Kind::Float { min, max, .. }, toml::Value::Integer(i))
                if (min..=max).contains(&&int_to_float(*i)) =>
            {
                Ok(Value::Float(int_to_float(*i)))
            }
            (Kind::Text { max_length, .. }, toml::Value::String(s))
                if max_length.is_none_or(|m| s.chars().count() <= m as usize) =>
            {
                Ok(Value::Text(s.clone()))
            }
            (Kind::Choice { values, .. }, toml::Value::String(s)) if values.contains(s) => {
                Ok(Value::Text(s.clone()))
            }
            (Kind::Color { alpha, .. }, toml::Value::String(s)) if is_color(s, *alpha) => {
                Ok(Value::Text(s.to_ascii_lowercase()))
            }
            (Kind::Key { .. }, toml::Value::String(s)) if is_key(s) => Ok(Value::Text(s.clone())),
            (
                Kind::List {
                    entry,
                    min_entries,
                    max_entries,
                    ..
                },
                toml::Value::Array(items),
            ) => {
                let n = items.len();
                if n < *min_entries as usize || max_entries.is_some_and(|m| n > m as usize) {
                    return wrong();
                }
                items
                    .iter()
                    .map(|item| list_item(*entry, item).ok_or(()))
                    .collect::<Result<Vec<_>, ()>>()
                    .map(Value::List)
                    .or_else(|()| wrong())
            }
            _ => wrong(),
        }
    }
}

impl ConfigSchema {
    /// Parses and checks a `config.toml` body.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let raw: RawSchema = toml::from_str(text)?;
        let mut issues = Vec::new();
        let options = |raw: Vec<RawOption>, issues: &mut Vec<String>| -> Vec<OptionSpec> {
            raw.into_iter()
                .filter_map(|o| o.into_spec(issues))
                .collect()
        };
        let categories: Vec<Category> = raw
            .category
            .into_iter()
            .map(|c| Category {
                options: options(c.option, &mut issues),
                groups: c
                    .group
                    .into_iter()
                    .map(|g| Group {
                        options: options(g.option, &mut issues),
                        id: g.id,
                        name: g.name,
                        description: g.description,
                        collapsed: g.collapsed,
                    })
                    .collect(),
                id: c.id,
                name: c.name,
                tooltip: c.tooltip,
            })
            .collect();
        let schema = Self { categories };
        schema.check_ids(&mut issues);
        if issues.is_empty() {
            Ok(schema)
        } else {
            Err(ConfigError::Invalid(issues))
        }
    }

    fn check_ids(&self, issues: &mut Vec<String>) {
        let mut categories = Vec::new();
        let mut groups = Vec::new();
        let mut options = Vec::new();
        let mut unique = |seen: &mut Vec<String>, what: &str, id: &str| {
            if !is_name(id) {
                issues.push(format!("{what} id `{id}`: 1-64 of a-z, 0-9, `_`, `-`"));
            } else if seen.iter().any(|s| s == id) {
                issues.push(format!("{what} id `{id}` twice"));
            } else {
                seen.push(id.to_owned());
            }
        };
        for category in &self.categories {
            unique(&mut categories, "category", &category.id);
            for group in &category.groups {
                unique(&mut groups, "group", &group.id);
            }
        }
        for option in self.options() {
            unique(&mut options, "option", &option.id);
        }
        for option in self.options() {
            if let Some(other) = &option.enabled_if {
                let is_bool = self
                    .option(other)
                    .is_some_and(|o| matches!(o.kind, Kind::Bool { .. }));
                if !is_bool {
                    issues.push(format!(
                        "option {}: enabled_if `{other}` is no bool option",
                        option.id
                    ));
                }
            }
            if let Some(image) = &option.image
                && !image.ends_with(".png")
            {
                issues.push(format!(
                    "option {}: image must be a .png in the zip",
                    option.id
                ));
            }
            if matches!(option.kind, Kind::Key { .. }) && option.side.on_server() {
                issues.push(format!(
                    "option {}: a key is client-only (side = \"client\")",
                    option.id
                ));
            }
        }
    }

    /// Every option, in screen order.
    pub fn options(&self) -> impl Iterator<Item = &OptionSpec> {
        self.categories.iter().flat_map(|c| {
            c.options
                .iter()
                .chain(c.groups.iter().flat_map(|g| g.options.iter()))
        })
    }

    #[must_use]
    pub fn option(&self, id: &str) -> Option<&OptionSpec> {
        self.options().find(|o| o.id == id)
    }

    /// Every option at its default.
    #[must_use]
    pub fn defaults(&self) -> Values {
        self.options()
            .filter_map(|o| Some((o.id.clone(), o.default_value()?)))
            .collect()
    }

    /// The values a `config/<id>.toml` body holds, defaults for the rest.
    /// Unknown keys and values that do not fit are left out and named.
    #[must_use]
    pub fn read_values(&self, text: &str) -> (Values, Vec<String>) {
        let mut values = self.defaults();
        let mut problems = Vec::new();
        let table = match toml::from_str::<toml::Table>(text) {
            Ok(table) => table,
            Err(e) => {
                problems.push(format!("unreadable, all defaults: {}", e.message()));
                return (values, problems);
            }
        };
        for (key, raw) in &table {
            match self.option(key) {
                Some(option) if !matches!(option.kind, Kind::Label) => match option.check(raw) {
                    Ok(value) => {
                        values.insert(key.clone(), value);
                    }
                    Err(e) => problems.push(format!("{e}, default kept")),
                },
                _ => problems.push(format!("{key}: no such option, left out")),
            }
        }
        (values, problems)
    }

    /// `values` as a `config/<id>.toml` body, in screen order, each with
    /// its name as a comment.
    #[must_use]
    pub fn write_values(&self, values: &Values) -> String {
        let mut out = String::new();
        for option in self.options() {
            let Some(value) = values.get(&option.id) else {
                continue;
            };
            let _ = writeln!(out, "# {}", option.name);
            let _ = writeln!(out, "{} = {}\n", option.id, value.to_toml());
        }
        out
    }

    /// The values in `dir/config/<id>.toml`, defaults where missing.
    #[must_use]
    pub fn load(&self, dir: &Path, id: &str) -> (Values, Vec<String>) {
        match std::fs::read_to_string(values_path(dir, id)) {
            Ok(text) => self.read_values(&text),
            Err(_) => (self.defaults(), Vec::new()),
        }
    }

    /// Writes `values` to `dir/config/<id>.toml`.
    pub fn save(&self, dir: &Path, id: &str, values: &Values) -> std::io::Result<()> {
        let path = values_path(dir, id);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, self.write_values(values))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_read_and_write_as_box_text() {
        let list = Kind::List {
            entry: ListEntry::Int,
            default: Vec::new(),
            min_entries: 0,
            max_entries: None,
        };
        let numbers = Value::from_text(&list, "1, 2,3").unwrap();
        assert_eq!(
            numbers,
            Value::List(vec![Value::Int(1), Value::Int(2), Value::Int(3)])
        );
        assert_eq!(numbers.to_text(), "1, 2, 3");
        assert_eq!(Value::from_text(&list, "1, x"), None);
        let float = Kind::Float {
            default: 0.0,
            min: 0.0,
            max: 1.0,
            step: 0.0,
            control: NumberControl::Field,
        };
        assert_eq!(Value::from_text(&float, " 0.5 "), Some(Value::Float(0.5)));
        assert_eq!(Value::from_text(&float, "NaN"), None);
        assert_eq!(Value::Float(2.5).to_text(), "2.5");
        assert_eq!(Value::Float(3.0).to_text(), "3");
        assert_eq!(Value::Float(-0.0001).to_text(), "0");
    }

    const SCHEMA: &str = r##"
[[category]]
id = "general"
name = "config.hello.general"

[[category.option]]
id = "enabled"
type = "bool"
default = true
control = "on_off"

[[category.group]]
id = "frame"
name = "config.hello.frame"

[[category.group.option]]
id = "hardness"
type = "float"
min = 0.5
max = 50
default = 5
step = 0.5
apply = "world"
side = "server"
enabled_if = "enabled"

[[category.group.option]]
id = "glow"
type = "int"
min = 0
max = 15
control = "field"

[[category.group.option]]
id = "mode"
type = "choice"
values = ["calm", "loud"]
control = "dropdown"

[[category.group.option]]
id = "tint"
type = "color"
default = "#FF8800"

[[category.group.option]]
id = "dodge"
type = "key"
default = "key.keyboard.g"
side = "client"

[[category.group.option]]
id = "blocked"
type = "list"
entry = "text"
default = ["minecraft:stone"]
max_entries = 8

[[category.group.option]]
id = "note"
type = "label"
name = "config.hello.note"
"##;

    fn schema() -> ConfigSchema {
        ConfigSchema::parse(SCHEMA).unwrap_or_else(|e| panic!("{e}"))
    }

    fn invalid(text: &str) -> Vec<String> {
        match ConfigSchema::parse(text) {
            Err(ConfigError::Invalid(issues)) => issues,
            other => panic!("expected issues, got {other:?}"),
        }
    }

    #[test]
    fn a_schema_parses_with_its_defaults() {
        let s = schema();
        assert_eq!(s.options().count(), 8);
        let d = s.defaults();
        assert_eq!(d["enabled"], Value::Bool(true));
        assert_eq!(d["hardness"], Value::Float(5.0));
        assert_eq!(d["glow"], Value::Int(0));
        assert_eq!(d["mode"], Value::Text("calm".into()));
        assert_eq!(d["tint"], Value::Text("#ff8800".into()));
        assert_eq!(
            d["blocked"],
            Value::List(vec![Value::Text("minecraft:stone".into())])
        );
        assert!(!d.contains_key("note"), "a label has no value");
        let hardness = s.option("hardness").unwrap();
        assert_eq!(
            (hardness.side, hardness.apply),
            (Side::Server, Apply::World)
        );
        assert_eq!(
            s.option("enabled").unwrap().name,
            "enabled",
            "the id stands in for a name"
        );
    }

    #[test]
    fn values_round_trip_and_bad_ones_keep_defaults() {
        let s = schema();
        let mut values = s.defaults();
        values.insert("glow".into(), Value::Int(7));
        values.insert("blocked".into(), Value::List(vec![]));
        let text = s.write_values(&values);
        let (read, problems) = s.read_values(&text);
        assert_eq!(read, values);
        assert!(problems.is_empty(), "{problems:?}");

        let glow = s.option("glow").unwrap();
        assert_eq!(glow.check_value(&Value::Int(15)), Ok(Value::Int(15)));
        assert!(glow.check_value(&Value::Int(16)).is_err());

        let (read, problems) =
            s.read_values("glow = 99\nmode = \"silent\"\nextra = 1\nhardness = 2\n");
        assert_eq!(read["glow"], Value::Int(0));
        assert_eq!(read["mode"], Value::Text("calm".into()));
        assert_eq!(read["hardness"], Value::Float(2.0));
        assert_eq!(problems.len(), 3, "{problems:?}");
    }

    #[test]
    fn values_live_in_the_config_folder() {
        let dir = tempfile::tempdir().unwrap();
        let s = schema();
        let (values, problems) = s.load(dir.path(), "hello");
        assert_eq!(values, s.defaults());
        assert!(problems.is_empty());
        let mut values = values;
        values.insert("enabled".into(), Value::Bool(false));
        s.save(dir.path(), "hello", &values).unwrap();
        assert!(values_path(dir.path(), "hello").ends_with("config/hello.toml"));
        assert_eq!(s.load(dir.path(), "hello").0, values);
    }

    #[test]
    fn each_rule_is_checked() {
        let option = |body: &str| {
            format!(
                "[[category]]\nid = \"c\"\nname = \"c\"\n[[category.option]]\nid = \"o\"\n{body}\n"
            )
        };
        for (body, issue) in [
            ("type = \"number\"", "not one of"),
            ("type = \"bool\"\nmin = 1", "does not go with"),
            ("type = \"bool\"\ndefault = 1", "true or false"),
            ("type = \"int\"\nmin = 0", "min and max"),
            (
                "type = \"int\"\nmin = 0\nmax = 5\ndefault = 9",
                "min <= default",
            ),
            (
                "type = \"float\"\nmin = 0\nmax = 1\ncontrol = \"dropdown\"",
                "control",
            ),
            ("type = \"choice\"", "needs values"),
            (
                "type = \"choice\"\nvalues = [\"a\"]\ndefault = \"b\"",
                "one of values",
            ),
            ("type = \"color\"\ndefault = \"#fff\"", "#rrggbb"),
            ("type = \"key\"\ndefault = \"g\"", "key.keyboard"),
            ("type = \"key\"", "client-only"),
            ("type = \"list\"", "needs entry"),
            (
                "type = \"list\"\nentry = \"int\"\ndefault = [\"x\"]",
                "non-Int",
            ),
            (
                "type = \"text\"\nmax_length = 2\ndefault = \"long\"",
                "max_length",
            ),
            ("type = \"bool\"\nenabled_if = \"x\"", "no bool option"),
            ("type = \"bool\"\nimage = \"a.jpg\"", ".png"),
        ] {
            let issues = invalid(&option(body));
            assert!(
                issues.iter().any(|i| i.contains(issue)),
                "{body}: {issues:?}"
            );
        }
        let twice = format!(
            "{}[[category.option]]\nid = \"o\"\ntype = \"label\"\n",
            option("type = \"label\"")
        );
        assert!(invalid(&twice).iter().any(|i| i.contains("twice")));
        assert!(matches!(
            ConfigSchema::parse("[[category]]\nid = \"c\"\nname = \"c\"\ncolour = 1\n"),
            Err(ConfigError::Toml(_))
        ));
    }
}
