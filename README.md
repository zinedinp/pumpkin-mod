> **Under development: early alpha.** The mod format, the manifest and the host API change without notice. Do not build anything you need to keep on it yet.

# pumpkin-mod

Zip mods for [Melon](https://github.com/zinedinp/Melon-Client) and its Pumpkin server: the `melon-mod.toml` manifest, dependency checks, and each module of a mod built with `rustc` or picked prebuilt, as a WASM component or a native library against the same WIT API.

[Deutsch](README.de.md) · [Example mod](https://github.com/zinedinp/pumpkin-melon-mod-example) · [Docs](docs/README.md): add a block, an item, a weapon, a config

## Philosophy

**A small API for the best performance, with no compromise on safety or cross-platform behaviour.**

- **The host does the heavy work.** The client and the server own everything that costs: rendering, meshing, lighting, world logic, networking, registries. A mod gets a narrow interface to them. It describes what it adds; the host runs it.
- **The lightest tier that can do it.** Data before code, sandboxed code before native code:
  1. **Datapack**: if datapacks (and the host's data interfaces) can express the idea, no code at all.
  2. **WASM**: sandboxed code for logic that data cannot express.
  3. **Native**: the escape hatch, for ideas that would otherwise need the host to be reworked.
- **When the interface is missing, the host grows.** A common need goes into the host as a data or WASM interface, not into each mod as native code.
- **Same behaviour everywhere.** A mod acts the same on every OS and architecture. Data and WASM are portable by design; native mods must ship source or a library per target.
- **Safety is not optional.** Data and WASM cannot harm the player's machine. Native code can, so the player is warned, shown what it asks for and guided before it loads.

## The package

A mod is one archive. Zip is the format today; other archive formats may follow.

```text
hello.zip
├── melon-mod.toml          what the mod is, provides, may do, needs (see below)
├── icon.png                optional, shown in the launcher and the mod portal
├── config.toml             optional, the mod's options; the host draws the config screen
├── assets/<namespace>/     models, textures, sounds, lang: a resource pack
├── data/<namespace>/       a datapack, plus the host's data interfaces (blocks, items, creative tabs)
├── modules/
│   ├── client/<name>/      a client module's crate (Cargo.toml, src/lib.rs), built by the host
│   ├── client/<name>.wasm  or the module prebuilt as a WASM component
│   └── server/…            server modules, the same way
└── native/<triple>/<side>/ prebuilt native modules, one folder per target
```

Every part is optional, but the manifest must declare what is there, and the host refuses a zip whose contents and manifest disagree.

## Tiers

### Datapack

`data/` becomes the datapack `mod/<id>` (planned; today the host reads its own interfaces from it). Where vanilla datapacks stop, the host offers data interfaces of its own: today blocks (`data/<ns>/blocks/*.json`), items (`data/<ns>/items/*.json`) and creative tabs (`data/<ns>/creative_tab.json`). The [docs](docs/README.md) show each. New interfaces are added to the host as mods need them.

### Modules

Client and server code is split into **modules**: one Rust crate each, under `modules/<side>/<name>/`. A module is part of the mod's bundle, **not a plugin**:

- a side may have several modules,
- they share the mod's id, version, permissions, config and data with its assets and datapack,
- they load, update and switch off together with the mod.

Melon runs the client modules; on the server, Pumpkin's **mod host** runs them, apart from its plugins (they are not in `plugins/` and not in the plugin list). A server module that wants the Pumpkin plugin API as well (events, commands, the world) opts in and gets it, still run by the mod host and switched off with the mod. The [module API](docs/api/README.md) lists what client and server modules can call.

The same crate builds two ways, against the same WIT API:

- **WASM** (the default): a WebAssembly component on WASI 0.3, with limits on time (epochs) and memory. The host enforces the mod's permissions through WASI: a module can only reach what the manifest asked for and the player allowed.
- **Native**: a native library (`[provides.native]`), loaded through the same WIT API with [pumpkin-native-wit](https://github.com/Pumpkin-MC/Pumpkin) instead of a WASM runtime. Calls into and out of it cost a few nanoseconds, against tens for WASM, so it suits hot loops that cross the API often. It runs with the game's full rights, so it is **dangerous**:
  - Before a native mod loads for the first time, the player sees a warning listing the permissions it requests, with guidance on what that means (planned).
  - The consent is stored per mod id, version and SHA-256 of the zip. A new version with different permissions asks again.
  - Its permissions are declared, not enforced. That is the reason for the warning.

**Source is the default.** The host builds each module's crate with `rustc` and caches the result per module and target. A mod may also ship **prebuilt** modules: `modules/<side>/<name>.wasm`, and for native ones `native/<triple>/<side>/<lib>` for each target the manifest lists. A matching prebuilt file is taken first, and otherwise the source is built. Prebuilt libraries matter for players without `rustc` and for iOS, which allows no `rustc` at all (otherwise only a Mac build server could serve it). A binary-only native mod must say so (`source = false`).

## Permissions

| Permission | Allows |
| --- | --- |
| `network.dns`, `network.tcp[.connect/.bind]`, `network.udp[.connect/.bind/.outgoingdatagram]`, `network.loopback`, `network.outbound` | Network access |
| `http.outbound` | HTTP requests |
| `fs.read.data`, `fs.write.data` | Reading and writing the mod's data folder, `config/<id>/` in the game or server folder |
| `sys.env`, `sys.env.<NAME>` | All environment variables, or one |
| `sys.info`, `sys.info.cpu`, `sys.info.ram`, `sys.info.os` | System information |
| `server.remote` | A client mod stays active on servers that are not the player's own, and may send them its payloads |
| `client.inventory` | A client module fills crafting grids (`PlaceRecipe`) and sets creative slots |
| `client.command` | A client module sends commands for the player |

The network, HTTP, file and system names are Pumpkin's plugin permissions. WASM modules are held to them, while native ones only declare them.

## `melon-mod.toml`

```toml
[mod]
id = "hello"                    # 1-64 of a-z 0-9 _ -; also the namespace
version = "0.1.0"               # semver
name = "Hello Melon"
description = "A block, a client panel and fast machines."
authors = ["Someone"]
license = "MIT"
icon = "icon.png"               # a PNG inside the zip
side = "both"                   # client | server | both
client = "required"             # both mods: "optional" lets clients without it join
api = 2                         # the host API the mod is written for
source = "https://github.com/someone/hello"   # git link, for open-source mods
permissions = ["fs.write.data"]

[provides]
assets = true                   # assets/
datapack = true                 # data/
config = true                   # config.toml, see docs/config.md

[provides.modules]              # the bundle's modules: modules/<side>/<name>/
client = ["hud"]
server = ["logic", "machines"]

[provides.native]               # without this table: every module is WASM
modules = ["server/machines"]   # the modules that run as native libraries
source = true                   # default: their crates are built with rustc
prebuilt = ["linux-x64", "windows-x64"]   # targets shipped in native/<triple>/<side>/

[dependencies]
other = ">=1.2, <2"
extra = { version = "^0.3", optional = true }

[incompatible]
bad = "*"

[origin]
ai = "assisted"                 # none | assisted | generated
kind = "original"               # original | port | cleanroom
original = "https://…"          # required for port and cleanroom: the mod this is based on
```

Rules the host checks:

- Unknown fields are errors, so typos do not pass silently.
- `api` must be one the host offers (1 or 2). It also sets the oldest `rustc` that builds the mod's source: rustc 1.100.1 or newer. Modules need API 2; a mod of API 1 with `[provides.wasm]` is refused with a pointer here (move the crates to `modules/<side>/<name>/` and list them under `[provides.modules]`).
- Modules only on a side the mod runs on. `[provides.native] modules` names modules of `[provides.modules]` as `<side>/<name>`. `source = false` needs at least one prebuilt target. Prebuilt targets are `linux-x64`, `linux-arm64`, `windows-x64`, `macos-arm64`, `macos-x64` or their full triples.
- `[origin]` is required. Ports and cleanroom implementations link the original.
- The old flat format (`id = …` at the top) is refused with a pointer here.
- `client = "optional"` only for `side = "both"`. A mod that adds blocks or items is required on the client anyway.

## Dependencies

Versions are semver ranges (`"^1.2"`, `">=1.2, <2"`, `"*"`). Before the game starts, the enabled mods are checked against each other:

- every required dependency is there and enabled, at a matching version,
- it runs on every side the mod needs it on,
- no mod meets one it declares incompatible,
- no id is installed twice.

**If anything is unmet, the game does not start.** The server (standalone or integrated in Melon) refuses to start and names the reason; Melon shows it when the world fails to open. The launcher checks before launching as well and names each problem in a pop-up. Optional dependencies only have to match their version when they are there.

## Joining a server

At login, a server with mods asks the client which mods and [channels](docs/channels.md) it runs (`melon:mods`). Versions fit by Cargo's rule (`^`): the server's 1.2.3 takes 1.2.3 up to below 2.0.0.

| | Missing on the client | Version does not fit |
| --- | --- | --- |
| Mod on both sides (or adding blocks/items) | not let in | not let in |
| Mod with `client = "optional"` | joins, nothing said | joins, chat error, its channels off |
| Optional channel | joins, channel off | joins, chat error, channel off |
| Required channel | not let in | joins, chat error, channel off |

A vanilla client gets in when nothing is required, else it is told to join with Melon and which mods to install.

After the login, Melon also reports its mods the vanilla way, in 26.4's `minecraft:mod_list`: itself as `melon:melon`, each mod as `melon:<id>` with `melon:version`, `melon:side`, `melon:client` and `melon:adds_ids` (`proto::mod_list`). It decides nothing; the server keeps it for its records (vanilla's `ClientDebugInfo`, `brand(N mods)`), as it does for any client.

## Mod portal (planned)

An official web portal, built into the launcher, serves verified mods. Downloads are signed (minisign, as the launcher's other catalogues are). Guidelines for uploads:

- **AI:** say whether AI was involved (`[origin] ai`).
- **Origin:** say whether the mod is an original, a port or a cleanroom implementation of an existing mod (`[origin] kind`). Ports of Java mods link the original.
- **Money:** ports and cleanroom implementations, which are not the original, may not ask for donations for themselves and may not be paid mods.
- **Tags** are set by the author or an administrator.
- **Review:** a mod's first upload is reviewed before it is listed. Later uploads go live marked *unverified* until reviewed.
- **Source:** open-source mods can add their git link (`[mod] source`).

## Status

| Part | Today | Planned |
| --- | --- | --- |
| Manifest schema, validation | ✅ | |
| Dependency check, start stops on problems | ✅ server, integrated server, launcher pop-up before launch | |
| Datapack tier | JSON blocks, items (weapons, two-handed) and creative tabs | `data/` as datapack `mod/<id>`, more data interfaces |
| Assets | ✅ resource pack of the mod | |
| Config | schema, values file, config screen in Melon and the launcher, values for data files and modules | |
| Mods screen | Melon: list, details, config (title and pause menu); launcher: mod page with details and config | |
| Modules | [module API](docs/api/README.md) (client and server 0.3) on WASI 0.3; client modules in Melon with time and memory limits; server modules in Pumpkin's mod host, with the plugin API when they opt in | more interfaces as mods need them |
| Native modules | same WIT API as WASM through pumpkin-native-wit, `rustc` build and cache per module, prebuilt per target | warning and consent with permissions, guidance |
| Permissions | declared and validated | enforced for WASM, shown for native |
| Mod portal | | verified mods, signing, guidelines above |
| Other archive formats | | after zip |

## Use

```rust
use pumpkin_mod::{PrepareOpts, Side, activate, prepare};

let opts = PrepareOpts { side: Side::Server, ..PrepareOpts::for_game_dir(game_dir) };
let report = prepare(&opts, |event| println!("{}: {}", event.id, event.message))?;
activate(&report.mods);
// report.mods[..].modules: each module's side, kind (WASM or native) and file, for the host's runtime.
```

`activate` registers the mods' data (blocks, items); the host's module runtime loads the modules. `modules_of` finds the prepared modules of an extracted mod again, for a host that loads them apart from `prepare`. `activate` and `register_data` come with the default feature `host`, which pulls in `pumpkin-data`. A tool that only reads mods, as the launcher does (manifests, config, dependency check), turns it off with `default-features = false`.

The [`pumpkin-mod` tool](docs/tool.md) starts, checks and packs mods (`pumpkin-mod new`, `pumpkin-mod pack`). The [example mod](https://github.com/zinedinp/pumpkin-melon-mod-example) shows a finished one.

## License

GPL-3.0
