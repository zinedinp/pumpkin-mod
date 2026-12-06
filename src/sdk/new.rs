//! A new mod's repository: the mod folder with its manifest and, when
//! asked, a client and a server module that build and do nothing yet.

use std::path::Path;

use super::link::PUMPKIN_MOD_GIT;
use crate::manifest::is_name;

/// What to put in a new mod.
#[derive(Debug, Clone, Copy)]
pub struct NewMod<'a> {
    pub id: &'a str,
    /// A client module (`wasm/client/<id>`, Melon's client API).
    pub client: bool,
    /// A server module (`wasm/server/<id>`, the Pumpkin plugin API and the mod's own).
    pub server: bool,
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
        files.push((format!("{id}/wasm/client/{id}/Cargo.toml"), cargo_toml(id, "pumpkin-mod-client", "client")));
        files.push((format!("{id}/wasm/client/{id}/src/lib.rs"), client_lib(id)));
    }
    if new.server {
        files.push((format!("{id}/wasm/server/{id}/Cargo.toml"), cargo_toml(id, "pumpkin-mod-server", "server")));
        files.push((format!("{id}/wasm/server/{id}/src/lib.rs"), server_lib(id)));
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
    if repo.read_dir().is_ok_and(|mut entries| entries.next().is_some()) {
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
    let mut wasm = String::new();
    if new.client || new.server {
        wasm.push_str("\n[provides.wasm]\n");
        for (side, wanted) in [("client", new.client), ("server", new.server)] {
            if wanted {
                wasm.extend([side, " = [\"", id, "\"]\n"]);
            }
        }
    }
    format!(
        "[mod]\n\
         id = \"{id}\"\n\
         version = \"0.1.0\"\n\
         name = \"{id}\"\n\
         description = \"\"\n\
         authors = []\n\
         side = \"{side}\"\n\
         api = 1\n\
         # What the mod may do beyond its own data (see pumpkin-mod's README).\n\
         permissions = []\n\
         \n\
         [provides]\n\
         assets = false\n\
         datapack = false\n\
         {wasm}\n\
         [origin]\n\
         ai = \"none\"\n\
         kind = \"original\"\n"
    )
}

fn cargo_toml(id: &str, guest: &str, side: &str) -> String {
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
         # Its own workspace: it builds for wasm32-wasip3.\n\
         [workspace]\n\
         \n\
         [dependencies]\n\
         {guest} = {{ git = \"{PUMPKIN_MOD_GIT}\", branch = \"main\" }}\n\
         \n\
         [profile.release]\n\
         panic = \"abort\"\n\
         lto = true\n\
         codegen-units = 1\n\
         opt-level = \"s\"\n"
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

fn server_lib(id: &str) -> String {
    format!(
        "//! {id}'s server module: a Pumpkin plugin with the mod's own interfaces.\n\
         \n\
         use pumpkin_mod_server::{{Context, Plugin, PluginMetadata, Result, register_plugin}};\n\
         \n\
         struct Module;\n\
         \n\
         impl Plugin for Module {{\n    \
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
         register_plugin!(Module);\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Manifest;

    #[test]
    fn the_manifest_is_valid_for_every_shape() {
        for (client, server) in [(false, false), (true, false), (false, true), (true, true)] {
            let new = NewMod { id: "hello", client, server };
            let manifest = Manifest::parse(&manifest(new)).unwrap();
            assert!(manifest.issues().is_empty(), "{:?}", manifest.issues());
            assert_eq!(manifest.provides.wasm.client.len(), usize::from(client));
            assert_eq!(manifest.provides.wasm.server.len(), usize::from(server));
        }
    }

    #[test]
    fn writes_into_an_empty_folder_only() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("hello");
        let new = NewMod { id: "hello", client: true, server: true };
        write(&repo, new).unwrap();
        assert!(repo.join("hello/wasm/client/hello/src/lib.rs").is_file());
        assert!(repo.join("hello/wasm/server/hello/Cargo.toml").is_file());
        assert!(write(&repo, new).unwrap_err().contains("not empty"));
        assert!(write(&dir.path().join("bad"), NewMod { id: "Bad Id", client: false, server: false }).is_err());
    }
}
