# Client: config

[`wit/client/config/config.wit`](../../../wit/client/config/config.wit) · server counterpart: [config](../server/config.md)

`config.get(id)` reads an option of the module's own mod, as [`config.toml`](../../config.md) declares it. Values are live: the config screen changes them at once, and the module gets a `config` event.

```rust
use pumpkin_mod_client::config::{Value, get};

let cheat = matches!(get("cheat_mode"), Some(Value::Boolean(true)));
```

Choices, colours (`#rrggbb`) and keys come as text. An option the mod does not have gives none.
