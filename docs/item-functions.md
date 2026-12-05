# Item functions

> Early alpha: fields may still change.

Vanilla's components cover a lot: food, tools, armour, shields, cooldowns. Item functions are what the host adds on top, as plain switches in the item file. They need no code and work the same on every platform.

## Two-handed

A two-handed item in the main hand leaves the off hand unusable: no shield blocking, no eating, no placing, no using from the off hand.

```json
{
  "id": "hello:longsword",
  "durability": 1200,
  "weapon": { "attack_damage": 9.0, "attack_speed": 1.2 },
  "two_handed": true
}
```

What the host does:

- The server ignores off-hand use and placing while a two-handed item is in the main hand.
- Selecting a two-handed item stops an off-hand use already running, such as a raised shield.
- Melon does not try the off hand at all, so nothing flickers.

What stays as before:

- The off hand still holds its item; only using it is blocked. Totems in the off hand still work.
- A two-handed item in the off hand blocks nothing. Only the main hand counts.
- Attacking is unchanged.

A vanilla client on a Pumpkin server does not know the switch. It may start the off-hand animation for a moment before the server refuses.

## Planned

More switches will follow the same pattern: a field in the item file that the host enforces on both sides. Behaviour that needs real logic, such as an ability on right click or an effect on hit, comes with the WASM tier: a WASM module of the mod gets events for its items and answers through the host API.

## See also

- [Make a weapon](make-a-weapon.md)
- [Add an item](add-an-item.md)
