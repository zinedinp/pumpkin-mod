# Client: module

[`wit/client/module.wit`](../../../wit/client/module.wit) · server counterpart: [module](../server/module.md)

A client module exports `lifecycle`:

- `init`: once, after loading. An error turns the module off.
- `handle(events)`: what happened since the last call, in order. The host batches events, so one call may carry a click and the ticks after it.

```rust
use pumpkin_mod_client::events::Event;

#[derive(Default)]
struct MyModule;

impl pumpkin_mod_client::Module for MyModule {
    fn init(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn handle(&mut self, events: Vec<Event>) {
        for event in events {
            if let Event::Menu(menu) = event {
                // lay out a panel beside menu.right
            }
        }
    }
}

pumpkin_mod_client::register_module!(MyModule);
```

## Events

| Event | When |
| --- | --- |
| `menu(menu-info)` | A menu opened, or the open one moved (the recipe book toggled) |
| `menu-closed` | The menu closed |
| `click(click)` | A press in one of the module's regions; carries the item under the mouse |
| `release(release)` | The button of that click let go, wherever the mouse is (dragging) |
| `scroll(scroll)` | The wheel over a region that takes it, with Shift, Control and Alt as held |
| `key(key)` | A key the module bound (see [gui](gui.md#keys)) |
| `escape` | Escape while a layer of the module is modal |
| `field-changed`, `field-key` | A text field's value changed; Enter, Up or Down in it |
| `tick` | 20 times a second while in a world |
| `resized(size)` | The GUI size changed |
| `language` | The language changed; texts and the catalog follow |
| `recipes` | The recipe registry changed |
| `config` | The mod's config changed |
| `channels(list<negotiated>)` | After joining a server: the mod [channels](channels.md) that are on, with version and features |
| `packet(received)` | A packet on one of the mod's channels |

Input reaches a module only where its panel takes it; everything else goes to the menu as in vanilla.
