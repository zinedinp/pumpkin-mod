> **In Entwicklung: frühe Alpha.** Mod-Format, Manifest und Host-API ändern sich ohne Ankündigung. Noch nichts darauf bauen, das bestehen bleiben muss.

# pumpkin-mod

Zip-Mods für [Melon](https://github.com/zinedinp/Melon-Client) und seinen Pumpkin-Server: das Manifest `melon-mod.toml`, die Prüfung der Abhängigkeiten, und jedes Modul eines Mods mit `rustc` gebaut oder vorgebaut gewählt, als WASM-Komponente oder als native Bibliothek gegen dieselbe WIT-API.

[English](README.md) · [Beispiel-Mod](https://github.com/zinedinp/pumpkin-melon-mod-example) · [Docs](docs/README.md) (Englisch): Block, Item, Waffe, Config hinzufügen

## Philosophie

**Eine schlanke API für beste Performance, ohne Abstriche bei Sicherheit oder plattformübergreifendem Verhalten.**

- **Der Host macht die schwere Arbeit.** Client und Server besitzen alles, was Leistung kostet: Rendering, Meshing, Licht, Weltlogik, Netz, Registries. Ein Mod bekommt eine schmale Schnittstelle dazu. Er beschreibt, was er hinzufügt; der Host führt es aus.
- **Die leichteste Stufe, die es kann.** Daten vor Code, abgeschotteter Code vor nativem Code:
  1. **Datapack:** Lässt sich die Idee mit Datapacks und den Daten-Schnittstellen des Hosts ausdrücken, braucht es keinen Code.
  2. **WASM:** abgeschotteter Code für Logik, die sich nicht als Daten ausdrücken lässt.
  3. **Native:** der Notausgang für Ideen, die sonst einen Umbau des Hosts bräuchten.
- **Fehlt eine Schnittstelle, wächst der Host.** Ein häufiger Bedarf kommt als Daten- oder WASM-Schnittstelle in den Host, nicht als nativer Code in jeden Mod.
- **Gleiches Verhalten überall.** Ein Mod verhält sich auf jedem Betriebssystem und jeder Architektur gleich. Daten und WASM sind von Natur aus portabel; native Mods liefern Quellcode oder eine Bibliothek pro Ziel.
- **Sicherheit ist nicht optional.** Daten und WASM können dem Rechner des Spielers nicht schaden. Nativer Code kann es. Darum wird der Spieler gewarnt, sieht, was der Mod verlangt, und wird angeleitet, bevor er lädt.

## Das Paket

Ein Mod ist ein Archiv. Heute ist das Format Zip; andere Archivformate können folgen.

```text
hello.zip
├── melon-mod.toml          was der Mod ist, bietet, darf und braucht (siehe unten)
├── icon.png                optional, angezeigt im Launcher und im Mod-Portal
├── config.toml             optional, die Optionen des Mods; der Host zeichnet den Config-Screen
├── assets/<namespace>/     Modelle, Texturen, Sounds, Sprachen: ein Resource-Pack
├── data/<namespace>/       ein Datapack plus die Daten-Schnittstellen des Hosts (Blöcke, Items, Kreativ-Tabs)
├── modules/
│   ├── client/<name>/      das Crate eines Client-Moduls (Cargo.toml, src/lib.rs), gebaut vom Host
│   ├── client/<name>.wasm  oder das Modul vorgebaut als WASM-Komponente
│   └── server/…            Server-Module, genauso
└── native/<triple>/<seite>/ vorgebaute native Module, ein Ordner pro Ziel
```

Jeder Teil ist optional, aber das Manifest muss angeben, was da ist. Stimmen Inhalt und Manifest nicht überein, lehnt der Host das Zip ab.

## Stufen

### Datapack

`data/` wird zum Datapack `mod/<id>` (geplant; heute liest der Host daraus seine eigenen Schnittstellen). Wo Vanillas Datapacks aufhören, bietet der Host eigene Daten-Schnittstellen. Heute sind das Blöcke (`data/<ns>/blocks/*.json`), Items (`data/<ns>/items/*.json`) und Kreativ-Tabs (`data/<ns>/creative_tab.json`). Die [Docs](docs/README.md) zeigen jede davon. Neue Schnittstellen kommen in den Host, wenn Mods sie brauchen.

### Module

Client- und Server-Code ist in **Module** aufgeteilt: je ein Rust-Crate unter `modules/<seite>/<name>/`. Ein Modul ist Teil des Mod-Bundles, **kein Plugin**:

- eine Seite kann mehrere Module haben,
- sie teilen id, Version, Berechtigungen, Config und Daten mit den Assets und dem Datapack des Mods,
- sie laden, aktualisieren und schalten sich zusammen mit dem Mod ab.

Melon führt die Client-Module aus; auf dem Server führt Pumpkins **Mod-Host** sie aus, getrennt von seinen Plugins (sie liegen nicht in `plugins/` und stehen nicht in der Plugin-Liste). Ein Server-Modul, das zusätzlich Pumpkins Plugin-API will (Events, Befehle, die Welt), schaltet sie ein und bekommt sie, weiter vom Mod-Host ausgeführt und mit dem Mod abgeschaltet. Die [Modul-API](docs/api/README.md) listet, was Client- und Server-Module aufrufen können.

Dasselbe Crate baut auf zwei Arten, gegen dieselbe WIT-API:

- **WASM** (Standard): eine WebAssembly-Komponente auf WASI 0.3 mit Grenzen für Zeit (Epochs) und Speicher. Der Host setzt die Berechtigungen des Mods über WASI durch: Ein Modul erreicht nur, was das Manifest verlangt und der Spieler erlaubt hat.
- **Native**: eine native Bibliothek (`[provides.native]`), geladen über dieselbe WIT-API mit [pumpkin-native-wit](https://github.com/Pumpkin-MC/Pumpkin) statt einer WASM-Laufzeit. Aufrufe hinein und heraus kosten wenige Nanosekunden statt Dutzender bei WASM; das lohnt sich für heiße Schleifen, die oft über die API gehen. Sie läuft mit allen Rechten des Spiels und ist deshalb **gefährlich**:
  - Bevor ein nativer Mod zum ersten Mal lädt, sieht der Spieler eine Warnung mit den angefragten Berechtigungen und einer Anleitung, was das bedeutet (geplant).
  - Die Zustimmung gilt pro Mod-id, Version und SHA-256 des Zips. Eine neue Version mit anderen Berechtigungen fragt erneut.
  - Ihre Berechtigungen sind deklariert, nicht durchgesetzt. Daher die Warnung.

**Quellcode ist der Standard.** Der Host baut das Crate jedes Moduls mit `rustc` und cached das Ergebnis pro Modul und Ziel. Ein Mod kann zusätzlich **vorgebaute** Module mitliefern: `modules/<seite>/<name>.wasm`, und für native `native/<triple>/<seite>/<lib>` für jedes Ziel, das das Manifest angibt. Eine passende vorgebaute Datei wird zuerst genommen, sonst wird der Quellcode gebaut. Vorgebaute Bibliotheken helfen Spielern ohne `rustc` und iOS, das gar kein `rustc` erlaubt (sonst könnte es nur ein Mac-Build-Server bedienen). Ein reiner Binär-Mod mit nativen Modulen muss das angeben (`source = false`).

## Berechtigungen

| Berechtigung | Erlaubt |
| --- | --- |
| `network.dns`, `network.tcp[.connect/.bind]`, `network.udp[.connect/.bind/.outgoingdatagram]`, `network.loopback`, `network.outbound` | Netzzugriff |
| `http.outbound` | HTTP-Anfragen |
| `fs.read.data`, `fs.write.data` | Lesen und Schreiben im Datenordner des Mods, `config/<id>/` im Spiel- oder Serverordner |
| `sys.env`, `sys.env.<NAME>` | alle Umgebungsvariablen oder eine |
| `sys.info`, `sys.info.cpu`, `sys.info.ram`, `sys.info.os` | Systeminformationen |
| `server.remote` | Ein Client-Mod bleibt auf Servern aktiv, die nicht dem Spieler gehören, und darf ihnen seine Payloads senden |
| `client.inventory` | Ein Client-Modul füllt Crafting-Raster (`PlaceRecipe`) und setzt Creative-Slots |
| `client.command` | Ein Client-Modul sendet Befehle für den Spieler |

Die Namen für Netz, HTTP, Dateien und System sind Pumpkins Plugin-Berechtigungen. WASM-Module werden an sie gebunden; native deklarieren sie nur.

## `melon-mod.toml`

```toml
[mod]
id = "hello"                    # 1-64 aus a-z 0-9 _ -; zugleich der Namespace
version = "0.1.0"               # semver
name = "Hello Melon"
description = "Ein Block, ein Client-Panel und schnelle Maschinen."
authors = ["Jemand"]
license = "MIT"
icon = "icon.png"               # ein PNG im Zip
side = "both"                   # client | server | both
client = "required"             # both-Mods: "optional" lässt Clients ohne den Mod rein
api = 2                         # die Host-API, für die der Mod geschrieben ist
source = "https://github.com/jemand/hello"   # Git-Link, für Open-Source-Mods
permissions = ["fs.write.data"]

[provides]
assets = true                   # assets/
datapack = true                 # data/
config = true                   # config.toml, siehe docs/config.md

[provides.modules]              # die Module des Bundles: modules/<seite>/<name>/
client = ["hud"]
server = ["logic", "machines"]

[provides.native]               # ohne diese Tabelle: jedes Modul ist WASM
modules = ["server/machines"]   # die Module, die als native Bibliothek laufen
source = true                   # Standard: ihre Crates werden mit rustc gebaut
prebuilt = ["linux-x64", "windows-x64"]   # mitgelieferte Ziele in native/<triple>/<seite>/

[dependencies]
other = ">=1.2, <2"
extra = { version = "^0.3", optional = true }

[incompatible]
bad = "*"

[origin]
ai = "assisted"                 # none | assisted | generated
kind = "original"               # original | port | cleanroom
original = "https://…"          # Pflicht bei port und cleanroom: der Mod, auf dem er beruht
```

Regeln, die der Host prüft:

- Unbekannte Felder sind Fehler; Tippfehler fallen so auf.
- `api` muss eine sein, die der Host anbietet (1 oder 2). Sie legt auch das älteste `rustc` fest, das den Quellcode des Mods baut: rustc 1.100.1 oder neuer. Module brauchen API 2; ein Mod mit API 1 und `[provides.wasm]` wird mit einem Verweis hierher abgelehnt (Crates nach `modules/<seite>/<name>/` verschieben und unter `[provides.modules]` aufführen).
- Module nur auf einer Seite, auf der der Mod läuft. `[provides.native] modules` nennt Module aus `[provides.modules]` als `<seite>/<name>`. `source = false` braucht mindestens ein vorgebautes Ziel. Vorgebaute Ziele sind `linux-x64`, `linux-arm64`, `windows-x64`, `macos-arm64`, `macos-x64` oder deren volle Triples.
- `[origin]` ist Pflicht. Ports und Cleanroom-Umsetzungen verlinken das Original.
- Das alte flache Format (`id = …` ganz oben) wird mit einem Verweis hierher abgelehnt.
- `client = "optional"` nur bei `side = "both"`. Ein Mod, der Blöcke oder Items hinzufügt, ist auf dem Client trotzdem Pflicht.

## Abhängigkeiten

Versionen sind Semver-Bereiche (`"^1.2"`, `">=1.2, <2"`, `"*"`). Vor dem Start werden die aktiven Mods gegeneinander geprüft:

- jede nötige Abhängigkeit ist da und aktiv, in passender Version,
- sie läuft auf jeder Seite, auf der der Mod sie braucht,
- kein Mod trifft auf einen, den er als inkompatibel angibt,
- keine id ist doppelt installiert.

**Ist etwas nicht erfüllt, startet das Spiel nicht.** Der Server (eigenständig oder in Melon integriert) verweigert den Start und nennt den Grund; Melon zeigt ihn, wenn sich die Welt nicht öffnen lässt. Der Launcher prüft zusätzlich vor dem Start und nennt jedes Problem in einem Pop-up. Optionale Abhängigkeiten müssen nur dann zur Version passen, wenn sie da sind.

## Auf einen Server joinen

Beim Login fragt ein Server mit Mods den Client, welche Mods und [Kanäle](docs/channels.md) er hat (`melon:mods`). Versionen passen nach Cargos Regel (`^`): Die 1.2.3 des Servers nimmt 1.2.3 bis unter 2.0.0.

| | Fehlt beim Client | Version passt nicht |
| --- | --- | --- |
| Mod auf beiden Seiten (oder mit Blöcken/Items) | kommt nicht rein | kommt nicht rein |
| Mod mit `client = "optional"` | kommt rein, still | kommt rein, Fehler im Chat, seine Kanäle aus |
| Optionaler Kanal | kommt rein, Kanal aus | kommt rein, Fehler im Chat, Kanal aus |
| Pflichtkanal | kommt nicht rein | kommt rein, Fehler im Chat, Kanal aus |

Ein Vanilla-Client kommt rein, wenn nichts Pflicht ist; sonst heißt es, er solle mit Melon und diesen Mods joinen.

Nach dem Login meldet Melon seine Mods zusätzlich auf Vanilla-Art, im `minecraft:mod_list` von 26.4: sich selbst als `melon:melon`, jeden Mod als `melon:<id>` mit `melon:version`, `melon:side`, `melon:client` und `melon:adds_ids` (`proto::mod_list`). Das entscheidet nichts; der Server hält es für seine Berichte fest (Vanillas `ClientDebugInfo`, `brand(N mods)`), wie bei jedem Client.

## Mod-Portal (geplant)

Ein offizielles Web-Portal, eingebaut in den Launcher, bietet verifizierte Mods an. Downloads sind signiert (minisign, wie die anderen Kataloge des Launchers). Richtlinien für Uploads:

- **KI:** angeben, ob KI beteiligt war (`[origin] ai`).
- **Herkunft:** angeben, ob der Mod ein Original, ein Port oder eine Cleanroom-Umsetzung eines bestehenden Mods ist (`[origin] kind`). Ports von Java-Mods verlinken das Original.
- **Geld:** Ports und Cleanroom-Umsetzungen, also nicht das Original, dürfen nicht für sich selbst um Spenden bitten und keine Bezahl-Mods sein.
- **Tags** setzt der Autor oder ein Administrator.
- **Prüfung:** Der erste Upload eines Mods wird geprüft, bevor er gelistet wird. Spätere Uploads gehen sofort online, markiert als *unverifiziert*, bis sie geprüft sind.
- **Quellcode:** Open-Source-Mods können ihren Git-Link angeben (`[mod] source`).

## Stand

| Teil | Heute | Geplant |
| --- | --- | --- |
| Manifest-Schema, Prüfung | ✅ | |
| Abhängigkeitsprüfung, Start bricht bei Problemen ab | ✅ Server, integrierter Server, Launcher-Pop-up vor dem Start | |
| Datapack-Stufe | JSON-Blöcke, Items (Waffen, zweihändig) und Kreativ-Tabs | `data/` als Datapack `mod/<id>`, mehr Daten-Schnittstellen |
| Assets | ✅ Resource-Pack des Mods | |
| Config | Schema, Werte-Datei, Config-Screen in Melon und im Launcher, Werte für Datendateien und Module | |
| Mods-Screen | Melon: Liste, Details, Config (Titel- und Pausemenü); Launcher: Mod-Seite mit Details und Config | |
| Module | [Modul-API](docs/api/README.md) (Client und Server 0.3) auf WASI 0.3; Client-Module in Melon mit Zeit- und Speichergrenzen; Server-Module in Pumpkins Mod-Host, mit der Plugin-API, wenn sie sie einschalten | weitere Schnittstellen, wie Mods sie brauchen |
| Native Module | dieselbe WIT-API wie WASM über pumpkin-native-wit, Bau mit `rustc` und Cache pro Modul, vorgebaut pro Ziel | Warnung und Zustimmung mit Berechtigungen, Anleitung |
| Berechtigungen | deklariert und geprüft | durchgesetzt für WASM, angezeigt für Native |
| Mod-Portal | | verifizierte Mods, Signatur, Richtlinien oben |
| Andere Archivformate | | nach Zip |

## Nutzung

```rust
use pumpkin_mod::{PrepareOpts, Side, activate, prepare};

let opts = PrepareOpts { side: Side::Server, ..PrepareOpts::for_game_dir(game_dir) };
let report = prepare(&opts, |event| println!("{}: {}", event.id, event.message))?;
activate(&report.mods);
// report.mods[..].modules: Seite, Art (WASM oder nativ) und Datei jedes Moduls, für die Laufzeit des Hosts.
```

`activate` registriert die Daten der Mods (Blöcke, Items); die Modul-Laufzeit des Hosts lädt die Module. `modules_of` findet die vorbereiteten Module eines entpackten Mods wieder, für einen Host, der sie getrennt von `prepare` lädt. `activate` und `register_data` gehören zum Standard-Feature `host`, das `pumpkin-data` mitbringt. Ein Werkzeug, das Mods nur liest wie der Launcher (Manifeste, Config, Abhängigkeitsprüfung), schaltet es mit `default-features = false` ab.

Das [Tool `pumpkin-mod`](docs/tool.md) legt Mods an, prüft und packt sie (`pumpkin-mod new`, `pumpkin-mod pack`). Der [Beispiel-Mod](https://github.com/zinedinp/pumpkin-melon-mod-example) zeigt einen fertigen.

## Lizenz

GPL-3.0
