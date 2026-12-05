# Make a weapon

> Early alpha: fields may still change.

A weapon is an [item](add-an-item.md) with a `weapon` table. The host turns it into what vanilla's swords carry: attack modifiers for the main hand and the weapon component.

## The weapon table

`data/hello/items/longsword.json`:

```json
{
  "id": "hello:longsword",
  "durability": 1200,
  "weapon": {
    "attack_damage": 9.0,
    "attack_speed": 1.2,
    "durability_per_hit": 1,
    "disables_blocking_for": 0
  }
}
```

| Field | Effect |
| --- | --- |
| `attack_damage` | Damage per full hit, as the tooltip shows it. Required, 0 or more. |
| `attack_speed` | Full hits per second, as the tooltip shows it. Required, more than 0. |
| `durability_per_hit` | Durability a hit costs. Default 1. |
| `disables_blocking_for` | Seconds a hit disables a blocking shield. Default 0; an axe uses 5. |

The values are the ones the tooltip shows, not the modifier amounts. The host subtracts the player's base values (damage 1, speed 4) itself, as vanilla's sword data does.

For comparison, vanilla's weapons:

| Weapon | `attack_damage` | `attack_speed` | `durability` |
| --- | --- | --- | --- |
| Wooden sword | 4 | 1.6 | 59 |
| Iron sword | 6 | 1.6 | 250 |
| Diamond sword | 7 | 1.6 | 1561 |
| Netherite sword | 8 | 1.6 | 2031 |
| Diamond axe | 9 | 1.0 | 1561 |

## More vanilla behaviour

Swords get more than damage from vanilla's components. Add what fits:

```json
"components": {
  "minecraft:enchantable": { "value": 10 },
  "minecraft:repairable": { "items": "minecraft:iron_ingot" },
  "minecraft:tool": {
    "rules": [{ "blocks": "minecraft:cobweb", "speed": 15, "correct_for_drops": true }],
    "damage_per_block": 2,
    "can_destroy_blocks_in_creative": false
  }
}
```

- `enchantable` makes it enchantable; the value is vanilla's enchantability (iron 14, diamond 10). Which enchantments fit goes by vanilla's item tags, which do not list mod items yet.
- `repairable` names what repairs it in an anvil.
- `tool` lets it mine like a sword: fast through cobwebs, slowly elsewhere, and not in creative.

A `components` entry wins over the `weapon` table: `minecraft:attribute_modifiers` there replaces the computed damage and speed.

## Model

Use `minecraft:item/handheld` as the parent, so it is held like a sword:

```json
// assets/hello/models/item/longsword.json
{ "parent": "minecraft:item/handheld", "textures": { "layer0": "hello:item/longsword" } }
```

## See also

- [Item functions](item-functions.md): make the longsword two-handed.
- [Add an item](add-an-item.md)
