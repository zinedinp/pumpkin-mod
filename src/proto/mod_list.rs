//! `minecraft:mod_list` (26.4 `ModListPayload`): what a client reports
//! about its mods for the server's records, vanilla's `ClientDebugInfo`
//! (crash reports, debug output). It decides nothing: the check and the
//! channels stay with [`super::mods`]. Both come from the same
//! [`ModEntry`]s, so what a client reports is what it was checked with.
//!
//! The payload maps an identifier to properties (identifier to text). A
//! Melon client lists itself as [`LOADER`] and each of its mods as
//! `melon:<id>`:
//! - `melon:version`: the version (the client's own for [`LOADER`]);
//! - `melon:side`: `client`, `server` or `both`;
//! - `melon:client`: `required` or `optional`, for a `both` mod;
//! - `melon:adds_ids`: `true` when the mod adds blocks or items;
//! - `melon:fingerprint` on [`LOADER`]: [`Hello::fingerprint`] as 16 hex
//!   digits, when there are extra ids.
//!
//! Vanilla's limits apply: [`MAX_MODS`] entries, [`MAX_PROPERTIES`] each,
//! values up to [`MAX_VALUE`] characters. A value past that is left out.

use std::collections::BTreeMap;

use semver::Version;

use super::mods::{Hello, ModEntry};
use crate::manifest::Side;

/// A mod's properties, by identifier.
pub type Properties = BTreeMap<String, String>;
/// The payload's entries, by mod identifier.
pub type ModList = BTreeMap<String, Properties>;

/// The custom payload's channel.
pub const CHANNEL: &str = "minecraft:mod_list";
/// The namespace of Melon's entries and properties.
pub const NAMESPACE: &str = "melon";
/// The entry of the client itself.
pub const LOADER: &str = "melon:melon";
/// `ModListPayload.MAX_MOD_ENTRY_COUNT`.
pub const MAX_MODS: usize = 8192;
/// `PropertyMap.MAX_PROPERTY_COUNT`.
pub const MAX_PROPERTIES: usize = 32;
/// `PropertyMap`'s longest value, in characters.
pub const MAX_VALUE: usize = 128;

const VERSION: &str = "melon:version";
const SIDE: &str = "melon:side";
const CLIENT: &str = "melon:client";
const ADDS_IDS: &str = "melon:adds_ids";
const FINGERPRINT: &str = "melon:fingerprint";

/// What a client running `hello` reports; `version` is the client's own.
#[must_use]
pub fn of(hello: &Hello, version: &str) -> ModList {
    let mut list = ModList::new();
    let mut loader = Properties::new();
    put(&mut loader, VERSION, version.to_owned());
    if hello.fingerprint != 0 {
        put(
            &mut loader,
            FINGERPRINT,
            format!("{:016x}", hello.fingerprint),
        );
    }
    list.insert(LOADER.to_owned(), loader);
    for entry in hello.mods.iter().take(MAX_MODS - 1) {
        let mut properties = Properties::new();
        put(&mut properties, VERSION, entry.version.to_string());
        put(&mut properties, SIDE, side_name(entry.side).to_owned());
        if entry.side == Side::Both {
            let need = if entry.client_optional {
                "optional"
            } else {
                "required"
            };
            put(&mut properties, CLIENT, need.to_owned());
        }
        if entry.adds_ids {
            put(&mut properties, ADDS_IDS, "true".to_owned());
        }
        list.insert(format!("{NAMESPACE}:{}", entry.id), properties);
    }
    list
}

/// The Melon mods in a reported `list`, by id; entries of other loaders
/// and ones without a readable version or side are skipped.
#[must_use]
pub fn entries(list: &ModList) -> Vec<ModEntry> {
    list.iter()
        .filter(|(key, _)| key.as_str() != LOADER)
        .filter_map(|(key, properties)| {
            let id = key.strip_prefix(NAMESPACE)?.strip_prefix(':')?;
            let version = Version::parse(properties.get(VERSION)?).ok()?;
            let side = match properties.get(SIDE)?.as_str() {
                "client" => Side::Client,
                "server" => Side::Server,
                "both" => Side::Both,
                _ => return None,
            };
            Some(ModEntry {
                id: id.to_owned(),
                version,
                side,
                adds_ids: properties.get(ADDS_IDS).is_some_and(|v| v == "true"),
                client_optional: properties.get(CLIENT).is_some_and(|v| v == "optional"),
            })
        })
        .collect()
}

/// The client's version from [`LOADER`], when a Melon client reported.
#[must_use]
pub fn melon_version(list: &ModList) -> Option<&str> {
    list.get(LOADER)?.get(VERSION).map(String::as_str)
}

fn put(properties: &mut Properties, key: &str, value: String) {
    if value.chars().count() <= MAX_VALUE {
        properties.insert(key.to_owned(), value);
    }
}

const fn side_name(side: Side) -> &'static str {
    match side {
        Side::Client => "client",
        Side::Server => "server",
        Side::Both => "both",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, side: Side, adds_ids: bool, client_optional: bool) -> ModEntry {
        ModEntry {
            id: id.into(),
            version: Version::parse("1.4.0").unwrap(),
            side,
            adds_ids,
            client_optional,
        }
    }

    #[test]
    fn a_client_reports_itself_and_each_mod() {
        let hello = Hello {
            mods: vec![
                entry("bei", Side::Client, false, false),
                entry("glance", Side::Both, false, true),
                entry("machines", Side::Both, true, false),
            ],
            channels: Vec::new(),
            fingerprint: 0x9f3c,
        };
        let list = of(&hello, "0.15.1+mc26.4");
        let props = |key: &str| {
            list[key]
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            props(LOADER),
            [
                "melon:fingerprint=0000000000009f3c",
                "melon:version=0.15.1+mc26.4"
            ]
        );
        assert_eq!(
            props("melon:bei"),
            ["melon:side=client", "melon:version=1.4.0"]
        );
        assert_eq!(
            props("melon:glance"),
            [
                "melon:client=optional",
                "melon:side=both",
                "melon:version=1.4.0"
            ]
        );
        assert_eq!(
            props("melon:machines"),
            [
                "melon:adds_ids=true",
                "melon:client=required",
                "melon:side=both",
                "melon:version=1.4.0"
            ]
        );
        assert_eq!(melon_version(&list), Some("0.15.1+mc26.4"));
        assert_eq!(entries(&list), hello.mods);
    }

    #[test]
    fn without_extra_ids_there_is_no_fingerprint() {
        let list = of(&Hello::default(), "1.0.0");
        assert_eq!(list.len(), 1);
        assert!(!list[LOADER].contains_key(FINGERPRINT));
    }

    #[test]
    fn other_loaders_and_unreadable_entries_are_skipped() {
        let mut list = ModList::new();
        list.insert(
            "fabric:sodium".into(),
            Properties::from([(VERSION.into(), "0.6.0".into())]),
        );
        list.insert(
            "melon:broken".into(),
            Properties::from([(VERSION.into(), "not semver".into())]),
        );
        list.insert(
            "melon:sideless".into(),
            Properties::from([(VERSION.into(), "1.0.0".into())]),
        );
        assert!(entries(&list).is_empty());
        assert_eq!(melon_version(&list), None);
    }

    #[test]
    fn a_value_past_vanilla_s_limit_is_left_out() {
        let list = of(&Hello::default(), &"9".repeat(MAX_VALUE + 1));
        assert!(list[LOADER].is_empty());
    }
}
