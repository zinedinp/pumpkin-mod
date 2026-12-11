//! The mod API's WIT (`wit/`), for hosts that keep a generated copy and
//! check it against this one. Each side is one folder in the usual WIT
//! layout: its package at the top, the packages it uses in `deps/`, so
//! bindgen tools take the folder as is.

/// `(path under wit/, text)` of every client file.
pub const CLIENT: &[(&str, &str)] = &[
    (
        "client/module.wit",
        include_str!("../wit/client/module.wit"),
    ),
    (
        "client/deps/config/config.wit",
        include_str!("../wit/client/deps/config/config.wit"),
    ),
    (
        "client/deps/mods/mods.wit",
        include_str!("../wit/client/deps/mods/mods.wit"),
    ),
    (
        "client/deps/items/items.wit",
        include_str!("../wit/client/deps/items/items.wit"),
    ),
    (
        "client/deps/gui/key-mappings.wit",
        include_str!("../wit/client/deps/gui/key-mappings.wit"),
    ),
    (
        "client/deps/gui/menu.wit",
        include_str!("../wit/client/deps/gui/menu.wit"),
    ),
    (
        "client/deps/gui/panel.wit",
        include_str!("../wit/client/deps/gui/panel.wit"),
    ),
    (
        "client/deps/gui/text-field.wit",
        include_str!("../wit/client/deps/gui/text-field.wit"),
    ),
    (
        "client/deps/gui/clipboard.wit",
        include_str!("../wit/client/deps/gui/clipboard.wit"),
    ),
    (
        "client/deps/channels/channels.wit",
        include_str!("../wit/client/deps/channels/channels.wit"),
    ),
    (
        "client/deps/gui/text.wit",
        include_str!("../wit/client/deps/gui/text.wit"),
    ),
    (
        "client/deps/gui/types.wit",
        include_str!("../wit/client/deps/gui/types.wit"),
    ),
    (
        "client/deps/player/player.wit",
        include_str!("../wit/client/deps/player/player.wit"),
    ),
    (
        "client/deps/recipes/recipes.wit",
        include_str!("../wit/client/deps/recipes/recipes.wit"),
    ),
    (
        "client/deps/world-generation/ore-generation.wit",
        include_str!("../wit/client/deps/world-generation/ore-generation.wit"),
    ),
    (
        "client/deps/loot/loot.wit",
        include_str!("../wit/client/deps/loot/loot.wit"),
    ),
    (
        "client/deps/trading/trading.wit",
        include_str!("../wit/client/deps/trading/trading.wit"),
    ),
];

/// `(path under wit/, text)` of every server file.
pub const SERVER: &[(&str, &str)] = &[
    (
        "server/module.wit",
        include_str!("../wit/server/module.wit"),
    ),
    (
        "server/deps/config/config.wit",
        include_str!("../wit/server/deps/config/config.wit"),
    ),
    (
        "server/deps/look/look.wit",
        include_str!("../wit/server/deps/look/look.wit"),
    ),
    (
        "server/deps/channels/channels.wit",
        include_str!("../wit/server/deps/channels/channels.wit"),
    ),
];

/// The package of the client folder's top (`mod-client:module`) and its worlds.
pub const CLIENT_WORLDS: (&str, &[&str]) = ("mod-client:module", &["module"]);
/// The package of the server folder's top (`mod-server:module`) and its worlds.
pub const SERVER_WORLDS: (&str, &[&str]) = (
    "mod-server:module",
    &["module", "look-provider", "channel-handler"],
);

#[cfg(test)]
mod tests {
    use super::{CLIENT, CLIENT_WORLDS, SERVER, SERVER_WORLDS};
    use std::path::Path;

    /// Resolves a side's folder as the hosts' bindgen does.
    fn resolve(side: &str, (package, worlds): (&str, &[&str])) {
        let mut resolve = wit_parser::Resolve::default();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("wit").join(side);
        let (id, _) = resolve
            .push_dir(&dir)
            .unwrap_or_else(|e| panic!("{side}: {e:?}"));
        let top = &resolve.packages[id].name;
        assert_eq!(format!("{}:{}", top.namespace, top.name), package);
        for world in worlds {
            resolve.select_world(&[id], Some(world)).expect(world);
        }
    }

    #[test]
    fn client_folder_resolves() {
        resolve("client", CLIENT_WORLDS);
    }

    #[test]
    fn server_folder_resolves() {
        resolve("server", SERVER_WORLDS);
    }

    #[test]
    fn constants_list_every_file() {
        for (side, list) in [("client", CLIENT), ("server", SERVER)] {
            let mut on_disk = Vec::new();
            collect(
                &Path::new(env!("CARGO_MANIFEST_DIR")).join("wit").join(side),
                &mut on_disk,
            );
            assert_eq!(
                on_disk.len(),
                list.len(),
                "{side}: a .wit file is missing from the list"
            );
            for path in on_disk {
                let rel = path
                    .strip_prefix(Path::new(env!("CARGO_MANIFEST_DIR")).join("wit"))
                    .unwrap();
                let rel = rel.to_string_lossy().replace('\\', "/");
                assert!(list.iter().any(|(p, _)| *p == rel), "{rel} is not listed");
            }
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
