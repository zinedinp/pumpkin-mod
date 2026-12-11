# Tags

> Early alpha: format and API may change.

Blocks and items can be in tags, vanilla's and the mods' own. The game's tag checks see them: a block in `minecraft:mineable/pickaxe` is mined fast with a pickaxe, and recipe viewers list the tags.

## On the block or item

The shortest way: a `tags` list in the block's or item's file.

```json
// data/hello/blocks/stealframe.json
{ "id": "hello:stealframe", "requires_tool": true,
  "tags": ["minecraft:mineable/pickaxe", "minecraft:needs_iron_tool"] }

// data/hello/items/ruby.json
{ "id": "hello:ruby", "tags": ["hello:gems", "melon:gems/ruby"] }
```

## Tag files

Vanilla's format, in `data/<ns>/tags/block/` and `data/<ns>/tags/item/` (`blocks/` and `items/` work too), at any depth: `data/hello/tags/item/metals/shiny.json` is the tag `hello:metals/shiny`.

```json
{
  "values": [
    "hello:ruby",
    "minecraft:diamond",
    "#hello:gems",
    { "id": "other:sapphire", "required": false }
  ]
}
```

| Entry | Means |
| --- | --- |
| `"ns:id"` | A block or item (without namespace: `minecraft`). |
| `"#ns:tag"` | Every member of another tag: the same mod's tag files first, then vanilla's and earlier mods' tags. |
| `{ "id": …, "required": false }` | Left out quietly when it names nothing, like an optional mod's item. |

A required entry that names nothing, and a tag that refers back to itself, are logged and skipped.

Mod tags only add: a file adds its members to the tag whether vanilla has it or not. `replace` is read and ignored, so a mod cannot empty a vanilla tag.

## Order

Per mod, in the mods' load order: blocks, items, [materials](materials.md), then tag files. So a tag file can name the mod's own blocks and items and the material tags. The server sends the tags to its clients when they join, vanilla's and the mods' together.
