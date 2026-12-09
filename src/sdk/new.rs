//! A new mod's repository: the mod folder with its manifest and, when
//! asked, a client and a server module that build and do nothing yet.

use std::path::Path;

use super::link::PUMPKIN_MOD_GIT;
use crate::manifest::is_name;

/// What to put in a new mod.
#[derive(Debug, Clone, Copy)]
pub struct NewMod<'a> {
    pub id: &'a str,
    /// A client module (`modules/client/<id>`, Melon's client API).
    pub client: bool,
    /// A server module (`modules/server/<id>`, run by Pumpkin's mod host).
    pub server: bool,
    /// The modules run as native libraries (`[provides.native]`), not WASM.
    pub native: bool,
    /// The server module also uses the Pumpkin plugin API (feature `plugin`).
    pub plugin: bool,
}

/// The files, as `(path in the repository, text)`.
#[must_use]
pub fn files(new: NewMod<'_>) -> Vec<(String, String)> {
    let id = new.id;
    let mut files = vec![
        (".gitignore".to_owned(), "target/\ndist/\n".to_owned()),
        (
            "README.md".to_owned(),
            format!(
                "# {id}\n\nA zip mod for Melon and Pumpkin.\n\n\
                 Pack it with `pumpkin-mod pack` (into `dist/{id}.zip`); \
                 `pumpkin-mod check` checks it without building.\n"
            ),
        ),
        (format!("{id}/melon-mod.toml"), manifest(new)),
    ];
    if new.client {
        files.push((
            format!("{id}/modules/client/{id}/Cargo.toml"),
            cargo_toml(new, "pumpkin-mod-client", "client"),
        ));
        files.push((
            format!("{id}/modules/client/{id}/src/lib.rs"),
            client_lib(id),
        ));
    }
    if new.server {
        files.push((
            format!("{id}/modules/server/{id}/Cargo.toml"),
            cargo_toml(new, "pumpkin-mod-server", "server"),
        ));
        files.push((
            format!("{id}/modules/server/{id}/src/lib.rs"),
            server_lib(new),
        ));
    }
    files
}

