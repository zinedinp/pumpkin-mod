# Server: channels

[`wit/server/deps/channels/channels.wit`](../../../wit/server/deps/channels/channels.wit) · client counterpart: [channels](../client/channels.md)

A mod's own channels to its clients, as its `data/<ns>/channels/*.toml` describe them; see [Channels](../../channels.md) for the file and the handshake at login. Players are named by their UUID.

| Call | Does |
| --- | --- |
| `send(player, channel, packet)` | Sends a packet; fails when the channel is off for that player or the packet does not fit the file |
| `active(player, channel)` | Whether the channel is on for the player, with the client's version and the agreed features |
| `players(channel)` | The online players that have it on |

To get packets, a module exports the world `channel-handler` (feature `channels`, `pumpkin_mod_server::register_channel_handler!`): `receive(player, channel, packet)`, async. Only the modules of the mod that defines the channel get its packets; packets that do not fit the file never reach them.
