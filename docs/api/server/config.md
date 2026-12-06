# Server: config

[`wit/server/config/config.wit`](../../../wit/server/config/config.wit) · client counterpart: [config](../client/config.md)

`config.get(id)` reads an option of the module's own mod, as [`config.toml`](../../config.md) declares it and `config/<id>.toml` sets it. A config screen that saves changes it at once. The module may call it from `on-load` on.

```rust
use pumpkin_mod_server::config::{Value, get};

let radius = match get("radius") {
    Some(Value::Integer(r)) => r,
    _ => 8,
};
```