/// Writes the files into `repo`, which must not exist or be empty.
///
/// # Errors
/// The id is not valid, `repo` has files, or a file can't be written.
pub fn write(repo: &Path, new: NewMod<'_>) -> Result<(), String> {
    if !is_name(new.id) {
        return Err(format!("id `{}`: 1-64 of a-z, 0-9, `_`, `-`", new.id));
    }
    if repo
        .read_dir()
        .is_ok_and(|mut entries| entries.next().is_some())
    {
        return Err(format!("{} is not empty", repo.display()));
    }
    for (path, text) in files(new) {
        let path = repo.join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn manifest(new: NewMod<'_>) -> String {
    let id = new.id;
    let side = match (new.client, new.server) {
        (true, false) => "client",
        (false, true) => "server",
        _ => "both",
    };
    let sides: Vec<&str> = [("client", new.client), ("server", new.server)]
        .into_iter()
        .filter_map(|(side, wanted)| wanted.then_some(side))
        .collect();
    let mut modules = String::new();
    if !sides.is_empty() {
        modules.push_str("\n[provides.modules]\n");
        for side in &sides {
            modules.extend([*side, " = [\"", id, "\"]\n"]);
        }
    }
    if new.native && !sides.is_empty() {
        let names: Vec<String> = sides
            .iter()
            .map(|side| format!("\"{side}/{id}\""))
            .collect();
        modules.push_str(&format!(
            "\n# Native libraries: not sandboxed, built from source for the player's system.\n\
             [provides.native]\n\
             modules = [{}]\n\
             # prebuilt = [\"linux-x64\", \"windows-x64\", \"macos-arm64\"]\n",
            names.join(", ")
        ));
    }
    format!(
        "[mod]\n\
         id = \"{id}\"\n\
         version = \"0.1.0\"\n\
         name = \"{id}\"\n\
         description = \"\"\n\
         authors = []\n\
         side = \"{side}\"\n\
         api = 2\n\
         # What the mod may do beyond its own data (see pumpkin-mod's README).\n\
         permissions = []\n\
         \n\
         [provides]\n\
         assets = false\n\
         datapack = false\n\
         {modules}\n\
         [origin]\n\
         ai = \"none\"\n\
         kind = \"original\"\n"
    )
}

fn cargo_toml(new: NewMod<'_>, guest: &str, side: &str) -> String {
    let id = new.id;
    let features = if new.plugin && side == "server" {
        ", features = [\"plugin\"]"
    } else {
        ""
    };
    let (builds, opt_level) = if new.native {
        ("as a native library for each target", "3")
    } else {
        ("for wasm32-wasip3", "\"s\"")
    };
    format!(
        "[package]\n\
         name = \"{id}\"\n\
         version = \"0.1.0\"\n\
         edition = \"2024\"\n\
         rust-version = \"1.100.1\"\n\
         publish = false\n\
         description = \"{id}'s {side} module.\"\n\
         \n\
         [lib]\n\
         crate-type = [\"cdylib\"]\n\
         \n\
         # Its own workspace: it builds {builds}.\n\
         [workspace]\n\
         \n\
         [dependencies]\n\
         {guest} = {{ git = \"{PUMPKIN_MOD_GIT}\", branch = \"main\"{features} }}\n\
         \n\
         [profile.release]\n\
         panic = \"abort\"\n\
         lto = true\n\
         codegen-units = 1\n\
         opt-level = {opt_level}\n"
    )
}

fn client_lib(id: &str) -> String {
    format!(
        "//! {id}'s client module: Melon calls it with what happened in the game.\n\
         \n\
         use pumpkin_mod_client::events::Event;\n\
         \n\
         #[derive(Default)]\n\
         struct Module;\n\
         \n\
         impl pumpkin_mod_client::Module for Module {{\n    \
             fn init(&mut self) -> Result<(), String> {{\n        \
                 Ok(())\n    \
             }}\n\
         \n    \
             fn handle(&mut self, events: Vec<Event>) {{\n        \
                 let _ = events;\n    \
             }}\n\
         }}\n\
         \n\
         pumpkin_mod_client::register_module!(Module);\n"
    )
}

fn server_lib(new: NewMod<'_>) -> String {
    let id = new.id;
    let module = format!(
        "//! {id}'s server module: Pumpkin's mod host calls it once per tick.\n\
         \n\
         #[derive(Default)]\n\
         struct Module;\n\
         \n\
         impl pumpkin_mod_server::Module for Module {{\n    \
             fn init(&mut self) -> Result<(), String> {{\n        \
                 Ok(())\n    \
             }}\n\
         \n    \
             fn tick(&mut self, tick: u64) {{\n        \
                 let _ = tick;\n    \
             }}\n\
         }}\n\
         \n\
         pumpkin_mod_server::register_module!(Module);\n"
    );
    if !new.plugin {
        return module;
    }
    format!(
        "{module}\
         \n\
         // The Pumpkin plugin API (feature `plugin`): events, commands, the world.\n\
         use pumpkin_mod_server::plugin::{{Context, Plugin, PluginMetadata, Result, register_plugin}};\n\
         \n\
         struct Events;\n\
         \n\
         impl Plugin for Events {{\n    \
             fn new() -> Self {{\n        \
                 Self\n    \
             }}\n\
         \n    \
             fn metadata(&self) -> PluginMetadata {{\n        \
                 PluginMetadata {{\n            \
                     name: \"{id}\".into(),\n            \
                     version: env!(\"CARGO_PKG_VERSION\").into(),\n            \
                     authors: Vec::new(),\n            \
                     description: env!(\"CARGO_PKG_DESCRIPTION\").into(),\n            \
                     dependencies: Vec::new(),\n            \
                     permissions: Vec::new(),\n        \
                 }}\n    \
             }}\n\
         \n    \
             fn on_load(&self, context: Context) -> impl Future<Output = Result<()>> {{\n        \
                 let _ = context;\n        \
                 std::future::ready(Ok(()))\n    \
             }}\n\
         }}\n\
         \n\
         register_plugin!(Events);\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Manifest;

    #[test]
    fn the_manifest_is_valid_for_every_shape() {
        for (client, server) in [(false, false), (true, false), (false, true), (true, true)] {
            for native in [false, true] {
                let new = NewMod {
                    id: "hello",
                    client,
                    server,
                    native,
                    plugin: false,
                };
                let manifest = Manifest::parse(&manifest(new)).unwrap();
                assert!(manifest.issues().is_empty(), "{:?}", manifest.issues());
                assert_eq!(manifest.provides.modules.client.len(), usize::from(client));
                assert_eq!(manifest.provides.modules.server.len(), usize::from(server));
                let natives = manifest
                    .provides
                    .modules()
                    .filter(|m| m.kind == crate::ModuleKind::Native)
                    .count();
                assert_eq!(
                    natives,
                    if native {
                        usize::from(client) + usize::from(server)
                    } else {
                        0
                    }
                );
            }
        }
    }

    #[test]
    fn writes_into_an_empty_folder_only() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("hello");
        let new = NewMod {
            id: "hello",
            client: true,
            server: true,
            native: false,
            plugin: true,
        };
        write(&repo, new).unwrap();
        assert!(repo.join("hello/modules/client/hello/src/lib.rs").is_file());
        let cargo =
            std::fs::read_to_string(repo.join("hello/modules/server/hello/Cargo.toml")).unwrap();
        assert!(cargo.contains("features = [\"plugin\"]"), "{cargo}");
        let lib =
            std::fs::read_to_string(repo.join("hello/modules/server/hello/src/lib.rs")).unwrap();
        assert!(
            lib.contains("register_module!") && lib.contains("register_plugin!"),
            "{lib}"
        );
        assert!(write(&repo, new).unwrap_err().contains("not empty"));
        let bad = NewMod {
            id: "Bad Id",
            client: false,
            server: false,
            native: false,
            plugin: false,
        };
        assert!(write(&dir.path().join("bad"), bad).is_err());
    }
}
