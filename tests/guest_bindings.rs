//! The guest crates' bindings (`guest/*/src/generated/`) are made from
//! `wit/` here, so mods don't build wit-bindgen's macro. Fails when a file is
//! stale; `PUMPKIN_MOD_BLESS=1` rewrites them.

use std::path::{Path, PathBuf};

use wit_bindgen_core::wit_parser::Resolve;
use wit_bindgen_core::{Files, WorldGenerator};

/// One generated file: its world and options.
struct Bindings {
    side: &'static str,
    package: &'static str,
    world: &'static str,
    pub_export_macro: bool,
    /// Interfaces taken from another generated file instead of made again:
    /// `(interface, Rust path)`.
    with: &'static [(&'static str, &'static str)],
    out: &'static str,
}

const BINDINGS: &[Bindings] = &[
    Bindings {
        side: "client",
        package: "mod-client:module",
        world: "module",
        pub_export_macro: true,
        with: &[],
        out: "guest/client/src/generated/module.rs",
    },
    Bindings {
        side: "server",
        package: "mod-server:module",
        world: "module",
        pub_export_macro: true,
        with: &[],
        out: "guest/server/src/generated/module.rs",
    },
    Bindings {
        side: "server",
        package: "mod-server:module",
        world: "look-provider",
        pub_export_macro: true,
        with: &[],
        out: "guest/server/src/generated/look_provider.rs",
    },
    Bindings {
        side: "server",
        package: "mod-server:module",
        world: "channel-handler",
        pub_export_macro: true,
        // The packet types of `module`'s `channels` import, so a handler
        // sends what it got without converting.
        with: &[(
            "mod-server:channels/types@0.3.0",
            "crate::wit::mod_server::channels::types",
        )],
        out: "guest/server/src/generated/channel_handler.rs",
    },
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The file's text, as `wit_bindgen::generate!` would expand it.
fn generate(bindings: &Bindings) -> String {
    let mut resolve = Resolve::default();
    let dir = root().join("wit").join(bindings.side);
    let (package, _) = resolve
        .push_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e:?}", bindings.side));
    let name = &resolve.packages[package].name;
    assert_eq!(
        format!("{}:{}", name.namespace, name.name),
        bindings.package
    );
    let world = resolve
        .select_world(&[package], Some(bindings.world))
        .expect("world");
    let opts = wit_bindgen_rust::Opts {
        format: true,
        generate_all: true,
        pub_export_macro: bindings.pub_export_macro,
        with: bindings
            .with
            .iter()
            .map(|(interface, path)| {
                (
                    (*interface).to_owned(),
                    wit_bindgen_rust::WithOption::Path((*path).to_owned()),
                )
            })
            .collect(),
        ..wit_bindgen_rust::Opts::default()
    };
    let mut files = Files::default();
    opts.build()
        .generate(&mut resolve, world, &mut files)
        .expect("generate");
    let (_, source) = files.iter().next().expect("one file");
    let source = std::str::from_utf8(source).expect("utf-8");
    format!(
        "// GENERATED from pumpkin-mod wit/{} (world `{}/{}`) by wit-bindgen-rust {}; do not edit.\n\
         // Remake it with `PUMPKIN_MOD_BLESS=1 cargo test --test guest_bindings` in pumpkin-mod.\n\n{source}",
        bindings.side, bindings.package, bindings.world, WIT_BINDGEN_VERSION,
    )
}

/// The wit-bindgen the guest crates use; generator and runtime must match.
const WIT_BINDGEN_VERSION: &str = "0.64";

#[test]
fn guest_bindings_match_the_wit() {
    let bless = std::env::var_os("PUMPKIN_MOD_BLESS").is_some();
    let mut stale = Vec::new();
    for bindings in BINDINGS {
        let text = generate(bindings);
        let path = root().join(bindings.out);
        let current = std::fs::read_to_string(&path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        if current == text {
            continue;
        }
        if bless {
            std::fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
            std::fs::write(&path, text).expect("write bindings");
        } else {
            stale.push(bindings.out);
        }
    }
    assert!(
        stale.is_empty(),
        "stale guest bindings {stale:?}: run `PUMPKIN_MOD_BLESS=1 cargo test --test guest_bindings`"
    );
}

#[test]
fn guest_crates_use_the_same_wit_bindgen() {
    for side in ["client", "server"] {
        let manifest = std::fs::read_to_string(
            Path::new(&root())
                .join("guest")
                .join(side)
                .join("Cargo.toml"),
        )
        .expect("guest manifest");
        assert!(
            manifest.contains(&format!(
                "wit-bindgen = {{ version = \"{WIT_BINDGEN_VERSION}\", default-features = false"
            )),
            "guest/{side} must use wit-bindgen {WIT_BINDGEN_VERSION} without default features (no macro), as the generator does"
        );
    }
}
