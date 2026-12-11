# WIT

The module API, one folder per side in the usual WIT layout: the side's own package at the top, the packages it uses in `deps/`. The [docs](../docs/api/README.md) explain each interface.

```text
client/                 mod-client:*@0.3.0, run by Melon
  module.wit            the world `module`: every import, the export `lifecycle`
  deps/                 config  mods  items  gui  player  recipes
                        world-generation  loot  trading  channels
server/                 mod-server:*@0.3.0, run by Pumpkin's mod host
  module.wit            the worlds `module` (export `lifecycle`), `look-provider`
                        and `channel-handler`
  deps/                 config  look  channels
```

Packages that depend on others name them with `use mod-client:items/stack@0.3.0.{item-stack}`. Bindgen tools take the side's folder (`wit/client`, `wit/server`) and find `deps/` themselves.

Where a client interface has a server counterpart, both files say so in their doc comment.

Server modules may also export the Pumpkin plugin world (`pumpkin:plugin@0.2.0`); that WIT lives in Pumpkin, not here.

## Copies in the hosts

Melon and Pumpkin keep generated copies of their side (`crates/melon-mods/wit/client`, `crates/pumpkin-plugin-wit/mod-server`), each file marked GENERATED. `pumpkin_mod::wit::CLIENT` and `pumpkin_mod::wit::SERVER` hold the files of this folder; each host has a test that fails when its copy drifts from them. The guest crates' bindings (`guest/*/src/generated/`) are made from it too, by `tests/guest_bindings.rs`. Edit the WIT here, then refresh the copies and run `PUMPKIN_MOD_BLESS=1 cargo test --test guest_bindings`.

## Versions

A breaking change bumps every package of the side together. A host offers the versions it implements; a module built for another version doesn't load.
