//! `melon-mod.toml`: what a mod is, what it provides, what it may do, what
//! it needs and where it comes from. The README describes every field.

use crate::target::{TARGETS, is_wasm, resolve_target};
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use thiserror::Error;

/// The newest host API this build offers; `[mod] api` may not be higher.
/// API 2: modules under `[provides.modules]`, run by the mod host (not as
/// plugins), as WASM components or native WIT libraries.
pub const HOST_API: u32 = 2;

/// The oldest host API that has modules (`[provides.modules]`).
pub const MODULES_API: u32 = 2;

/// Top-level keys of the old flat manifests, to tell them apart.
const LEGACY_KEYS: [&str; 3] = ["id", "version", "code"];

/// Why a `melon-mod.toml` is not taken.
#[derive(Debug, Error)]
pub enum ManifestError {
    #[error("melon-mod.toml: {0}")]
    Toml(#[from] toml::de::Error),
    #[error(
        "melon-mod.toml uses the old flat format; move the fields under [mod] and [provides] \
         (see the pumpkin-mod README)"
    )]
    Legacy,
    #[error(
        "melon-mod.toml uses [provides.wasm] of host API 1; list the modules under \
         [provides.modules], move their crates to modules/<side>/<name>/ and set api = 2 \
         (see the pumpkin-mod README)"
    )]
    Api1Modules,
    #[error("melon-mod.toml: {}", .0.join("; "))]
    Invalid(Vec<String>),
}

/// `client`: whether a `both` mod needs its client half.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ClientNeed {
    #[default]
    Required,
    /// The mod also works on the server alone.
    Optional,
}

/// `side`: where a mod runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Client,
    Server,
    #[default]
    Both,
}

impl Side {
    #[must_use]
    pub const fn on_server(self) -> bool {
        matches!(self, Self::Server | Self::Both)
    }

    #[must_use]
    pub const fn on_client(self) -> bool {
        matches!(self, Self::Client | Self::Both)
    }

    /// Whether `self` runs everywhere `other` does.
    #[must_use]
    pub const fn covers(self, other: Self) -> bool {
        (self.on_client() || !other.on_client()) && (self.on_server() || !other.on_server())
    }

    /// Where both `self` and `other` run, if anywhere.
    #[must_use]
    pub const fn overlap(self, other: Self) -> Option<Self> {
        match (
            self.on_client() && other.on_client(),
            self.on_server() && other.on_server(),
        ) {
            (true, true) => Some(Self::Both),
            (true, false) => Some(Self::Client),
            (false, true) => Some(Self::Server),
            (false, false) => None,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Client => "client",
            Self::Server => "server",
            Self::Both => "both",
        }
    }
}

/// Permission names; the network, http, fs and sys ones are Pumpkin's, the
/// client ones gate `wit/client/player/player.wit` `actions`.
const PERMISSIONS: &[&str] = &[
    "network.dns",
    "network.tcp",
    "network.udp",
    "network.tcp.connect",
    "network.tcp.bind",
    "network.udp.connect",
    "network.udp.bind",
    "network.udp.outgoingdatagram",
    "network.loopback",
    "network.outbound",
    "http.outbound",
    "fs.read.data",
    "fs.write.data",
    "sys.env",
    "sys.info",
    "sys.info.cpu",
    "sys.info.ram",
    "sys.info.os",
    "server.remote",
    "client.command",
    "client.inventory",
];

/// One variable: `sys.env.<NAME>`.
const SYS_ENV_PREFIX: &str = "sys.env.";

/// A permission a mod asks for. WASM is held to it; native code only
/// declares it, which is why native mods are warned about.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Permission(String);

impl Permission {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Permission {
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        let variable = name.strip_prefix(SYS_ENV_PREFIX).is_some_and(|v| {
            !v.is_empty() && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        });
        if PERMISSIONS.contains(&name.as_str()) || variable {
            Ok(Self(name))
        } else {
            Err(format!("unknown permission `{name}`"))
        }
    }
}

impl From<Permission> for String {
    fn from(permission: Permission) -> Self {
        permission.0
    }
}

