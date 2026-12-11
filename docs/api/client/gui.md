# Client: gui

[`wit/client/deps/gui/`](../../../wit/client/deps/gui) · server counterparts: container menus and dialogs ([GUIs](../../gui.md))

## panel

A module shows panels beside or over the open menu. A panel is a held list of draw ops: the module sets it when something changes, the host draws it every frame without calling the module. Progress bars, cycling items and item tooltips are animated by the host.

```rust
use pumpkin_mod_client::PanelBuilder;
use pumpkin_mod_client::panel::{Layer, set};
use pumpkin_mod_client::types::Rect;

let slot = Rect { x, y, width: 18.0, height: 18.0 };
let mut panel = PanelBuilder::new();
panel.sprite("minecraft:container/slot", slot);
panel.item(stack, x + 1.0, y + 1.0);
panel.highlighted_region(1, slot, false, 0x80FF_FFFF);
set(Layer::BesideMenu, &panel.build());
```

| Op | Draws |
| --- | --- |
| `item` | An item with count and durability bar; its tooltip on hover, plus extra lines |
| `cycle` | Items one after another, a new one every `period` ticks; Shift stops it |
| `sprite` | A GUI sprite, stretched, tiled or nine-sliced as its `.mcmeta` says |
| `texture` | A part of a texture, as `GuiGraphics.blit` |
| `text` | Text with `§` codes, aligned, cut with an ellipsis past `max-width` |
| `fill` | A rectangle of one colour |
| `progress` | A sprite that fills over `ticks`, then starts over; `shrink` empties it instead (a furnace flame), `steps` jumps through set lengths (the brewing stand's bubbles) |
| `tooltip` | Lines shown while the mouse is over a rectangle |
| `entity` | An entity of a type, turning toward the mouse like the inventory's player |
| `field` | A text field (below) |
| `hover` | The next `count` ops draw only while the mouse is over a region (or only while it is not) |
| `fluid` | A fluid's still texture in its colour, 16x16; on hover its name and mod, plus extra lines |

Layers: `beside-menu` draws after the menu and before its tooltips; `over-menu` draws over it, like a screen of its own. A `modal` layer takes every click and key. With `hides-menu` too, the menu is not drawn while the panel shows: Melon draws a screen's background in its place (the world blurred and dimmed), as JEI's recipe screen replaces the menu. Without such a panel the menu draws as in vanilla.

### Regions

Clicks and wheel turns inside a region go to the module as events; elsewhere they go to the menu. Where regions overlap, the later one wins. A region with `hover` lights up under the mouse, like a slot, without any event.

For more than a fill, `hover` ops tie the ops after them to a region: they draw only while the mouse is over it (or, with `hovered` false, only while it is not). The host decides every frame, without calling the module. Placed before an item, the ops draw under it, after it over it, as vanilla's `slot_highlight_back` and `slot_highlight_front`; a pair swaps a button's sprite for its highlight:

```rust
panel.hover(7, false, |p| { p.sprite("jei:button", rect); });
panel.hover(7, true, |p| { p.sprite("jei:button_highlight", rect); });
panel.region(7, rect, false);
```

### Keys

A key binding names a key as vanilla does (`key.keyboard.r`), with or without Control, and when it counts: `always`, `over-item` (an item of the panel or the menu is under the mouse) or `modal`. While a text field of the menu has focus (creative search, anvil), bound keys go to the menu.

## text-field

Vanilla's `EditBox`, kept by the host: cursor, selection, clipboard and scrolling. `create` gives an id; place the field with a `field` op. A click focuses it, a right click empties it, Escape leaves it. Changes come as `field-changed`; Enter, Up and Down as `field-key`.

## text

`width(text)` in the GUI font, `translate(key, args)` from the loaded lang files (the mod's included), `language()`, `advanced-tooltips()` (F3+H is on: show ids).

## clipboard

`set(text)` puts text on the system clipboard (JEI's copy id).

## key-mappings

`bound-key(name)` gives the key a mapping is bound to in the controls screen, as vanilla names keys: `key.inventory` gives `key.keyboard.e` (or whatever the player chose), an unbound one `key.keyboard.unknown`, an unknown mapping none. Handy to bind a module key to the same key as a vanilla action, or to name it in a tooltip.

## menu

`current()` describes the open menu: its type and title, container id, slot count, its box (with the recipe book), the GUI size and scale (window pixels per GUI pixel, to snap to whole pixels) and the free space left and right of it (right of vanilla's effect column). `slots()` gives what its slots hold, `carried()` the stack on the mouse.
