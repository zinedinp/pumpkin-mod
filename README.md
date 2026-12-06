> **Under development: early alpha.** The mod format, the manifest and the host API change without notice. Do not build anything you need to keep on it yet.

# pumpkin-mod

Zip mods for [Melon](https://github.com/zinedinp/Melon-Client) and its Pumpkin server: the `melon-mod.toml` manifest, dependency checks, building native source with `rustc` or picking prebuilt libraries, and the C ABI native mods are loaded through.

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
├── wasm/
│   ├── client/<name>.wasm  client modules of the bundle (or <name>/ as a crate to build)
│   └── server/<name>.wasm  server modules of the bundle
├── src/                    native source: a cdylib crate (Cargo.toml, src/lib.rs)
└── native/<triple>/        prebuilt native libraries, one folder per target
```

Every part is optional, but the manifest must declare what is there, and the host refuses a zip whose contents and manifest disagree.

## Tiers

### Datapack

`data/` becomes the datapack `mod/<id>` (planned; today the host reads its own interfaces from it). Where vanilla datapacks stop, the host offers data interfaces of its own: today blocks (`data/<ns>/blocks/*.json`), items (`data/<ns>/items/*.json`) and creative tabs (`data/<ns>/creative_tab.json`). The [docs](docs/README.md) show each. New interfaces are added to the host as mods need them.

### WASM

Client and server code, written like plugins, but **not a standalone plugin**. WASM modules are part of the mod's bundle:

- a side may have several modules,
- they share the mod's id, version, permissions and data with its assets and datapack,
- they load, update and switch off together with the mod.

Modules are WebAssembly components on WASI 0.3 with limits on time (epochs) and memory. The host enforces the mod's permissions through WASI: a module can only reach what the manifest asked for and the player allowed. The [module API](docs/api/README.md) lists what client and server modules can call.

### Native

Client and server code as a native library, loaded through a C ABI. It runs with the game's full rights, so it is **dangerous**:

- Before a native mod loads for the first time, the player sees a warning listing the permissions it requests, with guidance on what that means.
- The consent is stored per mod id, version and SHA-256 of the zip. A new version with different permissions asks again.
- Its permissions are declared, not enforced. That is the reason for the warning.

**Source is the default.** The launcher builds `src/` with `rustc` and caches the result per target. A mod may also ship **prebuilt targets** in `native/<triple>/` and list them in the manifest. A matching prebuilt library is taken first, and otherwise the source is built. Prebuilt libraries matter for players without `rustc` and for iOS, which allows no `rustc` at all (otherwise only a Mac build server could serve it). A binary-only mod must say so (`source = false`).

## Permissions

| Permission | Allows |
| --- | --- |
| `network.dns`, `network.tcp[.connect/.bind]`, `network.udp[.connect/.bind/.outgoingdatagram]`, `network.loopback`, `network.outbound` | Network access |
| `http.outbound` | HTTP requests |
| `fs.read.data`, `fs.write.data` | Reading and writing the mod's data folder |
| `sys.env`, `sys.env.<NAME>` | All environment variables, or one |
| `sys.info`, `sys.info.cpu`, `sys.info.ram`, `sys.info.os` | System information |
| `server.remote` | A client mod stays active on servers that are not the player's own, and may send them its payloads |
| `client.inventory` | A client module fills crafting grids (`PlaceRecipe`) and sets creative slots |
| `client.command` | A client module sends commands for the player |

The network, HTTP, file and system names are Pumpkin's plugin permissions. WASM is held to them, while native code only declares them.

## `melon-mod.toml`

```toml
[mod]
id = "hello"                    # 1-64 of a-z 0-9 _ -; also the namespace
version = "0.1.0"               # semver
name = "Hello Melon"
description = "A block and a native hello."
authors = ["Someone"]
license = "MIT"
icon = "icon.png"               # a PNG inside the zip
side = "both"                   # client | server | both
api = 1                         # the host API the mod is written for
source = "https://github.com/someone/hello"   # git link, for open-source mods
permissions = ["fs.write.data"]

[provides]
assets = true                   # assets/
datapack = true                 # data/
config = true                   # config.toml, see docs/config.md

[provides.wasm]                 # the bundle's modules: wasm/<side>/<name>.wasm
client = ["hud"]
server = ["logic", "worldgen"]

[provides.native]               # without this table: no native code
source = true                   # default: src/ is built with rustc
prebuilt = ["linux-x64", "windows-x64"]   # targets shipped in native/<triple>/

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
- `api` must be one the host offers. It also sets the oldest `rustc` that builds the mod's native source: API 1 needs rustc 1.100.1 or newer.
- WASM modules only on a side the mod runs on. `source = false` needs at least one prebuilt target. Prebuilt targets are `linux-x64`, `linux-arm64`, `windows-x64`, `macos-arm64`, `macos-x64` or their full triples.
- `[origin]` is required. Ports and cleanroom implementations link the original.
- The old flat format (`id = …` at the top) is refused with a pointer here.

## Dependencies

Versions are semver ranges (`"^1.2"`, `">=1.2, <2"`, `"*"`). Before the game starts, the enabled mods are checked against each other:

- every required dependency is there and enabled, at a matching version,
- it runs on every side the mod needs it on,
- no mod meets one it declares incompatible,
- no id is installed twice.

**If anything is unmet, the game does not start.** The server (standalone or integrated in Melon) refuses to start and names the reason; Melon shows it when the world fails to open. The launcher checks before launching as well and names each problem in a pop-up. Optional dependencies only have to match their version when they are there.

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
| Config | schema, values file, config screen in Melon and the launcher, values for data files, native code and WASM | |
| Mods screen | Melon: list, details, config (title and pause menu); launcher: mod page with details and config | |
| WASM tier | [module API 0.2](docs/api/README.md) on WASI 0.3; client modules in Melon with time and memory limits; server modules as Pumpkin plugins plus the mod's own interfaces | more interfaces as mods need them |
| Native tier | C ABI, `rustc` build and cache, prebuilt per target | warning and consent with permissions, guidance |
| Permissions | declared and validated | enforced for WASM, shown for native |
| Mod portal | | verified mods, signing, guidelines above |
| Other archive formats | | after zip |

## Use

```rust
use pumpkin_mod::{PrepareOpts, Side, activate, prepare};

let opts = PrepareOpts { side: Side::Server, ..PrepareOpts::for_game_dir(game_dir) };
let report = prepare(&opts, |event| println!("{}: {}", event.id, event.message))?;
activate(&report.mods);
```

`activate` and `register_data` come with the default feature `host`, which pulls in `pumpkin-data`. A tool that only reads mods, as the launcher does (manifests, config, dependency check), turns it off with `default-features = false`.

The [`pumpkin-mod` tool](docs/tool.md) starts, checks and packs mods (`pumpkin-mod new`, `pumpkin-mod pack`). The [example mod](https://github.com/zinedinp/pumpkin-melon-mod-example) shows a finished one.

## License

GPL-3.0
