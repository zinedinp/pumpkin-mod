//! Which `wit-bindgen` worlds a native library exports, read from its symbols without `dlopen`.

use std::fmt::Write as _;
use std::path::Path;

use object::{NameOrOrdinal, Object, ObjectSymbol};

const WORLD_SYMBOL_PREFIX: &str = "__wit_bindgen_world_";

/// Whether the native shared library at `path` exports the `wit-bindgen` world `world`.
///
/// `world` is written `namespace:package@version/world`, for example
/// `mod-server:module@0.3.0/module`. Reads the symbols without `dlopen`. One library can export
/// several worlds.
#[must_use]
pub fn exports_native_wit_world(path: &Path, world: &str) -> bool {
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    exports_native_wit_world_in_bytes(&bytes, world)
}

/// The symbol name `wit-bindgen` gives the metadata of `world`: `-` becomes `_`, other bytes
/// outside `[A-Za-z0-9_]` become `X` and two hex digits.
fn world_symbol(world: &str) -> String {
    let mut symbol = String::from(WORLD_SYMBOL_PREFIX);
    for byte in world.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' => symbol.push(char::from(byte)),
            b'-' => symbol.push('_'),
            _ => {
                let _ = write!(symbol, "X{byte:02X}");
            }
        }
    }
    symbol
}

fn exports_native_wit_world_in_bytes(bytes: &[u8], world: &str) -> bool {
    let Ok(file) = object::File::parse(bytes) else {
        return false;
    };
    let wanted = world_symbol(world);
    file.exports().is_ok_and(|exports| {
        exports.flatten().any(|export| {
            export_name_str(&export).is_some_and(|name| normalized_symbol_name(name) == wanted)
        })
    }) || file.dynamic_symbols().any(|sym| {
        sym.is_definition()
            && sym
                .name()
                .is_ok_and(|name| normalized_symbol_name(name) == wanted)
    })
}

fn normalized_symbol_name(name: &str) -> &str {
    // Mach-O (and 32-bit COFF) prepend a leading underscore to C symbols.
    name.strip_prefix('_').map_or(name, |stripped| {
        if stripped.starts_with(WORLD_SYMBOL_PREFIX) {
            stripped
        } else {
            name
        }
    })
}

fn export_name_str<'a>(export: &'a object::Export<'a>) -> Option<&'a str> {
    let NameOrOrdinal::Name(bytes) = export.name() else {
        return None;
    };
    std::str::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::{exports_native_wit_world, normalized_symbol_name, world_symbol};

    #[test]
    fn world_symbols_are_mangled_like_wit_bindgen() {
        assert_eq!(
            world_symbol("mod-server:module@0.3.0/module"),
            "__wit_bindgen_world_mod_serverX3AmoduleX400X2E3X2E0X2Fmodule"
        );
        assert_eq!(
            world_symbol("pumpkin:plugin@0.2.0/plugin"),
            "__wit_bindgen_world_pumpkinX3ApluginX400X2E2X2E0X2Fplugin"
        );
    }

    #[test]
    fn mach_o_underscore_is_dropped_only_from_world_symbols() {
        assert_eq!(
            normalized_symbol_name("___wit_bindgen_world_a"),
            "__wit_bindgen_world_a"
        );
        assert_eq!(normalized_symbol_name("_main"), "_main");
    }

    #[test]
    fn libraries_without_the_world_do_not_match() {
        let missing = std::path::Path::new("/nonexistent/pumpkin-mod-native/lib.so");
        assert!(!exports_native_wit_world(
            missing,
            "mod-server:module@0.3.0/module"
        ));
        // The test binary is a valid object without any wit-bindgen world.
        assert!(
            std::env::current_exe()
                .is_ok_and(|exe| !exports_native_wit_world(&exe, "mod-server:module@0.3.0/module"))
        );
    }
}
