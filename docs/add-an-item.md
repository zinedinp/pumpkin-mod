# Add an item

> Early alpha: fields may still change.

An item without a block is data: one JSON file, no code. The host registers it on the server and in Melon, so ids and components match on both sides.

## Files

```text
melon-mod.toml                                  [provides] assets = true, datapack = true
data/<ns>/items/<name>.json                     the item
assets/<ns>/items/<name>.json                   which model it shows
assets/<ns>/models/item/<name>.json             the model
assets/<ns>/textures/item/<name>.png            the texture
assets/<ns>/lang/en_us.json                     its name
```

## The item file

`data/hello/items/ruby.json`. Only `id` is required:

```json
{
  "id": "hello:ruby",
  "durability": 250,
  "components": {
    "minecraft:rarity": "rare",
    "minecraft:max_stack_size": 16
  }
}
```

| Field | Effect |
| --- | --- |
| `id` | `<ns>:<name>`. |
| `durability` | Uses before it breaks. Makes it unstackable. |
| `weapon` | Attack damage and speed, see [Make a weapon](make-a-weapon.md). |
| `two_handed` | Takes both hands, see [Item functions](item-functions.md). |
| `components` | Vanilla data components, see below. |

Every item gets these defaults, which `components` can replace:

| Component | Default |
| --- | --- |
| `item_name` | The translation key `item.<ns>.<name>` |
| `item_model` | The id: `assets/<ns>/items/<name>.json` |
| `max_stack_size` | 64; 1 with `durability` or `weapon` |
| `max_damage` | From `durability` |

## Vanilla components

`components` takes vanilla's data components by name (`minecraft:` may be left out), written as in vanilla's item JSON. A component listed here replaces what the fields above made.

```json
"components": {
  "minecraft:enchantable": { "value": 10 },
  "minecraft:repairable": { "items": "minecraft:diamond" },
  "minecraft:food": { "nutrition": 4, "saturation": 2.4 },
  "minecraft:consumable": {},
  "minecraft:lore": ["Found in the deep"]
}
```

Numbers are read as the component needs them: `6` and `6.0` both work where vanilla takes a float. Where vanilla takes a whole number, write one: `6.5` is refused there.

The host knows most components: food, consumable, tool, enchantable, repairable, equippable, rarity, lore, damage resistant, death protection, blocks attacks, use cooldown and many more. An unknown name or a value in the wrong form stops the item from loading, and the log names the file and the component.

## The assets

They follow vanilla's resource pack format:

```json
// assets/hello/items/ruby.json
{ "model": { "type": "minecraft:model", "model": "hello:item/ruby" } }

// assets/hello/models/item/ruby.json
{ "parent": "minecraft:item/generated", "textures": { "layer0": "hello:item/ruby" } }

// assets/hello/lang/en_us.json
{ "item.hello.ruby": "Ruby" }
```

The texture is a 16x16 PNG at `assets/hello/textures/item/ruby.png`. Tools and weapons use `minecraft:item/handheld` as the parent, so they are held like a sword.

## In the creative inventory

List the item in the mod's tab, see [Add a creative tab](add-a-creative-tab.md):

```json
"items": ["hello:stealframe", "hello:ruby"]
```

## Limits today

- No behaviour of its own beyond components and the host's [item functions](item-functions.md). Code-driven behaviour comes with WASM.
- Recipes, loot tables and tags that name mod items are not tested yet.
- Ids follow registration order. Adding or removing a mod with items shifts the ids in existing worlds.
- At most 4096 mod items.

## See also

- [Make a weapon](make-a-weapon.md)
- [Item functions](item-functions.md)
- [Add a block](add-a-block.md): blocks bring their own item.
