# Module API 0.2

> Early alpha: the interfaces may still change before 1.0.

A zip mod's WASM modules are WebAssembly components on WASI 0.3 (`wasm32-wasip3`). They see the game only through the interfaces below. The interfaces are WIT files in [`wit/`](../../wit/README.md), one package per folder, all at version `0.2.0`.

- **Client modules** run in Melon, one store each, on a thread of their own. The game never waits for them: a module's panels are held lists the host draws every frame, and what it asks the game to do waits in a queue.
- **Server modules** run in Pumpkin, next to its plugins. Everything a Pumpkin plugin can do comes from the plugin API (`pumpkin:plugin@0.2.0`); the server API adds only what belongs to the mod.

Write modules with the guest crates of this repository:

| Side | Crate | World |
| --- | --- | --- |
| Client | [`guest/client`](../../guest/client) (`pumpkin-mod-client`) | `mod-client:module/module` |
| Server | [`guest/server`](../../guest/server) (`pumpkin-mod-server`) | `mod-server:module/module`, `mod-server:module/look-provider` |

`pumpkin-mod-server` forwards the plugin API unchanged (`pumpkin_mod_server::plugin`), so a server module needs this one crate.

[`pumpkin-mod pack`](../tool.md) builds every module listed in `[provides.wasm]` for `wasm32-wasip3` and puts it at `wasm/<side>/<name>.wasm`; `pumpkin-mod new --client --server` starts both.

## Interfaces

Where one side has a counterpart on the other, both pages link it.

| Area | Client | Server |
| --- | --- | --- |
| The module | [module](client/module.md): events, `init`, `handle` | [module](server/module.md): the plugin API plus the mod's own |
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

## Limits

- **Time:** a call that runs too long (about 10 s for `init`, 2 s for one `handle`) stops the module.
- **Memory:** 256 MiB per module.
- **Failure:** a module that traps, hangs or fails `init` is turned off. Melon logs why and shows a toast; the rest of the game goes on.
- **Files:** with `fs.read.data` or `fs.write.data`, the module sees `config/<id>/` as `data/`. Nothing else of the disk.
- **Permissions:** calls that act for the player need a permission in `melon-mod.toml` (see [player](client/player.md)).

## Melon without mods

Melon's `mods` feature, on by default, carries the client host. A build without it is a plain vanilla client: no WASM runtime, no client modules.
