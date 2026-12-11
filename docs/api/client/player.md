# Client: player

[`wit/client/deps/player/player.wit`](../../../wit/client/deps/player/player.wit) · server counterpart: the plugin API's `player`

## inventory

`main()`: the 36 main slots, hotbar first. `mode()`: the game mode. `has-command(name)`: whether the server's command tree offers `/name`.

## actions

What a module may do for the player. Everything goes out as a vanilla packet, so it works on any server, and the server decides.

| Call | Does | Permission |
| --- | --- | --- |
| `place-recipe` | Vanilla's `PlaceRecipe` for a recipe of the server's recipe book | `client.inventory` |
| `ghost` | Shows a recipe in the menu's grid as a ghost, like the recipe book | none |
| `creative-slot` | Puts a stack into an inventory slot, in creative mode only | `client.inventory` |
| `carry` | Puts a stack on the mouse in the creative menu (JEI's give mode `mouse-pickup`); vanilla's creative menu places it and sends the packets | `client.inventory` |
| `clear-carried` | Deletes the stack on the mouse in the creative menu (JEI's delete by clicking the list); fails elsewhere | `client.inventory` |
| `open-config` | Opens Melon's config screen of the module's mod | none |
| `command` | Sends a command | `client.command` |
| `sound` | Plays a UI sound | none |

Without the permission in `melon-mod.toml` the call returns an error. `carry` also fails outside the creative menu, `open-config` for a mod without config.
