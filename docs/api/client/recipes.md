# Client: recipes

[`wit/client/deps/recipes/recipes.wit`](../../../wit/client/deps/recipes/recipes.wit) · server counterpart: the plugin API's `recipe`, which registers recipes

`registry.all()` gives every recipe the client knows: vanilla's, the mods', and those the server's recipe book sent. Each has its type, inputs and outputs (each slot any of several stacks), a shape for shaped recipes, numbers such as `cooking_time` and `experience`, and the recipe book id for `place-recipe` when the server sent it. A slot also says the tag it accepts (`tag`, when the recipe names one, for "accepts any #minecraft:planks") and the fluid it stands for (`fluid`): set when every stack is that fluid's bucket (`minecraft:water_bucket` gives `minecraft:water`), the buckets staying among the stacks.

`revision()` changes when the recipe book or the mods' recipes change; a `recipes` event says so too.

## item-uses

What items do outside recipes, for the categories a recipe viewer shows beside them, worked out from the client's item data (the server's datapacks stay unseen):

| Call | Gives |
| --- | --- |
| `fuels()` | Items with a `cooking_fuel` component: burn ticks and cooking speed in a furnace and in a blast furnace or smoker |
| `compostables()` | Items with a `compostable` component and the chance each raises the composter's level |
| `anvil()` | Repairs with a second item and with materials, and enchanted books on items, with the level cost of each result |
| `grindstone()` | Repairs with a second item, and taking enchantments off |

Anvil and grindstone uses come as `station-use`: stacks for the two inputs and the result that go together by index (a list of one goes with every index, an empty one leaves the slot empty), as JEI's anvil and grindstone categories show them. Costs and results are survival's; a use costing 40 levels or more is left out.
