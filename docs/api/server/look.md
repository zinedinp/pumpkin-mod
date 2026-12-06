# Server: look

[`wit/server/look/look.wit`](../../../wit/server/look/look.wit) · client counterpart: the [look panel](../../look-panel.md) rules

A module of the world `look-provider` exports `provider.gather`: the lines only the server knows about what a player looks at (a furnace's contents, a spawner's mob). Lines are made of the same elements as the look panel rules: text components, items, item grids, bars, hearts and space.

The host does the rest: the `melon:look` channel, the handshake, the reach check and the answer. It asks every module that exports `gather` and sorts their answers by `order`. A module has nothing to say for a target by returning none.
