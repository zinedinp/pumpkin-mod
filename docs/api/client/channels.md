# Client: channels

[`wit/client/deps/channels/channels.wit`](../../../wit/client/deps/channels/channels.wit) · server counterpart: [channels](../server/channels.md)

A mod's own channels to its server side, as its `data/<ns>/channels/*.toml` describe them; see [Channels](../../channels.md) for the file and the handshake. The host writes and reads the bytes and checks them against the file. A packet is a name and fields; a field holds one `scalar` (boolean, signed, unsigned, float, text, bytes, uuid, pos) or a list of them (`many`).

- After joining, the event `channels` lists the channels that are on, with the server's version and the features both agreed on.
- Each packet of the mod's channels from the server comes as the event `packet` (channel and packet).
- `send(channel, packet)` sends one; it fails when the channel is off, the packet does not fit the file or it would be sent the wrong way.
- `active(channel)` tells whether a channel is on, with its version and features.

```rust
use pumpkin_mod_client::channels::{self, Scalar, Value, packet};

let ask = packet("ask", [("pos", Value::One(Scalar::Pos((10, 64, -3))))]);
if let Err(e) = channels::send("machines:energy", &ask) {
    // off on this server, or the packet does not fit
}
```
