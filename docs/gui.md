# GUIs

> Early alpha: what is marked planned does not work yet.

A mod describes its GUIs; the host draws them. Buttons, text fields, sliders, checkboxes, item slots, bars and texts are the host's, so they look and work the same in every mod, on every platform, and follow the player's language, GUI scale and resource packs. A GUI made only of these parts needs no code: it is a data file.

Code comes in only for what a GUI does: a WASM module answers a button press or fills in what only the server knows. A client module can also show [panels](api/client/gui.md) of its own beside and over menus, built from the same kind of parts.

## Which GUI for what

| You want | Use | Code |
| --- | --- | --- |
| Settings for your mod | [`config.toml`](config.md): the config screen in the launcher and in game | none |
| Lines about what the player looks at | [Look panel](look-panel.md): `data/<ns>/look/*.json` | none; a server module for server-only facts |
| A window with text, items, buttons and inputs | [Dialogs](#dialogs): vanilla dialog JSON | none for links and commands; a server module for your own actions |
| Item slots the player moves items in | [Container menus](#container-menus) | a server module |
| Panels beside or over a menu: lists, recipe views, searches | [Panels](api/client/gui.md) of a client module | a client module |
| A HUD element of your own | the look panel's elements today; free HUD elements are planned | |

## Building blocks

Every data GUI uses the same parts. Texts are [text components](https://minecraft.wiki/w/Text_component_format) as vanilla has them: `"text"`, `"translate"` with `"with"`, `"color"`, `"bold"` and so on. Put your texts in `assets/<ns>/lang/*.json` and refer to them with `translate`, so every language works.

| Part | In | Written as |
| --- | --- | --- |
| Text | look panel, dialogs | a text component |
| Item | look panel, dialogs | `{"item": "minecraft:diamond", "count": 3}`; in dialogs vanilla's `minecraft:item` body |
| Item grid | look panel | `{"items": [...], "columns": 9}` |
| Bar | look panel | `{"progress": 0.4, "text": ...}`: the bundle tooltip's bar |
| Hearts | look panel | `{"hearts": 14, "max": 20}` |
| Button | dialogs | an action button: label, tooltip, width, action |
| Text field | dialogs | `minecraft:text` input, one or more lines |
| Checkbox | dialogs, config | `minecraft:boolean` input; `bool` option |
| Slider | dialogs, config | `minecraft:number_range` input; `int`/`float` option |
| Choice | dialogs, config | `minecraft:single_option` input; `choice` option |
| Item slot | container menus | a slot of a vanilla menu |

## Dialogs

Dialogs are vanilla's (Java 1.21.6 and later): a window with a title, a body of texts and items, inputs and buttons. Melon draws them as vanilla does, so a dialog also works for players on the vanilla client.

`data/hello/dialog/welcome.json`:

```json
{
  "type": "minecraft:multi_action",
  "title": { "translate": "dialog.hello.welcome" },
  "body": [
    { "type": "minecraft:plain_message", "contents": { "translate": "dialog.hello.welcome.text" } },
    { "type": "minecraft:item", "item": { "id": "hello:stealframe" } }
  ],
  "inputs": [
    { "type": "minecraft:text", "key": "name", "label": { "translate": "dialog.hello.name" } },
    { "type": "minecraft:boolean", "key": "news", "label": { "translate": "dialog.hello.news" } }
  ],
  "actions": [
    { "label": { "translate": "dialog.hello.join" }, "action": { "type": "minecraft:dynamic/custom", "id": "hello:join" } }
  ]
}
```

| Kind | Buttons |
| --- | --- |
| `minecraft:notice` | one |
| `minecraft:confirmation` | yes and no |
| `minecraft:multi_action` | a grid of your own |
| `minecraft:dialog_list` | one per listed dialog |
| `minecraft:server_links` | the server's links |

What a button does:

- `open_url`, `copy_to_clipboard`, `run_command` and `show_dialog` need no code.
- `minecraft:dynamic/run_command` puts the inputs into a command template: `"template": "say $(name)"`.
- `minecraft:dynamic/custom` sends the inputs to the server, for a server module to act on.

A server module shows a dialog with `player.show-dialog` and closes it with `player.clear-dialog`. Its buttons can open a URL or send a `custom-click` action: an id and fixed bytes, which come back as a `dialog-click-action` event. The module API cannot yet build the other actions, and the input values do not reach the module yet (planned).

## Container menus

Item slots that hold real items are vanilla menus: chest rows (`generic_9x1` to `generic_9x6`), `generic_3x3`, hopper, furnace, anvil and the others. The server owns the items. The client draws the menu, and the player moves items as in any chest.

A server module opens one with the `gui` resource:

```rust
let gui = Gui::new(Screen::Generic9x3, &title);
gui.set_item(13, &stack).await;
gui.set_allow_grab_items(false).await; // a menu of buttons made of items
player.open_gui(&gui).await;
```

Planned: menus described in `data/<ns>/menu/*.json`, with which slot holds what and what a click does, so a shop or a selection menu needs no code.

## Changing a GUI

- **Data GUIs:** edit the JSON or TOML file and pack again. Config values are read live. Look panel rules and dialogs are read when the mod loads.
- **Texts:** edit the lang files. A missing key shows the key itself, so typos stand out.
- **Looks:** the parts use vanilla's sprites (`tooltip/*`, `container/bundle/*`, `hud/heart/*`, `widget/*`). A resource pack that changes them changes every mod's GUI with them.

## Status

| Part | Status |
| --- | --- |
| Config screen from `config.toml` | works: launcher and Melon |
| Look panel | works: Melon |
| Dialogs from a server module (`show-dialog`): URL and `custom-click` buttons | works: Melon and vanilla clients |
| Input values and the other button actions in the module API | planned |
| Dialogs in a mod's `data/` on Pumpkin | planned |
| Container menus from a server module | works |
| Container menus as data | planned |
| Free HUD elements as data | planned |
| Panels, text fields and entity previews of a client module ([gui](api/client/gui.md)) | works: Melon |

## See also

- [Config](config.md)
- [Look panel](look-panel.md)
- [Client module GUI](api/client/gui.md)
