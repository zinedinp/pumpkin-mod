# Server: look

[`wit/server/deps/look/look.wit`](../../../wit/server/deps/look/look.wit) · client counterpart: the [look panel](../../look-panel.md) rules

A module that also exports the world `look-provider` (feature `look`, `pumpkin_mod_server::register_look!`) exports `provider.gather`: the lines only the server knows about what a player looks at (a furnace's contents, a spawner's mob). Lines are made of the same elements as the look panel rules: text components, items, item grids, bars, hearts, space and icons (a GUI sprite, 9x9, like a checkmark).

The host does the rest: the `melon:look` channel, the handshake, the reach check and the answer. It asks every module that exports `gather` and sorts their answers by `order`. A module has nothing to say for a target by returning none.
