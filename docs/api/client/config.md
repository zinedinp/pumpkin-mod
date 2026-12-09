# Client: config

[`wit/client/deps/config/config.wit`](../../../wit/client/deps/config/config.wit) · server counterpart: [config](../server/config.md)

`config.get(id)` reads an option of the module's own mod, as [`config.toml`](../../config.md) declares it. Values are live: the config screen changes them at once, and the module gets a `config` event.

```rust
use pumpkin_mod_client::config::{Value, get};

let cheat = matches!(get("cheat_mode"), Some(Value::Boolean(true)));
```

Choices, colours (`#rrggbb`) and keys come as text. An option the mod does not have gives none.

`config.set(id, value)` changes an option of the module's own mod, for settings the module's own UI shows. The value is checked as the config screen checks it (type, range, choices, list length) and saved to `config/<id>.toml`, where the config screen and the mod's other code read it; the module then gets its `config` event like after the screen. Lists take `texts`, `integers` or `floats` as the option declares.

```rust
use pumpkin_mod_client::config::{Value, set};

set("cheat_mode", &Value::Boolean(true))?;
```
