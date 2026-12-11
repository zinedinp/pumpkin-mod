# Add a block

> Early alpha: fields may still change.

A block is data: one JSON file per block, no code. The host registers the block and its item on the server and in Melon, so ids, light and collision match on both sides.

## Files

```text
melon-mod.toml                                  [provides] assets = true, datapack = true
data/<ns>/blocks/<name>.json                    the block
assets/<ns>/blockstates/<name>.json             which model it shows
assets/<ns>/models/block/<name>.json            the model
assets/<ns>/items/<name>.json                   the model of its item
assets/<ns>/textures/block/<name>.png           the texture
assets/<ns>/lang/en_us.json                     its name
```

`<ns>` is the mod's namespace, normally its id.

## The block file

`data/hello/blocks/stealframe.json`. Only `id` is required; everything else has the default shown (an iron-like full cube):

```json
{
  "id": "hello:stealframe",
  "name": "Stealframe",
  "hardness": 5.0,
  "blast_resistance": 6.0,
  "requires_tool": false,
  "collides": true,
  "drops": true,
  "render": {
    "solid": true,
    "occludes": true,
    "luminance": 0,
    "light_opacity": 15,
    "layer": "auto",
    "ambient_occlusion": true
  }
}
```

| Field | Effect |
| --- | --- |
| `hardness` | Time to mine, as vanilla's `destroyTime`. |
| `blast_resistance` | Resistance to explosions. |
| `requires_tool` | Drops only when mined with the right tool. |
| `collides` | `false`: entities walk through it (like plants). |
| `drops` | Broken, it drops itself. `false`: nothing. |
| `render.solid` | A full opaque cube: faces against it are hidden and it darkens the corners next to it. `false` for glass-like blocks. |
| `render.occludes` | Hides what is behind it from culling. Defaults to `solid`. |
| `render.luminance` | Light it gives off, 0-15. |
| `render.light_opacity` | Light it takes away, 0-15. Defaults to 15 when `solid`, else 0. |
| `render.layer` | `auto` (from the textures), or `solid`, `cutout`, `translucent`. |
| `render.ambient_occlusion` | `false`: no corner shading (glowing blocks). |
| `tags` | Block tags it is in, like `["minecraft:mineable/pickaxe", "minecraft:needs_iron_tool"]`: the right tool mines it fast, and with `requires_tool` only that tool gets drops. See [Tags](tags.md). |

## The assets

They follow vanilla's resource pack format:

```json
// assets/hello/blockstates/stealframe.json
{ "variants": { "": { "model": "hello:block/stealframe" } } }

// assets/hello/models/block/stealframe.json
{ "parent": "minecraft:block/cube_all", "textures": { "all": "hello:block/stealframe" } }

// assets/hello/items/stealframe.json
{ "model": { "type": "minecraft:model", "model": "hello:block/stealframe" } }

// assets/hello/lang/en_us.json
{ "block.hello.stealframe": "Stealframe", "item.hello.stealframe": "Stealframe" }
```

## Limits today

- One state per block, full cube or no collision: no custom shapes, block properties, sounds, recipes or block entities yet.

## See also

- [Add a creative tab](add-a-creative-tab.md) to show the block in the creative inventory.
- [Add an item](add-an-item.md) for an item without a block.
- The [example mod](https://github.com/zinedinp/pumpkin-melon-mod-example) ships exactly this block, with a test that checks its files fit together.
