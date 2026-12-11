# Module API

> Early alpha: the interfaces may still change before 1.0.

A zip mod's modules see the game only through the interfaces below: WIT files in [`wit/`](../../wit/README.md), both sides at version `0.3.0`. A module is a WebAssembly component on WASI 0.3 (`wasm32-wasip3`) or, when `[provides.native]` names it, a native library built from the same crate against the same WIT.

- **Client modules** run in Melon, one store each, on a thread of their own. The game never waits for them: a module's panels are held lists the host draws every frame, and what it asks the game to do waits in a queue.
- **Server modules** run in Pumpkin's mod host, apart from its plugins: `init` once, `tick` once per server tick, `shutdown` at the end. A module that wants what a Pumpkin plugin can do (events, players, worlds, commands) opts in to the plugin API (`pumpkin:plugin@0.2.0`) as well.

Write modules with the guest crates of this repository:

| Side | Crate | World |
| --- | --- | --- |
| Client | [`guest/client`](../../guest/client) (`pumpkin-mod-client`) | `mod-client:module/module` |
| Server | [`guest/server`](../../guest/server) (`pumpkin-mod-server`) | `mod-server:module/module`, `mod-server:module/look-provider` (feature `look`), `mod-server:module/channel-handler` (feature `channels`); with the feature `plugin` also `pumpkin:plugin/plugin` |

With the feature `plugin`, `pumpkin-mod-server` forwards the plugin API unchanged (`pumpkin_mod_server::plugin`), so a server module needs this one crate.

[`pumpkin-mod pack`](../tool.md) builds every WASM module listed in `[provides.modules]` for `wasm32-wasip3` and puts it at `modules/<side>/<name>.wasm`, and every native one for each prebuilt target at `native/<triple>/<side>/`; `pumpkin-mod new --client --server` starts both (`--native` for native modules, `--plugin` for the plugin API).

## Interfaces

Where one side has a counterpart on the other, both pages link it.

| Area | Client | Server |
| --- | --- | --- |
| The module | [module](client/module.md): events, `init`, `handle` | [module](server/module.md): `init`, `tick`, `shutdown`; the plugin API when it opts in |
| Config | [config](client/config.md) | [config](server/config.md) |
| Data of all mods | [mods](client/mods.md) | the datapack (planned) |
| Items | [items](client/items.md): stacks, catalog, icons | the plugin API's items |
| GUI | [gui](client/gui.md): panels, text fields, text, key mappings, the open menu | the plugin API's `gui` (container menus), dialogs |
| The player | [player](client/player.md): inventory, actions | the plugin API's `player` |
| Recipes | [recipes](client/recipes.md): recipes, fuels, compostables, anvil and grindstone uses | the plugin API's `recipe` |
| Ore generation | [world-generation](client/world-generation.md) | planned: the server's datapacks |
| Loot tables | [loot](client/loot.md) | planned: the server's datapacks |
| Trades | [trading](client/trading.md) | planned: the server's datapacks |
| Look panel | the [look panel](../look-panel.md) rules (data) | [look](server/look.md): lines only the server knows |
| Mod channels | [channels](client/channels.md): send, the `packet` event | [channels](server/channels.md): send, `handler.receive` |
| Tags | [items](client/items.md) catalog `tags`; [tags](../tags.md) and [materials](../materials.md) are data | the same data |

## Limits

- **Time:** a call that runs too long (about 10 s for `init`, 2 s for one `handle`) stops a WASM module.
- **Memory:** 256 MiB per WASM module.
- **Native modules** have no limits: they run with the game's rights, as the [README](../../README.md#modules) says.
- **Failure:** a module that traps, hangs or fails `init` is turned off. Melon logs why and shows a toast; the rest of the game goes on.
- **Files:** with `fs.read.data` or `fs.write.data`, the module sees `config/<id>/` as `data/`. Nothing else of the disk.
- **Permissions:** calls that act for the player need a permission in `melon-mod.toml` (see [player](client/player.md)).

## Melon without mods

Melon's `mods` feature, on by default, carries the client host. A build without it is a plain vanilla client: no WASM runtime, no native modules, no client modules.
