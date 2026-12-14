# The look panel

> Early alpha: fields may still change.

The look panel shows what the player looks at: a block, a fluid or an entity. Melon draws it; mods fill it with data. A mod adds lines with rule files and, for what only the server knows, with a server module that answers over the channel `melon:look`. Every mod can add lines for its own blocks and entities, or for anyone else's.

Without any mod that adds lines, nothing is shown.

## Files

```text
data/<ns>/look/*.json         rules: which lines to show for which blocks, fluids and entities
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
| `{"icon": "minecraft:icon/checkmark"}` | A GUI sprite, 9x9 (`assets/<ns>/textures/gui/sprites/<path>.png`); without namespace `minecraft`. |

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
| `fluids` | Fluid ids, tags (`#minecraft:water`) or `*`. `blocks: ["*"]` does not take fluids. While no rule names fluids, the panel looks through them. |
| `entities` | Entity ids or `*` for every entity. |
| `if` | A [condition](#conditions) on the sources that must hold. |
| `enabled_if` | A condition on the options of the mod's `config.toml` (`show_growth`, `detail_level >= 2`); the rule counts only while it holds. Read live, so the panel follows the config screen at once. An option the mod does not have counts as holding. |
| `order` | Lines sort by it, lowest first (default 100), then by mod and file. |
| `lines` | The lines, as above, with [values](#values) in them. |

A rule needs `blocks`, `fluids` or `entities`. Rules of all mods add up. A rule whose conditions do not parse is logged and left out.

## Conditions

`if`, `enabled_if` and an element's `if` take the same small language:

| Form | Holds when |
| --- | --- |
| `block.age` | The source is true: true, a number other than 0, a text that is not empty. |
| `!block.age` | It is not. |
| `block.age == block.age.max` | The comparison holds; `== != < <= > >=`. |
| `a && b`, `a \|\| b` | Both, either. `&&` binds tighter; no parentheses. |

The right side of a comparison is a source, a number (`3`, `-1.5`), `true`/`false`, or text in quotes (`'minecraft:farmer'`). Numbers compare as numbers, a bool as 1 or 0, the rest as text. A missing source is false, and so is every comparison with one.

## Values

In a rule, an element field may take a value instead of a constant:

```json
{ "progress": { "value": "block.age", "of": "block.age.max" } }
```

`{"value": "<source>"}` is the source itself. With `"of"`, it is the share of the second source, for a bar from 0 to 1. Inside a text component, `{"value": ...}` stands in for a text, and `"format": "percent"` writes a share as a percentage:

```json
{ "text": { "translate": "look.glance.growth", "with": [{ "value": "block.age", "of": "block.age.max", "format": "percent" }] } }
```

Each element may have `"if": "<condition>"`: it is shown only then.

### Sources

| Source | Is |
| --- | --- |
| `target.name` | The name, as the game shows it (a custom name for entities that have one). |
| `target.id` | The block or entity id, e.g. `minecraft:wheat`. |
| `target.mod` | The name of the mod that adds it; `Minecraft` for vanilla. |
| `target.item` | The item that stands for it: vanilla's pick-block item (wheat gives seeds, a wall torch the torch), a fluid's bucket, an entity's spawn egg, a dropped item's item. |
| `player.sneaking` | The player sneaks. |
| `look.details` | The details key is held (controls: *Look panel details*), or the player sneaks while the panel's `details_sneak` is on. |
| `block.<property>` | A property of the block state, e.g. `block.age`, `block.facing`. A number when the property is one. |
| `block.<property>.max` | The highest value the property takes on this block. |
| `block.state` | All properties as text: `facing=north, half=bottom`. |
| `harvest.tool` | A tool item that mines the block, e.g. `minecraft:iron_pickaxe`; missing when no tool is needed and wood does. |
| `harvest.tool.kind` | `pickaxe`, `axe`, `shovel`, `hoe`, `sword` or `shears`, whenever one fits. |
| `harvest.tool.item` | The simplest tool that fits, e.g. `minecraft:wooden_shovel`. |
| `harvest.needed` | The block drops only with the right tool. |
| `harvest.ok` | What the player holds would get the drops. |
| `harvest.unbreakable` | It cannot be broken (bedrock). |
| `break.progress` | 0 to 1 while the player breaks it. |
| `target.fluid` | The fluid, e.g. `minecraft:water` (flowing too). |
| `fluid.level` | 0 to 8; 8 for a source or falling fluid. |
| `fluid.source`, `fluid.falling` | It is a source; it falls. |
| `entity.type` | The entity's id. |
| `entity.health`, `entity.max_health` | The entity's health; not for armor stands. |
| `entity.villager.profession`, `.level`, `.type` | A villager's (or zombie villager's) profession id, level 1-5 and biome type; `.profession.name` and `.level.name` as texts. |
| `entity.tamed` | A wolf, cat, parrot, nautilus or horse is tamed. |
| `entity.owner.uuid` | The UUID of the player who tamed a wolf, cat, parrot or nautilus, hyphenated (`069a79f4-44e9-4726-a5be-fca90e38aaf5`). |
| `entity.owner` | That player's name, while they are in the player list. |
| `entity.fuse` | Ticks until primed TNT goes off. |
| `entity.item`, `entity.item.count` | A dropped item's id and count. |
| `entity.painting` | A painting's variant; `.title` and `.author` as texts. |
| `entity.converting` | What a mob is turning into while it shakes, e.g. `minecraft:frostbite` for a zombie in powder snow, `minecraft:villager` for a zombie villager being cured; `.name` as a text. |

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
| `anchor` | `top_left`, `top`, `top_right`, `left`, `center`, `right`, `bottom_left`, `bottom` or `bottom_right`. Only `top` stays clear of the boss bars. |
| `x`, `y` | Offset from the anchor, in GUI pixels (up to ±1000): from an edge inwards, from a middle `+x` right and `+y` down. |
| `scale` | Size, 0.5 to 2. |
| `background_alpha` | The background's opacity, 0-255 (default 255); the frame stays. |
| `details_sneak` | Sneaking counts as holding the details key. |
| `server` | Ask the server for its lines. |
| `options` | Which options of the mod's `config.toml` set `visible`, `anchor`, `x`, `y`, `scale`, `background_alpha`, `details_sneak` and `server`; read live. |

Two keys in the controls screen work on the panel: one hides and shows it for the session (default: numpad 1), one held shows the details (`look.details`; unbound).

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

An answer replaces that source's earlier lines for the same target; answers for another target are dropped, and lines no fresh answer repeats go after a second. A server line equal to one a rule shows is left out, so a rule can show what the client knows (`entity.owner`) and the server's line stands in when it does not. At most 16 lines per source. Server lines hold constants only, no values. Texts with `translate` use the player's language and the mod's lang files.

## On other servers

What a vanilla server sees from Melon does not change:

- Melon sends nothing on `melon:look` and registers no channel for it. It asks only a server that registered `melon:look` itself.
- On a server that is not the player's own, only rules of mods with the `server.remote` permission count. Without such a mod, nothing is asked or shown there.
- The panel is drawn by the client alone and hides while a screen is open.

## See also

- [Config](config.md): the options a panel and rules read.
- [GUIs](gui.md): the elements in screens.
