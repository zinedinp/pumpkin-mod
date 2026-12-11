# Materials

> Early alpha: format and API may change.

Material tags the way GregTech makes them: a **tag prefix** is a form things come in (ingots, plates, dusts), a **material** says which forms it comes in. Every pair gives a tag, so mods agree on what an iron ingot is without knowing each other: `melon:ingots/iron` holds vanilla's and every mod's iron ingots. `melon` takes the place of Forge's `forge` and the common `c` namespace.

| Tag | Holds |
| --- | --- |
| `melon:<prefix>/<material>` | The material's items of that form: `melon:ingots/steel` |
| `melon:<prefix>` | Those of every material: `melon:ingots` |

Ores and storage blocks are block tags too, when the item places a block.

## Built in

| Prefix | Form | Item pattern |
| --- | --- | --- |
| `melon:ingots` | `ingot` | `{ns}:{material}_ingot` |
| `melon:nuggets` | `nugget` | `{ns}:{material}_nugget` |
| `melon:dusts` | `dust` | `{ns}:{material}_dust` |
| `melon:plates` | `plate` | `{ns}:{material}_plate` |
| `melon:gears` | `gear` | `{ns}:{material}_gear` |
| `melon:rods` | `rod` | `{ns}:{material}_rod` |
| `melon:gems` | `gem` | `{ns}:{material}` |
| `melon:raw_materials` | `raw` | `{ns}:raw_{material}` |
| `melon:ores` | `ore` | `{ns}:{material}_ore` |
| `melon:storage_blocks` | `block` | `{ns}:{material}_block` |

Vanilla's materials are built in as well: iron, gold, copper, netherite, diamond, emerald, lapis, redstone, quartz, amethyst and coal, with their deepslate and nether ores. So `minecraft:iron_ingot` is in `melon:ingots/iron` and `minecraft:redstone` in `melon:dusts/redstone`.

## A material

`data/<ns>/materials/<name>.json`:

```json
{
  "id": "gt:steel",
  "color": "#B4B4B4",
  "forms": ["ingot", "plate", "dust", "block"],
  "items": { "plate": "gt:steel_sheet" }
}
```

For each form, the item is the one `items` names (one id or a list), else the one the prefix's pattern gives (`gt:steel_ingot`) if it exists. A form without either makes no tag, unless its prefix generates items.

A material with the id of one there is already adds to it: a mod can give vanilla's iron a `plate` form.

## A tag prefix

`data/<ns>/tag_prefixes/<name>.json`:

```json
{
  "id": "melon:wires",
  "form": "wire",
  "item": "{ns}:{material}_wire",
  "generate": true,
  "model": "gt:wire"
}
```

With `generate`, a material that lists the form but has no such item gets one: the pattern's id, drawn with `model` tinted in the material's `color` (the `custom_model_data` colour, so the model's tint source reads it). Its name is the translation key `item.<ns>.<path>`, as for every mod item.

A file with the id of a prefix there is already replaces it, so a mod can make `melon:plates` generate plates with its model. Built-in prefixes generate nothing until then.

Materials and prefixes of all mods meet: a mod's material gets the forms of prefixes that later mods add, and the other way round.

## Generated items and ids

Generated items are mod items like any other: they count as adding ids, so a mod with materials is required on the client (`client = "optional"` does not apply).
