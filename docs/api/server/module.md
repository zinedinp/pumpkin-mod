# Server: module

[`wit/server/module.wit`](../../../wit/server/module.wit) · client counterpart: [module](../client/module.md)

A server module is run by Pumpkin's **mod host**, apart from the server's plugins: it is not in `plugins/` and not in the plugin list, and it loads and stops with its mod. It exports `lifecycle`:

| Call | When |
| --- | --- |
| `init` | Once, after the server loaded its plugins and before the first tick. An error turns the module off. |
| `tick(tick)` | Once per server tick, 20 times a second; `tick` counts from 0. The server does not wait for it: while a call still runs, later ticks are skipped for this module, so `tick` can jump. |
| `shutdown` | Once, when the server stops, before plugins unload. |

Write it with [`pumpkin-mod-server`](../../../guest/server):

```rust
#[derive(Default)]
struct Machines {
    ticks: u64,
}

impl pumpkin_mod_server::Module for Machines {
    fn init(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn tick(&mut self, _tick: u64) {
        self.ticks += 1;
    }
}

pumpkin_mod_server::register_module!(Machines);
```

**One call per tick, not one per machine.** Every call into a module is handed to another thread (the store's executor for WASM, a blocking thread for a native module) and costs a few microseconds, for WASM and native modules alike. A module with many machines keeps them itself and walks them all in its `tick`. Calls the other way, from the module into the host (such as [config](config.md)), cost about 50 ns from WASM and under 10 ns from a native module.

## Worlds

| World | For |
| --- | --- |
| `module` | Every server module: `lifecycle`, plus [config](config.md) |
| `look-provider` | A module that also adds [look panel lines](look.md) (feature `look`) |
| `pumpkin:plugin/plugin` | A module that also uses the Pumpkin plugin API (feature `plugin`) |

## The plugin API

With the feature `plugin`, a module may do everything a Pumpkin plugin can (events, players, worlds, commands, container menus, recipes): `pumpkin-mod-server` forwards the plugin API (`pumpkin:plugin@0.2.0`) one to one as `pumpkin_mod_server::plugin`, so its own docs apply. Implement `plugin::Plugin` and export it with `plugin::register_plugin!` beside `register_module!`:

```rust
use pumpkin_mod_server::plugin::{Context, Plugin, PluginMetadata, Result, register_plugin};

struct Events;

impl Plugin for Events {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "hello".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: Vec::new(),
            description: String::new(),
            dependencies: Vec::new(),
            permissions: Vec::new(),
        }
    }

    fn on_load(&self, context: Context) -> impl Future<Output = Result<()>> {
        let _ = context; // register events and commands here
        std::future::ready(Ok(()))
    }
}

register_plugin!(Events);
```

The mod host runs it as Pumpkin runs a plugin (`on-load` before `init`, `on-unload` after `shutdown`), but it stays the mod's: its handlers and commands go away when the mod stops, and the mod's `melon-mod.toml` permissions apply, not the plugin metadata's. Its plugin name, which its commands and permissions are named under, is the mod id, or `<mod id>.<module>` for a module named otherwise; the metadata's name is not used. A native module with the plugin API runs on Pumpkin's concurrent native bridge, where each call costs microseconds instead of nanoseconds; keep hot loops in `tick`.
