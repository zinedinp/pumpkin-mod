# The `pumpkin-mod` tool

> Early alpha: commands and options may change.

One tool starts, checks, links and packs mods. A mod repository then holds only the mod: no packer crate of its own.

```sh
cargo install --git https://github.com/zinedinp/pumpkin-mod --no-default-features pumpkin-mod
```

`--no-default-features` leaves out what only the game needs to register mods, so the tool builds in about a minute.

## Commands

| Command | What it does |
| --- | --- |
| `pumpkin-mod new <id> [--client] [--server] [--native] [--plugin]` | A new repository `<id>/` with the mod folder `<id>/<id>/`, its `melon-mod.toml` and, when asked, a client and a server module (`modules/<side>/<id>/`) that build and do nothing yet. `--native` makes them native modules, `--plugin` gives the server module the Pumpkin plugin API. `--dir <repo>` puts it elsewhere. |
| `pumpkin-mod check` | Checks the manifest and the folder as packing does, without building. |
| `pumpkin-mod pack` | Builds the WASM modules, and the native ones for each prebuilt target `melon-mod.toml` lists, checks the folder and writes `dist/<id>.zip`. `--targets` and `--out` choose others. |
| `pumpkin-mod link <pumpkin-mod> [--pumpkin <Pumpkin>]` | Points the mod's modules at local checkouts of pumpkin-mod (and Pumpkin's plugin API, for server modules with the feature `plugin`), while you change both. |
| `pumpkin-mod unlink` | Points them back at git. |

Each command works on the mod folder (the one with `melon-mod.toml`) or on a folder with exactly one such folder, by default the current one.

## Linking

`link` adds a marked `[patch]` block to each module's `Cargo.toml` and updates its lock; `unlink` removes the block and updates the lock again. `pack` refuses a linked mod, as its source would only build on your machine: unlink first, or pack with `--linked` for a test zip you keep to yourself.

## Build times

The guest crates bring their bindings already generated, so a module does not build wit-bindgen's macro. A new client or server module builds from scratch in a few seconds. Server modules with the feature `plugin` still build the macro once, through Pumpkin's plugin API.

The bindings are made from [`wit/`](../wit/README.md) by `tests/guest_bindings.rs`. After changing the WIT, remake them with `PUMPKIN_MOD_BLESS=1 cargo test --test guest_bindings`; the test fails while they are stale.
