# WIT

The module API, one WIT package per folder, all at version `0.2.0`. The [docs](../docs/api/README.md) explain each interface.

```text
client/                 mod-client:*, run by Melon
  module/               the world `module`: every import, the export `lifecycle`
  config/  mods/  items/  gui/  player/  recipes/
  world-generation/  loot/  trading/
server/                 mod-server:*, run by Pumpkin next to the plugin API
  module/               the worlds `module` and `look-provider`
  config/  look/
```

Packages that depend on others name them with `use mod-client:items/stack@0.2.0.{item-stack}`. Bindgen tools get every folder of a side, dependencies first; the guest crates in [`guest/`](../guest) show the order.

Where a client interface has a server counterpart, both files say so in their doc comment.

## Copies in the hosts

Melon and Pumpkin keep generated copies of their side (`wit/client`, `crates/pumpkin-plugin-wit/mod-server`), each file marked GENERATED. `pumpkin_mod::wit::CLIENT` and `pumpkin_mod::wit::SERVER` hold the files of this folder; each host has a test that fails when its copy drifts from them. The guest crates' bindings (`guest/*/src/generated/`) are made from it too, by `tests/guest_bindings.rs`. Edit the WIT here, then refresh the copies and run `PUMPKIN_MOD_BLESS=1 cargo test --test guest_bindings`.

## Versions

A breaking change bumps every package of the side together. A host offers the versions it implements; a module built for another version doesn't load.
