# Server: module

[`wit/server/module/module.wit`](../../../wit/server/module/module.wit) · client counterpart: [module](../client/module.md)

A server module is a Pumpkin plugin component that also imports the mod's own interfaces. Everything a plugin can do (events, players, worlds, commands, container menus, recipes) is the plugin API, `pumpkin:plugin@0.2.0`. [`pumpkin-mod-server`](../../../guest/server) forwards it one to one as `pumpkin_mod_server::plugin` and at its top level, so the plugin API's own docs apply unchanged.

Worlds:

| World | For |
| --- | --- |
| `module` | Any server module: the plugin API plus [config](config.md) |
| `look-provider` | A module that adds [look panel lines](look.md) |