impl fmt::Display for Permission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// `[mod]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModInfo {
    pub id: String,
    pub version: Version,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub license: Option<String>,
    /// A PNG in the zip; `icon.png` when unset and present.
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub side: Side,
    /// For a `both` mod: whether a client must run it too. `optional` lets
    /// clients without it join (the mod check stays silent) and turns a
    /// version conflict into a chat warning; a mod that adds blocks or
    /// items is always required.
    #[serde(default)]
    pub client: ClientNeed,
    /// The host API the mod is written for; it also sets the oldest rustc
    /// that builds its native source (`target::min_rustc`).
    pub api: u32,
    /// A git link for open-source mods.
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub permissions: Vec<Permission>,
}

/// `[provides.modules]`: the bundle's code, one crate per module at
/// `modules/<side>/<name>/`. A module runs as a WASM component unless
/// `[provides.native] modules` names it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modules {
    #[serde(default)]
    pub client: Vec<String>,
    #[serde(default)]
    pub server: Vec<String>,
}

impl Modules {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.client.is_empty() && self.server.is_empty()
    }

    /// Every module with the side it runs on.
    pub fn iter(&self) -> impl Iterator<Item = (Side, &str)> {
        let client = self.client.iter().map(|n| (Side::Client, n.as_str()));
        client.chain(self.server.iter().map(|n| (Side::Server, n.as_str())))
    }
}

/// How a module runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModuleKind {
    /// A WASM component: `modules/<side>/<name>.wasm`, or built from its crate.
    Wasm,
    /// A native library against the same WIT: `native/<triple>/<side>/<lib>`,
    /// or built from its crate. Not sandboxed.
    Native,
}

impl ModuleKind {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Wasm => "wasm",
            Self::Native => "native",
        }
    }
}

/// One module of `[provides.modules]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModuleRef<'a> {
    pub side: Side,
    pub name: &'a str,
    pub kind: ModuleKind,
}

impl ModuleRef<'_> {
    /// `<side>/<name>`, as `[provides.native] modules` names it.
    #[must_use]
    pub fn path(&self) -> String {
        format!("{}/{}", self.side.name(), self.name)
    }
}

/// `[provides.native]`: which modules run as native libraries, built from
/// their crates by default, plus prebuilt targets in `native/<triple>/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Native {
    /// `<side>/<name>` of modules in `[provides.modules]`.
    pub modules: Vec<String>,
    #[serde(default = "yes")]
    pub source: bool,
    /// Target aliases or triples (`linux-x64`, `x86_64-pc-windows-msvc`).
    #[serde(default)]
    pub prebuilt: Vec<String>,
}

const fn yes() -> bool {
    true
}

impl Native {
    /// The triples of [`Self::prebuilt`] that name a known target.
    pub fn prebuilt_triples(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.prebuilt.iter().filter_map(|t| resolve_target(t))
    }
}

/// `[provides]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provides {
    /// `assets/`: models, textures, sounds, lang.
    #[serde(default)]
    pub assets: bool,
    /// `data/`: a datapack, plus the host's data interfaces (blocks, tabs).
    #[serde(default)]
    pub datapack: bool,
    /// `config.toml`: options the host draws a config screen for.
    #[serde(default)]
    pub config: bool,
    #[serde(default)]
    pub modules: Modules,
    #[serde(default)]
    pub native: Option<Native>,
}

impl Provides {
    /// Whether the module `side/name` runs natively.
    #[must_use]
    pub fn is_native(&self, side: Side, name: &str) -> bool {
        self.native.as_ref().is_some_and(|native| {
            native
                .modules
                .iter()
                .any(|m| m.split_once('/') == Some((side.name(), name)))
        })
    }

    /// Every module with its side and kind, client ones first.
    pub fn modules(&self) -> impl Iterator<Item = ModuleRef<'_>> {
        self.modules.iter().map(|(side, name)| ModuleRef {
            side,
            name,
            kind: if self.is_native(side, name) {
                ModuleKind::Native
            } else {
                ModuleKind::Wasm
            },
        })
    }
}

