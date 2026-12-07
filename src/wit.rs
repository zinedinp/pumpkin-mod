//! The mod API's WIT (`wit/`), for hosts that keep a generated copy and
//! check it against this one. Packages come in dependency order: each uses
//! only packages before it.

/// The packages of one side, in dependency order.
pub const CLIENT_PACKAGES: &[&str] = &["config", "mods", "items", "gui", "player", "recipes", "world-generation", "loot", "trading", "module"];
/// See [`CLIENT_PACKAGES`].
pub const SERVER_PACKAGES: &[&str] = &["config", "look", "module"];

/// `(path under wit/, text)` of every client file, by package order.
pub const CLIENT: &[(&str, &str)] = &[
    ("client/config/config.wit", include_str!("../wit/client/config/config.wit")),
    ("client/mods/mods.wit", include_str!("../wit/client/mods/mods.wit")),
    ("client/items/items.wit", include_str!("../wit/client/items/items.wit")),
    ("client/gui/key-mappings.wit", include_str!("../wit/client/gui/key-mappings.wit")),
    ("client/gui/menu.wit", include_str!("../wit/client/gui/menu.wit")),
    ("client/gui/panel.wit", include_str!("../wit/client/gui/panel.wit")),
    ("client/gui/text-field.wit", include_str!("../wit/client/gui/text-field.wit")),
    ("client/gui/text.wit", include_str!("../wit/client/gui/text.wit")),
    ("client/gui/types.wit", include_str!("../wit/client/gui/types.wit")),
    ("client/player/player.wit", include_str!("../wit/client/player/player.wit")),
    ("client/recipes/recipes.wit", include_str!("../wit/client/recipes/recipes.wit")),
    ("client/world-generation/ore-generation.wit", include_str!("../wit/client/world-generation/ore-generation.wit")),
    ("client/loot/loot.wit", include_str!("../wit/client/loot/loot.wit")),
    ("client/trading/trading.wit", include_str!("../wit/client/trading/trading.wit")),
    ("client/module/module.wit", include_str!("../wit/client/module/module.wit")),
];

/// `(path under wit/, text)` of every server file, by package order.
pub const SERVER: &[(&str, &str)] = &[
    ("server/config/config.wit", include_str!("../wit/server/config/config.wit")),
    ("server/look/look.wit", include_str!("../wit/server/look/look.wit")),
    ("server/module/module.wit", include_str!("../wit/server/module/module.wit")),
];

#[cfg(test)]
mod tests {
    use super::{CLIENT, CLIENT_PACKAGES, SERVER, SERVER_PACKAGES};
    use std::path::Path;

    /// Resolves every package of a side in order, as the hosts' bindgen does.
    fn resolve(side: &str, packages: &[&str]) -> wit_parser::Resolve {
        let mut resolve = wit_parser::Resolve::default();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("wit").join(side);
        for package in packages {
            if let Err(e) = resolve.push_dir(root.join(package)) {
                panic!("{side}/{package}: {e:?}");
            }
        }
        resolve
    }

    #[test]
    fn client_packages_resolve() {
        let resolve = resolve("client", CLIENT_PACKAGES);
        let module = resolve
            .packages
            .iter()
            .find(|(_, p)| p.name.namespace == "mod-client" && p.name.name == "module")
            .map(|(id, _)| id)
            .expect("module package");
        resolve.select_world(&[module], Some("module")).expect("world");
    }

    #[test]
    fn server_packages_resolve() {
        let resolve = resolve("server", SERVER_PACKAGES);
        let module = resolve
            .packages
            .iter()
            .find(|(_, p)| p.name.namespace == "mod-server" && p.name.name == "module")
            .map(|(id, _)| id)
            .expect("module package");
        for world in ["module", "look-provider"] {
            resolve.select_world(&[module], Some(world)).expect(world);
        }
    }

    #[test]
    fn constants_list_every_file() {
        for (side, list) in [("client", CLIENT), ("server", SERVER)] {
            let mut on_disk = Vec::new();
            collect(&Path::new(env!("CARGO_MANIFEST_DIR")).join("wit").join(side), &mut on_disk);
            assert_eq!(on_disk.len(), list.len(), "{side}: a .wit file is missing from the list");
        }
    }

    fn collect(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("wit dir").flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect(&path, out);
            } else if path.extension().is_some_and(|e| e == "wit") {
                out.push(path);
            }
        }
    }
}
