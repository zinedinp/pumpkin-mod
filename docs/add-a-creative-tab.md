# Add a creative tab

> Early alpha: fields may still change.

A mod gets one creative tab per namespace from `data/<ns>/creative_tab.json`. Melon builds the tab exactly as written, and its items also show up in the search tab.

## The tab file

`data/hello/creative_tab.json`:

```json
{
  "id": "industrial",
  "title": "itemGroup.industrial",
  "icon": "hello:stealframe",
  "row": "bottom",
  "column": 5,
  "aligned_right": true,
  "items": ["hello:stealframe"]
}
```

| Field | Effect |
| --- | --- |
| `id` | The tab's id. A vanilla tab's id is ignored: a mod cannot replace vanilla tabs. |
| `title` | A translation key, named in the mod's `assets/<ns>/lang/*.json`. |
| `icon` | The item shown on the tab. |
| `row`, `column` | Where it sits: `top` or `bottom`, column 0-6. Vanilla's bottom column 5 is the operator tab, shown only to operators, so it is free for a mod. |
| `aligned_right` | In the row's right corner, like the inventory and search tabs. |
| `show_title`, `scrollbar` | Default `true`. |
| `background` | `textures/gui/container/creative_inventory/<background>.png`, default `tab_items`. |
| `type` | `category` (default), `hotbar`, `search` or `inventory`. |
| `operator_only` | Show only to operators. |
| `items` | What the tab lists, in order. |

An entry of `items` is an item id, or an object:

```json
{ "item": "hello:stealframe", "search_only": false, "parent_only": false }
```

- `search_only`: in the search tab only.
- `parent_only`: in this tab only, not in search.
- `generator`: one of vanilla's generated lists: `potions` (with `item`, e.g. `minecraft:potion`), `enchanted_books_max`, `enchanted_books_all`, `goat_horns`.

## Translations

```json
// assets/hello/lang/en_us.json
{ "itemGroup.industrial": "Industrial" }
```

## See also

- [Add a block](add-a-block.md)
- [Add an item](add-an-item.md)
