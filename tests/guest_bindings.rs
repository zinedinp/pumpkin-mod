//! The guest crates' bindings (`guest/*/src/generated/`) are made from
//! `wit/` here, so mods don't build wit-bindgen's macro. Fails when a file is
//! stale; `PUMPKIN_MOD_BLESS=1` rewrites them.

use std::path::{Path, PathBuf};

use pumpkin_mod::wit::{CLIENT_PACKAGES, SERVER_PACKAGES};
use wit_bindgen_core::wit_parser::Resolve;
use wit_bindgen_core::{Files, WorldGenerator};

/// One generated file: its world and options.
struct Bindings {
    side: &'static str,
    packages: &'static [&'static str],
    package: &'static str,
    world: &'static str,
    pub_export_macro: bool,
    out: &'static str,
}

const BINDINGS: &[Bindings] = &[
    Bindings {
        side: "client",
        packages: CLIENT_PACKAGES,
        package: "mod-client:module",
        world: "module",
        pub_export_macro: true,
        out: "guest/client/src/generated/module.rs",
    },
    Bindings {
        side: "server",
        packages: SERVER_PACKAGES,
        package: "mod-server:module",
        world: "module",
        pub_export_macro: false,
        out: "guest/server/src/generated/module.rs",
    },
    Bindings {
        side: "server",
        packages: SERVER_PACKAGES,
        package: "mod-server:module",
        world: "look-provider",
        pub_export_macro: true,
        out: "guest/server/src/generated/look_provider.rs",
    },
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The file's text, as `wit_bindgen::generate!` would expand it.
fn generate(bindings: &Bindings) -> String {
    let mut resolve = Resolve::default();
    let dir = root().join("wit").join(bindings.side);
    for package in bindings.packages {
        if let Err(e) = resolve.push_dir(dir.join(package)) {
            panic!("{}/{package}: {e:?}", bindings.side);
        }
    }
    let package = resolve
        .packages
        .iter()
        .find(|(_, p)| format!("{}:{}", p.name.namespace, p.name.name) == bindings.package)
        .map(|(id, _)| id)
        .expect("package");
    let world = resolve.select_world(&[package], Some(bindings.world)).expect("world");
    let opts = wit_bindgen_rust::Opts {
        format: true,
        generate_all: true,
        pub_export_macro: bindings.pub_export_macro,
        ..wit_bindgen_rust::Opts::default()
    };
    let mut files = Files::default();
    opts.build().generate(&mut resolve, world, &mut files).expect("generate");
    let (_, source) = files.iter().next().expect("one file");
    let source = std::str::from_utf8(source).expect("utf-8");
    format!(
        "// GENERATED from pumpkin-mod wit/{} (world `{}/{}`) by wit-bindgen-rust {}; do not edit.\n\
         // Remake it with `PUMPKIN_MOD_BLESS=1 cargo test --test guest_bindings` in pumpkin-mod.\n\n{source}",
        bindings.side,
        bindings.package,
        bindings.world,
        WIT_BINDGEN_VERSION,
    )
}

/// The wit-bindgen the guest crates use; generator and runtime must match.
const WIT_BINDGEN_VERSION: &str = "0.63";

#[test]
fn guest_bindings_match_the_wit() {
    let bless = std::env::var_os("PUMPKIN_MOD_BLESS").is_some();
    let mut stale = Vec::new();
    for bindings in BINDINGS {
        let text = generate(bindings);
        let path = root().join(bindings.out);
        let current = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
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
        let manifest = std::fs::read_to_string(Path::new(&root()).join("guest").join(side).join("Cargo.toml"))
            .expect("guest manifest");
        assert!(
            manifest.contains(&format!("wit-bindgen = {{ version = \"{WIT_BINDGEN_VERSION}\", default-features = false")),
            "guest/{side} must use wit-bindgen {WIT_BINDGEN_VERSION} without default features (no macro), as the generator does"
        );
    }
}
