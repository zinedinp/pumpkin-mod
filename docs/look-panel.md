# The look panel

> Early alpha: fields may still change.

The look panel shows what the player looks at: a block, a fluid or an entity. Melon draws it; mods fill it with data. A mod adds lines with rule files and, for what only the server knows, with a server module that answers over the channel `melon:look`. Every mod can add lines for its own blocks and entities, or for anyone else's.

Without any mod that adds lines, nothing is shown.

## Files

```text
data/<ns>/look/*.json         rules: which lines to show for which blocks and entities
data/<ns>/look_panel.json     where the panel sits and which config options steer it (optional)
assets/<ns>/lang/*.json       the texts of the lines
```

## Lines and elements

A line is a list of elements, placed left to right. Elements:

| Element | Shows |
| --- | --- |
| `{"text": <component>}` | A text component as vanilla has it: `"text"`, `"translate"` with `"with"`, `"color"`, `"bold"` ... A plain string is literal text. |
| `{"item": "minecraft:diamond", "count": 3}` | An item, 16x16; the count shows when above 1. |
| `{"items": [{"item": ..., "count": ...}], "columns": 9}` | Items in a grid, for display only. |
| `{"progress": 0.4, "text": <component>, "color": "#rrggbb"}` | The bundle tooltip's bar, filled from 0 to 1, with text on it; wider when the text needs it. Without `color` it uses the bundle's fill sprites. |
| `{"hearts": 14, "max": 20}` | Hearts with halves; past 10 hearts as a number. |
| `{"space": 4}` | Empty width, in GUI pixels. |

## Rules

`data/hello/look/stealframe.json`:

```json
{
  "blocks": ["hello:stealframe"],
  "order": 200,
  "lines": [
    [{ "text": { "translate": "look.hello.stealframe.tip", "color": "gray" } }]
  ]
}
```

| Field | Effect |
| --- | --- |
| `blocks` | Block ids, tags (`#minecraft:crops`), or `*` for every block. |
| `entities` | Entity ids or `*` for every entity. |
| `if` | A [source](#sources) that must be true. `!` in front: must be false. |
| `enabled_if` | A bool option of the mod's `config.toml`; the rule counts only while it is on. Read live, so the panel follows the config screen at once. |
| `order` | Lines sort by it, lowest first (default 100), then by mod and file. |
| `lines` | The lines, as above, with [values](#values) in them. |

A rule needs `blocks` or `entities`. Rules of all mods add up.

## Values

In a rule, an element field may take a value instead of a constant:

```json
{ "progress": { "value": "block.age", "of": "block.age.max" } }
```

`{"value": "<source>"}` is the source itself. With `"of"`, it is the share of the second source, for a bar from 0 to 1. Inside a text component, `{"value": ...}` stands in for a text, and `"format": "percent"` writes a share as a percentage:

```json
{ "text": { "translate": "look.glance.growth", "with": [{ "value": "block.age", "of": "block.age.max", "format": "percent" }] } }
```

Each element may have `"if": "<source>"` (or `"!<source>"`): it is shown only then.

### Sources

| Source | Is |
| --- | --- |
| `target.name` | The name, as the game shows it (a custom name for entities that have one). |
| `target.id` | The block or entity id, e.g. `minecraft:wheat`. |
| `target.mod` | The name of the mod that adds it; `Minecraft` for vanilla. |
| `target.item` | The item that stands for it: the block's item, an entity's spawn egg. |
| `block.<property>` | A property of the block state, e.g. `block.age`, `block.facing`. A number when the property is one. |
| `block.<property>.max` | The highest value the property takes on this block. |
| `entity.health`, `entity.max_health` | The entity's health. |
| `harvest.tool` | A tool item that mines the block, e.g. `minecraft:iron_pickaxe`; missing when no tool is needed. |
| `harvest.needed` | The block drops only with the right tool. |
| `harvest.ok` | What the player holds would get the drops. |

A source that does not apply (no such property, a block where an entity is asked for) counts as missing: false for `if`, and an element that needs it is left out.

## The panel

`data/glance/look_panel.json`:

```json
{
  "anchor": "top",
  "x": 0,
  "y": 4,
  "scale": 1.0,
  "server": true,
  "options": { "visible": "enabled", "anchor": "position", "scale": "scale", "server": "server_info" }
}
```

| Field | Effect |
| --- | --- |
| `anchor` | `top_left`, `top` or `top_right`. |
| `x`, `y` | Offset from the anchor, in GUI pixels. |
| `scale` | Size, 0.5 to 2. |
| `server` | Ask the server for its lines. |
| `options` | Which options of the mod's `config.toml` set `visible`, `anchor`, `scale` and `server`; read live. |

Only one panel file counts: the first by mod id. Without one, the panel sits at the top with these defaults.

## The server's lines

What only the server knows, such as the items in a chest or how far a furnace is, comes from a server module that exports [`look.gather`](api/server/look.md). The module only makes the lines; the host runs the channel `melon:look`:

1. While any such module is loaded, the server registers `melon:look` (`minecraft:register`) with every Java player.
2. Melon greets it once with `{"hello":2}`; the server answers with its own `{"hello":2}`. Only then does Melon ask.
3. Melon sends what the crosshair targets, the same target the block outline and the look panel use: `{"block":[10,64,-3]}` or `{"entity":42}`. It sends when the target changes and every 250 ms after; nothing while it targets nothing.
4. The server checks that the target is loaded and within the player's interaction range plus 2 blocks, as Jade does, asks every module and sends one answer per module that has lines:

```json
{
  "block": [10, 64, -3],
  "source": "glance",
  "order": 500,
  "lines": [[{ "items": [{ "item": "minecraft:wheat_seeds", "count": 12 }] }]]
}
```

An answer replaces that source's earlier lines for the same target; answers for another target are dropped, and lines no fresh answer repeats go after a second. At most 16 lines per source. Server lines hold constants only, no values. Texts with `translate` use the player's language and the mod's lang files.

## On other servers

What a vanilla server sees from Melon does not change:

- Melon sends nothing on `melon:look` and registers no channel for it. It asks only a server that registered `melon:look` itself.
- On a server that is not the player's own, only rules of mods with the `server.remote` permission count. Without such a mod, nothing is asked or shown there.
- The panel is drawn by the client alone and hides while a screen is open.

## See also

- [Config](config.md): the options a panel and rules read.
- [GUIs](gui.md): the elements in screens.
