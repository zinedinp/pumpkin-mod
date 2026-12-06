# Client: recipes

[`wit/client/recipes/recipes.wit`](../../../wit/client/recipes/recipes.wit) · server counterpart: the plugin API's `recipe`, which registers recipes

`registry.all()` gives every recipe the client knows: vanilla's, the mods', and those the server's recipe book sent. Each has its type, inputs and outputs (each slot any of several stacks), a shape for shaped recipes, numbers such as `cooking_time` and `experience`, and the recipe book id for `place-recipe` when the server sent it.

`revision()` changes when the recipe book or the mods' recipes change; a `recipes` event says so too.
