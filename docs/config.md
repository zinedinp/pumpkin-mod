# Config

> Early alpha: Melon and the launcher show the config screen; data files, native code and WASM modules read the values.

A mod describes its options in `config.toml`; the host draws the config screen from it, in the launcher and in game, and stores the values. A mod writes no UI code, and every mod's config looks and works the same.

The model follows [YetAnotherConfigLib](https://github.com/isXander/YetAnotherConfigLib): categories as tabs, groups that fold, typed options with controls, descriptions with images, and when a change takes effect.

## Files

```text
melon-mod.toml          [provides] config = true
config.toml             the schema, in the zip
config/<id>.toml        the values, in the game or server folder (written by the host)
```

## The schema

```toml
[[category]]
id = "general"
name = "config.hello.general"          # a translation key, or plain text
tooltip = "config.hello.general.tooltip"

[[category.option]]                    # options outside a group come first
id = "enabled"
type = "bool"
default = true
control = "on_off"

[[category.group]]
id = "frame"
name = "config.hello.frame"
description = "config.hello.frame.description"
collapsed = false

[[category.group.option]]
id = "hardness"
name = "config.hello.hardness"
description = "config.hello.hardness.description"
image = "config/hardness.png"
type = "float"
min = 0.5
max = 50
default = 5
step = 0.5
side = "server"
apply = "restart"
enabled_if = "enabled"
```

Ids are 1-64 of `a-z`, `0-9`, `_` and `-`, and unique in the mod: an option's id is its key in `config/<id>.toml`.

## Fields of every option

| Field | Effect |
| --- | --- |
| `id`, `type` | Required. |
| `name` | Translation key or text. Default: the id. |
| `description` | Shown beside the option. |
| `image` | A PNG in the zip, shown with the description. |
| `side` | `client`, `server` or `both` (default): who reads it. |
| `apply` | When a change takes effect: `instant` (default), `chunks`, `assets`, `world` or `restart`. The screen says so. |
| `enabled_if` | The id of a bool option; editable only while it is on. |

## Types

| `type` | Fields | Controls |
| --- | --- | --- |
| `bool` | `default` | `tickbox` (default), `yes_no`, `on_off`, `true_false` |
| `int` | `min`, `max` (required), `default` (min), `step` (1) | `slider` (default), `field` |
| `float` | `min`, `max` (required), `default` (min), `step` (0: any) | `slider` (default), `field` |
| `text` | `default`, `max_length` | |
| `choice` | `values` (required), `default` (first) | `cycle` (default), `dropdown` |
| `color` | `default` (`#rrggbb`), `alpha` (then `#aarrggbb`) | |
| `key` | `default` (`key.keyboard.g`, `key.mouse.left`); client only | |
| `list` | `entry` (`text`, `int`, `float`), `default`, `min_entries`, `max_entries` | |
| `label` | none: a line of text between options | |

A field that does not fit the type, such as `min` on a bool, is an error, so typos show up when the mod is packed.

## The values

The host writes `config/<id>.toml` with each option's name as a comment:

```toml
# config.hello.hardness
hardness = 7.5
```

A value that does not fit, such as a number out of range or an unknown choice, keeps its default; the host names it instead of silently clamping it. Unknown keys are left out.

## Reading the values

The host loads the values with the mod, from `config/<id>.toml` beside `mods/`. When Melon's config screen saves, mod code in the game reads the new values at once; whether the change shows depends on `apply`.

### Data files

In a data file (`data/**/*.json`), `{"$config": "<option id>"}` stands for the option's value: a bool, a number, text, or an array for a list.

```json
{
  "id": "hello:stealframe",
  "hardness": { "$config": "hardness" }
}
```

The host reads data files at start, so such options take `apply = "restart"`. A reference to an option that does not exist is an error when packing.

### Native

The host vtable has four more slots after `register_block`. Each takes the mod id and the option id as UTF-8 buffers (pointer and length) and returns `0` on success:

| Slot | Reads |
| --- | --- |
| `config_bool(id, key, *mut bool)` | a `bool` option |
| `config_int(id, key, *mut i64)` | an `int` option |
| `config_float(id, key, *mut f64)` | a `float` option |
| `config_text(id, key, out, cap, *mut usize len)` | any option as text, list entries one per line |

Other codes: `1` a null pointer, `2` no such mod or option, `3` the option holds another type, `4` `out` is too small (`len` holds the size needed). A mod built for an older host checks `size` before calling a slot. Values can be read at any time, from any thread.

### WASM

Server modules (plugin API 0.2) import the interface `mod-config`. `get` returns the value of an option, or none when the option does not exist:

```rust
use pumpkin_plugin_api_v0_2::host::mod_config::{Value, get};

if let Some(Value::Float(hardness)) = get("hardness") {
    // ...
}
```

`Value` is `boolean`, `integer`, `float`, `text` (also choices, colours and keys), or a list: `texts`, `integers`, `floats`. The host knows a module's mod by its file in `plugins/`, so a plain plugin gets none. Modules on the client follow with client WASM.

## Status

| Part | State |
| --- | --- |
| Schema, checked when packing and loading | Done |
| Reading and writing `config/<id>.toml` | Done (`pumpkin_mod::config`) |
| Config screen in Melon (Mods screen, title and pause menu) | Done; images show in the option's tooltip |
| Config screen in the launcher (a mod's page) | Done; numbers step with -/+ instead of a slider, keys are typed by name, images not shown |
| Data files reading values (`$config`) | Done; read at start |
| Native code reading values (host vtable) | Done |
| WASM reading values (`mod-config`, plugin API 0.2) | Done; server modules |

## See also

- [The manifest](../README.md#melon-modtoml): `[provides] config`.
