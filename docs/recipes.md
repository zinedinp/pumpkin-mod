# Recipes, layouts and the item list

> Early alpha: fields may still change.

Mods can describe their crafting menus and how their recipes are drawn as data. Melon reads the files; no code runs on the client. A mod such as [BEI](https://github.com/zinedinp/bei) turns on the item list and ships the vanilla categories. Any other mod can add its own layouts, categories and catalysts, or extend anyone else's.

## Files

```text
data/<ns>/crafting_layout/*.json    a menu announces itself as a crafting menu
data/<ns>/recipe_category/*.json    how the recipe screen draws recipes of some types
data/<ns>/recipe_catalyst/*.json    the blocks and items that make a category's recipes
data/<ns>/item_list.json            turns on the item list beside menus (one mod)
```

## Crafting layouts

A layout tells Melon which slots of a menu are the input grid, the result and the player's inventory. With it, the menu counts as a crafting menu: the recipe book and the item list's `+` button can fill it. Melon embeds vanilla's menus in the same format: the inventory, crafting table, furnaces, crafter, stonecutter, smithing table, brewing stand and anvil.

`data/hello/crafting_layout/workbench.json`:

```json
{
  "menu": "minecraft:crafting",
  "title": "container.hello.workbench",
  "grid": { "width": 3, "height": 3, "first_slot": 1 },
  "result": 0,
  "inventory": { "first_slot": 10, "count": 36 },
  "recipe_types": ["minecraft:crafting"],
  "book": "crafting"
}
```

| Field | Effect |
| --- | --- |
| `menu` | The menu type, as vanilla names it (`minecraft:generic_9x3`, `minecraft:crafting` ...); `minecraft:inventory` for the player's own. Without a namespace, `minecraft`. |
| `title` | Optional. Only menus with this title: shown text or a translation key. Use it when a server module opens a vanilla menu type for your own crafting block. |
| `grid` | The input grid: `width`, `height`, and the menu slot of its top left cell. The cells follow row by row. |
| `inputs` | Instead of `grid`: the input slots, for inputs that aren't a grid. |
| `result` | Optional. The result slot. |
| `inventory` | The first slot of the player's inventory in this menu, and how many there are (default 36). |
| `recipe_types` | The recipe types this menu makes. Only these can be moved in. |
| `book` | Optional. The vanilla recipe book shown beside it: `crafting`, `furnace`, `blast_furnace`, `smoker`. |

For an open menu, a mod's layout with a matching title wins. Next comes a mod's layout without a title, then vanilla's.

**Limits:**

- Pumpkin opens only vanilla menu types, so slot positions always come from vanilla's menu. Menus with slots of your own come with the data menus in [GUIs](gui.md).
- Items are moved only through vanilla's `PlaceRecipe`, for recipes the server sent in its recipe book. Any other recipe is shown as a ghost in the grid.

## Recipe categories

A category is one tab of the recipe screen. It lays out every recipe of its types in a box of `width x height` GUI pixels.

`data/hello/recipe_category/smelting.json`:

```json
{
  "title": "hello.category.smelting",
  "icon": "furnace",
  "recipe_types": ["minecraft:smelting"],
  "width": 82,
  "height": 54,
  "order": 10,
  "slot_frames": false,
  "slots": [
    { "role": "input", "x": 1, "y": 1 },
    { "role": "output", "x": 61, "y": 19 }
  ],
  "widgets": [
    { "type": "texture", "texture": "minecraft:gui/container/furnace.png",
      "x": 0, "y": 0, "u": 55, "v": 16, "width": 82, "height": 54 },
    { "type": "progress", "sprite": "minecraft:container/furnace/burn_progress",
      "x": 24, "y": 18, "width": 24, "height": 16, "ticks_value": "cooking_time" },
    { "type": "text", "text": "hello.category.experience", "value": "experience",
      "x": 82, "y": 45, "align": "right" }
  ]
}
```

| Field | Effect |
| --- | --- |
| `title` | A translation key. |
| `icon` | The tab's item. |
| `recipe_types` | The recipe types it shows. |
| `width`, `height` | The size of one recipe, in GUI pixels. |
| `order` | Tabs sort by it, lowest first (default 0), then by id. |
| `slot_frames` | Draw vanilla's 18x18 slot frame under each slot (default true). Turn it off when a texture already has them. |
| `slots` | Where the recipe's items go. |
| `widgets` | What is drawn besides the slots, in order. |

### Slots

| Field | Effect |
| --- | --- |
| `role` | `input` or `output`. |
| `index` | The first input or output this slot shows (default 0). |
| `x`, `y` | The top left corner of the 18x18 slot (the item sits 1 pixel in). |
| `columns`, `rows` | A block of consecutive slots, starting at `index`. |
| `grid` | `[width, height]`: a crafting grid. A shaped recipe is placed in it as vanilla places it in the crafting grid. |
| `big` | A 26x26 result frame. |

A slot with several items cycles through them once a second; Shift stops it. Inputs and outputs can carry a chance, an amount range and notes; these show in the slot's tooltip.

### Widgets

| `type` | Fields | Draws |
| --- | --- | --- |
| `texture` | `texture`, `x`, `y`, `u`, `v`, `width`, `height`, `texture_width`/`texture_height` (default 256) | A part of a texture, as vanilla's `blit`. |
| `sprite` | `sprite`, `x`, `y`, `width`, `height` | A GUI sprite. |
| `progress` | `sprite`, `x`, `y`, `width`, `height`, `direction` (`right`/`up`), `ticks` or `ticks_value` | A sprite that fills over that many ticks, then starts over. |
| `text` | `text`, `x`, `y`, `value`, `divide` (default 1), `align` (`left`/`center`/`right`), `color` (default `#404040`), `shadow` | A translated text; `%s` takes the recipe's value, divided by `divide`. |
| `graph` | `x`, `y`, `width`, `height`, `color` | The recipe's graph as an area; the tooltip names the y and value under the mouse. |
| `entity` | `x`, `y`, `width`, `height` | The recipe's entity. |
| `shapeless` | `x`, `y`, `sprite` (default `bei:shapeless`) | A marker shown only for a crafting recipe without a shape. |

Values that recipes carry:

| Recipe type | Values |
| --- | --- |
| `minecraft:smelting`, `blasting`, `smoking`, `campfire_cooking` | `cooking_time` (ticks), `experience` |
| `melon:trading` | `level`, `max_uses`, `xp` |

### Recipe types

| Type | Recipes |
| --- | --- |
| `minecraft:crafting` | Shaped, shapeless and transmute recipes; the special ones by example. |
| `minecraft:smelting`, `blasting`, `smoking`, `campfire_cooking` | Cooking. |
| `minecraft:stonecutting` | Stonecutter. |
| `minecraft:smithing` | Smithing transform and trim. |
| `minecraft:brewing` | Potion brewing, for each potion item. |
| `melon:world_gen` | Ores: blocks per chunk at each y, as a graph. |
| `melon:block_drops` | Loot tables of blocks. |
| `melon:mob_drops` | Loot tables of entities. |
| `melon:chest_loot` | Loot tables of structure chests. |
| `melon:trading` | Villager and wandering trader trades. |

The list's own texts (tooltips such as `bei.tooltip.chance`, the search hint) use `bei.*` keys; the mod that turns on the list ships them.

Recipes come from vanilla's data, from mods' recipe files and from the server's recipe book. The `melon:*` types show vanilla's data; a server's own datapacks can't be seen from the client.

## Recipe catalysts

`data/hello/recipe_catalyst/smelting.json`:

```json
{ "category": "hello:smelting", "items": ["furnace", "hello:kiln"] }
```

The items show beside the category's tabs. Their uses list the category. Catalysts of all mods add up.

## The item list

`data/<ns>/item_list.json` turns on the item list beside menus. If several mods ship one, the first mod by id wins. Every field is optional:

```json
{
  "enabled": true,
  "columns": 9,
  "bookmarks": true,
  "cheat": "off",
  "resources": true,
  "search": { "mod_name": "require_prefix", "tag": "require_prefix",
              "tooltip": "enabled", "tab": "disabled", "id": "disabled" },
  "keys": { "toggle": "key.keyboard.o", "focus_search": "key.keyboard.f",
            "recipes": "key.keyboard.r", "uses": "key.keyboard.u",
            "bookmark": "key.keyboard.a", "back": "key.keyboard.backspace",
            "next_page": "key.keyboard.page.down", "previous_page": "key.keyboard.page.up" },
  "options": { "enabled": "enabled", "search.tooltip": "search_tooltip", "keys.uses": "key_uses" }
}
```

| Field | Effect |
| --- | --- |
| `enabled` | Shows the list. |
| `columns` | At most this many columns. |
| `bookmarks` | The bookmark list on the left. |
| `cheat` | `off`, or `give`: a click gives the item. In creative this goes through the inventory, elsewhere through `/give` when the server's command tree offers it. |
| `resources` | The `melon:*` recipe types. |
| `search` | Per prefix (`@` mod, `#` tag, `$` tooltip, `%` creative tab, `&` id): `enabled` (searched without the prefix too), `require_prefix`, or `disabled`. |
| `keys` | Keys as vanilla names them. `toggle` and `focus_search` are held with Ctrl. |
| `options` | Fields that follow the mod's [config](config.md) options, by dotted path. They are read live, so the list follows the config screen at once. |