/// A `[dependencies]` entry: `"^1.2"` or `{ version = "^1.2", optional = true }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Dependency {
    Version(VersionReq),
    Detailed(DetailedDependency),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetailedDependency {
    pub version: VersionReq,
    #[serde(default)]
    pub optional: bool,
}

impl Dependency {
    #[must_use]
    pub const fn req(&self) -> &VersionReq {
        match self {
            Self::Version(req) | Self::Detailed(DetailedDependency { version: req, .. }) => req,
        }
    }

    #[must_use]
    pub const fn optional(&self) -> bool {
        matches!(
            self,
            Self::Detailed(DetailedDependency { optional: true, .. })
        )
    }
}

/// `[origin] ai`: how much of the mod an AI wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ai {
    None,
    Assisted,
    Generated,
}

/// `[origin] kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum OriginKind {
    #[default]
    Original,
    /// A port of an existing mod (Java or other).
    Port,
    /// Built anew from what an existing mod does, without its code.
    Cleanroom,
}

/// `[origin]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub ai: Ai,
    #[serde(default)]
    pub kind: OriginKind,
    /// The mod this ports or rebuilds; required unless `kind` is original.
    #[serde(default)]
    pub original: Option<String>,
}

/// Root of `melon-mod.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[serde(rename = "mod")]
    pub info: ModInfo,
    #[serde(default)]
    pub provides: Provides,
    #[serde(default)]
    pub dependencies: BTreeMap<String, Dependency>,
    #[serde(default)]
    pub incompatible: BTreeMap<String, VersionReq>,
    pub origin: Origin,
}

