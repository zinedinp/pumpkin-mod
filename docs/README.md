# Docs

> Early alpha: format and API may change.

Each page covers one thing a mod does, with the files and fields it needs. The [main README](../README.md) explains the package, the tiers and `melon-mod.toml`.

## Content

- [Add a block](add-a-block.md)
- [Add an item](add-an-item.md)
- [Make a weapon](make-a-weapon.md): attack damage, speed, durability
- [Item functions](item-functions.md): two-handed and what follows
- [Add a creative tab](add-a-creative-tab.md)
- [Tags](tags.md): put blocks and items in tags
- [Materials](materials.md): `melon:ingots/steel` and the like, made from tag prefixes and materials

## Code

- [The `pumpkin-mod` tool](tool.md): start, check, link and pack a mod
- [Module API](api/README.md): what client and server WASM modules can call
- [Channels](channels.md): a mod's own network channels, their bit layout and the handshake at login

## Settings

- [Config](config.md): options the host turns into a config screen

## Example

The [example mod](https://github.com/zinedinp/pumpkin-melon-mod-example) ships a block and a creative tab, with a test that checks its files fit together.
