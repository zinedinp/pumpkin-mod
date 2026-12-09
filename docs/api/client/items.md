# Client: items

[`wit/client/deps/items/items.wit`](../../../wit/client/deps/items/items.wit) · server counterpart: the plugin API's item stacks

## stack

`item-stack` is an id, a count and the data component patch in vanilla's network encoding. Treat `components` as opaque: compare it and hand it back. Empty means the item's defaults.

## catalog

Every item the client knows, with its search texts, in creative tab order, then the rest. It is the base of all item searches; vanilla's creative and recipe book searches use a part of it.

Each entry has the stack, the name and tooltip lines (lower case, current language), namespace and path, the mod's shown name, `max-stack`, tags, creative tabs and whether the creative search lists it.

`revision()` changes when the language or the item set changes: fetch `entries()` again only then. `display-name(stack)` gives the name as shown.

## icons

`icons.warm(stacks)` makes item icons ahead on low priority threads, so the first frame that shows a page of items doesn't wait for them.