impl Manifest {
    /// Parses and checks a `melon-mod.toml` body.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let manifest: Self = toml::from_str(text).map_err(|e| {
            let table = toml::from_str::<toml::Table>(text).unwrap_or_default();
            let api1_modules = table
                .get("provides")
                .and_then(toml::Value::as_table)
                .is_some_and(|provides| provides.contains_key("wasm"));
            if !table.contains_key("mod") && LEGACY_KEYS.iter().any(|k| table.contains_key(*k)) {
                ManifestError::Legacy
            } else if api1_modules {
                ManifestError::Api1Modules
            } else {
                ManifestError::Toml(e)
            }
        })?;
        let issues = manifest.issues();
        if issues.is_empty() {
            Ok(manifest)
        } else {
            Err(ManifestError::Invalid(issues))
        }
    }

    #[must_use]
    pub fn id(&self) -> &str {
        &self.info.id
    }

    #[must_use]
    pub fn display_name(&self) -> &str {
        self.info.name.as_deref().unwrap_or(&self.info.id)
    }

    /// What breaks the rules the README sets; empty when none.
    #[must_use]
    pub fn issues(&self) -> Vec<String> {
        let mut issues = Vec::new();
        let info = &self.info;
        if !is_name(&info.id) {
            issues.push(format!(
                "[mod] id `{}`: 1-64 of a-z, 0-9, `_`, `-`",
                info.id
            ));
        } else if info.id == "minecraft" {
            issues.push("[mod] id `minecraft` is the game's".into());
        }
        if info.api == 0 || info.api > HOST_API {
            issues.push(format!(
                "[mod] api {}: this host offers 1 to {HOST_API}",
                info.api
            ));
        }
        if let Some(icon) = &info.icon
            && !is_zip_path(icon, ".png")
        {
            issues.push(format!("[mod] icon `{icon}`: a .png path inside the zip"));
        }
        if info.client == ClientNeed::Optional && info.side != Side::Both {
            issues.push(format!(
                "[mod] client = \"optional\" is for a both mod, not a {} one",
                info.side.name()
            ));
        }
        if let Some(source) = &info.source
            && !is_https(source)
        {
            issues.push(format!("[mod] source `{source}`: an https:// link"));
        }
        self.module_issues(&mut issues);
        if let Some(native) = &self.provides.native {
            self.native_module_issues(native, &mut issues);
            native_issues(native, &mut issues);
        }
        self.dependency_issues(&mut issues);
        let origin = &self.origin;
        match (&origin.original, origin.kind) {
            (None, OriginKind::Port | OriginKind::Cleanroom) => {
                issues.push("[origin] original: a link to the mod this is based on".into());
            }
            (Some(link), _) if !is_https(link) => {
                issues.push(format!("[origin] original `{link}`: an https:// link"));
            }
            _ => {}
        }
        issues
    }

    fn module_issues(&self, issues: &mut Vec<String>) {
        let modules = &self.provides.modules;
        let side = self.info.side;
        let has_code = !modules.is_empty() || self.provides.native.is_some();
        if has_code && self.info.api < MODULES_API {
            issues.push(format!(
                "[mod] api {}: modules need api {MODULES_API}",
                self.info.api
            ));
        }
        if !modules.client.is_empty() && !side.on_client() {
            issues.push(format!(
                "[provides.modules] client modules on a {} mod",
                side.name()
            ));
        }
        if !modules.server.is_empty() && !side.on_server() {
            issues.push(format!(
                "[provides.modules] server modules on a {} mod",
                side.name()
            ));
        }
        for (list, name) in [(&modules.client, "client"), (&modules.server, "server")] {
            for (i, module) in list.iter().enumerate() {
                if !is_name(module) {
                    issues.push(format!(
                        "[provides.modules] {name} module `{module}`: a-z, 0-9, `_`, `-`"
                    ));
                } else if list[..i].contains(module) {
                    issues.push(format!("[provides.modules] {name} module `{module}` twice"));
                }
            }
        }
    }

    /// `[provides.native] modules` names modules of `[provides.modules]`, once each.
    fn native_module_issues(&self, native: &Native, issues: &mut Vec<String>) {
        if native.modules.is_empty() {
            issues.push(
                "[provides.native] modules: name the modules that run natively (`server/<name>`)"
                    .into(),
            );
        }
        for (i, path) in native.modules.iter().enumerate() {
            let listed = path.split_once('/').is_some_and(|(side, name)| {
                let list = match side {
                    "client" => &self.provides.modules.client,
                    "server" => &self.provides.modules.server,
                    _ => return false,
                };
                list.iter().any(|m| m == name)
            });
            if !listed {
                issues.push(format!(
                    "[provides.native] module `{path}`: `client/<name>` or `server/<name>` of [provides.modules]"
                ));
            } else if native.modules[..i].contains(path) {
                issues.push(format!("[provides.native] module `{path}` twice"));
            }
        }
    }

    fn dependency_issues(&self, issues: &mut Vec<String>) {
        for (table, ids) in [
            ("dependencies", self.dependencies.keys().collect::<Vec<_>>()),
            ("incompatible", self.incompatible.keys().collect()),
        ] {
            for id in ids {
                if !is_name(id) {
                    issues.push(format!("[{table}] `{id}` is not a mod id"));
                } else if id.as_str() == self.info.id {
                    issues.push(format!("[{table}] names the mod itself"));
                }
            }
        }
        for id in self.incompatible.keys() {
            if self.dependencies.contains_key(id) {
                issues.push(format!("`{id}` is both a dependency and incompatible"));
            }
        }
    }
}

fn native_issues(native: &Native, issues: &mut Vec<String>) {
    if !native.source && native.prebuilt.is_empty() {
        issues.push("[provides.native] source = false needs prebuilt targets".into());
    }
    let mut seen = Vec::new();
    for target in &native.prebuilt {
        match resolve_target(target).filter(|t| !is_wasm(t) && *target != "host") {
            None => {
                let known: Vec<&str> = TARGETS
                    .iter()
                    .filter(|t| !is_wasm(t.triple))
                    .map(|t| t.alias)
                    .collect();
                issues.push(format!(
                    "[provides.native] prebuilt `{target}`: one of {}",
                    known.join(", ")
                ));
            }
            Some(triple) if seen.contains(&triple) => {
                issues.push(format!("[provides.native] prebuilt `{target}` twice"));
            }
            Some(triple) => seen.push(triple),
        }
    }
}

