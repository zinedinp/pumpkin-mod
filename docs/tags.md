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

A file adds its members to the tag, whether vanilla has it or not. Two fields change what is there:

| Field | Means |
| --- | --- |
| `"replace": true` | Vanilla's `replace`: the tag drops what it had so far (vanilla's members and earlier mods'), then takes this file's `values`. Later mods add again. |
| `"remove": [...]` | NeoForge's `remove`, the same entries as `values`: those members are taken out, whichever mod adds them, before or after. |

```json
// data/minecraft/tags/block/mineable/shovel.json: dirt no longer digs fast with a shovel
{ "values": [], "remove": ["minecraft:dirt"] }
```

A tag naming another tag took its members when it loaded: removing a block from `minecraft:sand` later does not take it out of the tags that include `#minecraft:sand`. Remove it from those too.

## Binding

Vanilla binds its tags when it loads them: each lookup is then a check against a finished list. Mod tags are bound the same way, once, before the first lookup after the mods loaded: every changed tag gets its whole member list, and lookups read it without a lock. Without mod tags a lookup costs one atomic load more than before; with them, a lookup of a changed tag is a binary search in its list, the others stay vanilla's. World generation, the game's tag checks, the tags sent to clients and recipe viewers all see the bound lists.

## Order

Per mod, in the mods' load order: blocks, items, [materials](materials.md), then tag files. So a tag file can name the mod's own blocks and items and the material tags. The server sends the tags to its clients when they join, vanilla's and the mods' together.
