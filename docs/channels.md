# Channels

> Early alpha: format and API may change.

A mod can talk to its other side over channels of its own. It describes each channel in a file: name, protocol version, features, the header word and every packet with its fields. The hosts agree on the channels at login, and they write and read the bytes. Modules send and receive packets as named fields.

## The file

`data/<ns>/channels/<name>.toml`, in the mod's namespace:

```toml
name = "machines:energy"     # the plugin channel; namespace = the folder's
version = "1.2.0"            # protocol version, semver
required = false             # true: a client without it may not join
features = ["delta", "names"]

[header]                     # one word in front of every packet
bits = 32                    # 8, 16, 32 or 64; big-endian
magic    = { mask = "0xFF000000", value = "0xA7" }
version  = { mask = "0x00F00000" }   # the protocol's major version
kind     = { mask = "0x000F0000" }   # which packet (required)
length   = { mask = "0x0000FFF0" }   # body length in bytes
features = { mask = "0x0000000F" }   # the features the body is written with

[packet.update]
kind = "0x1"
direction = "s2c"            # s2c | c2s | both
fields = [
  { name = "pos", type = "block-pos" },
  { name = "energy", type = "u32" },
  { packed = "u8", bits = [
    { name = "tier", mask = "0xF0" },
    { name = "active", mask = "0x01", feature = "delta" },
  ] },
  { name = "slots", type = "list", of = "string", max = 64, feature = "names" },
]
```

### Header

Only `kind` is required. Every part is a mask of contiguous bits in the word; parts may not overlap. Values are read and written shifted down: with `kind = { mask = "0x000F0000" }`, kind 1 is `0x00010000` in the word.

| Part | Holds |
| --- | --- |
| `magic` | The constant `value`. A packet with another value is dropped. |
| `version` | The protocol's major version. A packet of another major is dropped. |
| `kind` | The packet's `kind`. |
| `length` | The body's length in bytes; a packet whose body differs is dropped. |
| `features` | One bit per feature, in the order of `features`: which feature fields the body carries. Without it, the body carries those of all agreed features. |

Numbers may be written in hex (`"0xFF"`), decimal (`"12"`) or as TOML integers.

### Fields

Fields follow the header in the order the file lists them. Numbers are big-endian.

| `type` | Wire | Value in a module |
| --- | --- | --- |
| `bool` | 1 byte, 0 or 1 | `boolean` |
| `u8` `u16` `u32` `u64` | 1, 2, 4, 8 bytes | `unsigned` |
| `i8` `i16` `i32` `i64` | 1, 2, 4, 8 bytes | `signed` |
| `f32` `f64` | IEEE 754 | `float` |
| `varint` `varlong` | as in Minecraft's packets | `signed` |
| `string` | `VarInt` length + UTF-8; `max` bytes (default 32767) | `text` |
| `bytes` | `VarInt` length + bytes; `max` (default 32767) | `bytes` |
| `uuid` | 16 bytes | `uuid` (`8-4-4-4-12` hex) |
| `block-pos` | Minecraft's packed position, 8 bytes | `pos` |
| `list` | `VarInt` count (at most `max`, required), then `of` values | `many` |

`{ packed = "u8" | "u16" | "u32" | "u64", bits = [...] }` puts several fields into one word, each at its mask. A field one bit wide is a `boolean`, wider ones are `unsigned`.

A field (or a packed bit field, or a whole packed word) with `feature` is only on the wire when that feature is agreed on. Sending, fields of features that are off are left out.

A packet is at most 32767 bytes, the limit of a play custom payload.

### What is checked

When the mod loads: masks without gaps, inside the word and not overlapping; every `kind` fits its mask and is unique; feature names known and unique (at most 64); the magic value and the protocol's major fit their masks; lists have `max`. A file that fails is logged with the packet and field and left out; `pumpkin-mod check` and `pack` name the same errors before the mod ships.

## The handshake

The channels go along with the mod check at login (`melon:mods`): each side lists its channels with name, version, required flag, features and owner mod. Both sides then come to the same result:

| | Client has it, version fits | Version does not fit | Client lacks it |
| --- | --- | --- | --- |
| optional | on, with the features both offer | joins, chat error, off | joins, off, nothing said |
| required | on, with the features both offer | joins, chat error, off | **not let in** |

Versions fit by Cargo's rule (`^`): the server's 1.2.0 takes a client's 1.2.0 up to below 2.0.0. The channels of an optional mod whose own version does not fit are off as well.

## In a module

Server modules (feature `channels` of `pumpkin-mod-server`):

```rust
use pumpkin_mod_server::channels::{self, Handler, Packet};

struct Echo;

impl Handler for Echo {
    async fn receive(player: String, channel: String, packet: Packet) {
        let _ = channels::send(&player, &channel, &packet);
    }
}

pumpkin_mod_server::register_channel_handler!(Echo);
```

`send(player, channel, packet)` fails when the channel is not on for that player; `active(player, channel)` gives the agreed version and features; `players(channel)` the players that have it on. Only the modules of the mod that defines a channel receive its packets.

Client modules get the event `channels` after joining (the channels that are on) and `packet` for each packet; `channels::send(channel, packet)` sends one. See [client channels](api/client/channels.md) and [server channels](api/server/channels.md).