/// A mod id or module name: 1-64 of `a-z0-9_-`.
pub(crate) fn is_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// A relative path with `ext` that stays inside the zip.
fn is_zip_path(path: &str, ext: &str) -> bool {
    path.ends_with(ext)
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains(':')
        && path.split('/').all(|part| !part.is_empty() && part != "..")
}

fn is_https(link: &str) -> bool {
    link.strip_prefix("https://")
        .is_some_and(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))
}

/// Which zips in `mods/` the player turned off.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModsState {
    #[serde(default)]
    pub disabled: Vec<String>,
}

impl ModsState {
    #[must_use]
    pub fn is_enabled(&self, id: &str) -> bool {
        !self.disabled.iter().any(|d| d == id)
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) {
        self.disabled.retain(|d| d != id);
        if !enabled {
            self.disabled.push(id.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str = r#"
[mod]
id = "hello"
version = "0.1.0"
api = 1

[origin]
ai = "none"
"#;

    const FULL: &str = r#"
[mod]
id = "hello"
version = "1.2.3"
name = "Hello Melon"
description = "Says hello"
authors = ["Someone"]
license = "MIT"
icon = "icon.png"
side = "both"
api = 2
source = "https://github.com/example/hello"
permissions = ["fs.write.data", "http.outbound", "sys.env.HOME", "server.remote"]

[provides]
assets = true
datapack = true

[provides.modules]
client = ["hud"]
server = ["logic", "worldgen"]

[provides.native]
modules = ["server/logic"]
prebuilt = ["linux-x64", "x86_64-pc-windows-msvc"]

[dependencies]
other = ">=1.2, <2"
extra = { version = "^0.3", optional = true }

[incompatible]
bad = "*"

[origin]
ai = "assisted"
kind = "port"
original = "https://example.com/mods/hello"
"#;

    /// `FULL` with `from` replaced by `to`.
    fn full_with(from: &str, to: &str) -> String {
        assert!(FULL.contains(from), "{from}");
        FULL.replacen(from, to, 1)
    }

    fn invalid(text: &str) -> Vec<String> {
        match Manifest::parse(text) {
            Err(ManifestError::Invalid(issues)) => issues,
            other => panic!("expected issues, got {other:?}"),
        }
    }

    #[test]
    fn parses_a_minimal_manifest() {
        let m = Manifest::parse(MINIMAL).unwrap();
        assert_eq!(m.id(), "hello");
        assert_eq!(m.info.version, Version::new(0, 1, 0));
        assert_eq!(m.info.side, Side::Both);
        assert_eq!(m.provides, Provides::default());
        assert_eq!(m.origin.kind, OriginKind::Original);
        assert_eq!(m.display_name(), "hello");
    }

    #[test]
    fn parses_a_full_manifest() {
        let m = Manifest::parse(FULL).unwrap();
        assert_eq!(m.display_name(), "Hello Melon");
        assert_eq!(m.info.permissions.len(), 4);
        let kinds: Vec<(Side, &str, ModuleKind)> = m
            .provides
            .modules()
            .map(|r| (r.side, r.name, r.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                (Side::Client, "hud", ModuleKind::Wasm),
                (Side::Server, "logic", ModuleKind::Native),
                (Side::Server, "worldgen", ModuleKind::Wasm),
            ]
        );
        let native = m.provides.native.as_ref().unwrap();
        assert!(native.source, "source is the default");
        assert_eq!(
            native.prebuilt_triples().collect::<Vec<_>>(),
            ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]
        );
        assert!(m.dependencies["extra"].optional());
        assert!(!m.dependencies["other"].optional());
        assert!(
            m.dependencies["other"]
                .req()
                .matches(&Version::new(1, 9, 0))
        );
        assert!(
            !m.dependencies["other"]
                .req()
                .matches(&Version::new(2, 0, 0))
        );
        assert_eq!(m.origin.ai, Ai::Assisted);
    }

    #[test]
    fn the_old_flat_format_is_named() {
        let old = "id = \"hello\"\nversion = \"0.1.0\"\ncode = \"source\"\n";
        assert!(matches!(Manifest::parse(old), Err(ManifestError::Legacy)));
    }

    #[test]
    fn api_1_modules_are_named() {
        let old = MINIMAL.replace(
            "[origin]",
            "[provides.wasm]\nserver = [\"logic\"]\n\n[origin]",
        );
        assert!(matches!(
            Manifest::parse(&old),
            Err(ManifestError::Api1Modules)
        ));
        // Content alone still reads with api 1.
        assert!(Manifest::parse(MINIMAL).is_ok());
    }

    #[test]
    fn unknown_fields_and_values_are_refused() {
        for (from, to) in [
            ("license = \"MIT\"", "licence = \"MIT\""),
            ("version = \"1.2.3\"", "version = \"1.2\""),
            ("side = \"both\"", "side = \"all\""),
            ("\"http.outbound\"", "\"http.inbound\""),
            ("\"sys.env.HOME\"", "\"sys.env.\""),
            ("ai = \"assisted\"", "ai = \"some\""),
            ("other = \">=1.2, <2\"", "other = \"one\""),
        ] {
            let text = full_with(from, to);
            assert!(
                matches!(Manifest::parse(&text), Err(ManifestError::Toml(_))),
                "{to}"
            );
        }
        let no_origin = MINIMAL.replace("[origin]\nai = \"none\"\n", "");
        assert!(matches!(
            Manifest::parse(&no_origin),
            Err(ManifestError::Toml(_))
        ));
    }

    #[test]
    fn each_rule_is_checked() {
        for (from, to, issue) in [
            ("id = \"hello\"", "id = \"Hello\"", "id"),
            ("id = \"hello\"", "id = \"minecraft\"", "game's"),
            ("api = 2", "api = 9", "api"),
            ("api = 2", "api = 1", "modules need api 2"),
            ("icon = \"icon.png\"", "icon = \"../icon.png\"", "icon"),
            (
                "source = \"https://github.com/example/hello\"",
                "source = \"git@x\"",
                "source",
            ),
            ("side = \"both\"", "side = \"server\"", "client modules"),
            (
                "side = \"both\"",
                "side = \"server\"\nclient = \"optional\"",
                "for a both mod",
            ),
            (
                "server = [\"logic\", \"worldgen\"]",
                "server = [\"logic\", \"logic\"]",
                "twice",
            ),
            ("client = [\"hud\"]", "client = [\"H U D\"]", "module"),
            (
                "prebuilt = [\"linux-x64\", \"x86_64-pc-windows-msvc\"]",
                "source = false\nprebuilt = []",
                "prebuilt targets",
            ),
            (
                "modules = [\"server/logic\"]",
                "modules = []",
                "name the modules",
            ),
            (
                "modules = [\"server/logic\"]",
                "modules = [\"server/hud\"]",
                "module `server/hud`",
            ),
            (
                "modules = [\"server/logic\"]",
                "modules = [\"logic\"]",
                "module `logic`",
            ),
            (
                "modules = [\"server/logic\"]",
                "modules = [\"server/logic\", \"server/logic\"]",
                "twice",
            ),
            ("\"linux-x64\"", "\"wasm\"", "prebuilt `wasm`"),
            (
                "\"linux-x64\"",
                "\"x86_64-unknown-linux-gnu\", \"linux-x64\"",
                "twice",
            ),
            ("other = ", "hello = ", "itself"),
            ("bad = \"*\"", "other = \"*\"", "both a dependency"),
            (
                "original = \"https://example.com/mods/hello\"",
                "",
                "original",
            ),
            (
                "original = \"https://example.com/mods/hello\"",
                "original = \"example.com\"",
                "https",
            ),
        ] {
            let issues = invalid(&full_with(from, to));
            assert!(issues.iter().any(|i| i.contains(issue)), "{to}: {issues:?}");
        }
    }

    #[test]
    fn sides_cover_and_overlap() {
        assert!(Side::Both.covers(Side::Client));
        assert!(!Side::Server.covers(Side::Both));
        assert!(Side::Client.covers(Side::Client));
        assert_eq!(Side::Client.overlap(Side::Server), None);
        assert_eq!(Side::Both.overlap(Side::Server), Some(Side::Server));
    }
}
