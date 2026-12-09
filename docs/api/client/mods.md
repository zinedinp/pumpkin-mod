# Client: mods

[`wit/client/deps/mods/mods.wit`](../../../wit/client/deps/mods/mods.wit) · server counterpart: the datapack (planned)

`data.files(kind)` returns every `data/*/<kind>/**.json` of all loaded mods, by mod, then path. This is how mods extend each other with data: one mod defines a format, any mod ships files in it. `{"$config": ...}` values are already resolved against the shipping mod's config.

```rust
for file in pumpkin_mod_client::data::files("crafting_layout") {
    // file.owner, file.id ("hello:workbench"), file.json
}
```

[BEI](https://github.com/zinedinp/bei) reads its crafting layouts, recipe categories and catalysts this way; its README documents those formats.
