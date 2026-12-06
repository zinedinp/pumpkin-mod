> **In Entwicklung: frühe Alpha.** Mod-Format, Manifest und Host-API ändern sich ohne Ankündigung. Noch nichts darauf bauen, das bestehen bleiben muss.

# pumpkin-mod

Zip-Mods für [Melon](https://github.com/zinedinp/Melon-Client) und seinen Pumpkin-Server: das Manifest `melon-mod.toml`, die Prüfung der Abhängigkeiten, das Bauen von nativem Quellcode mit `rustc` bzw. die Wahl vorgebauter Bibliotheken, und die C-ABI, über die native Mods geladen werden.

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
├── wasm/
│   ├── client/<name>.wasm  Client-Module des Bundles (oder <name>/ als Crate zum Bauen)
│   └── server/<name>.wasm  Server-Module des Bundles
├── src/                    nativer Quellcode: ein cdylib-Crate (Cargo.toml, src/lib.rs)
└── native/<triple>/        vorgebaute native Bibliotheken, ein Ordner pro Ziel
```

Jeder Teil ist optional, aber das Manifest muss angeben, was da ist. Stimmen Inhalt und Manifest nicht überein, lehnt der Host das Zip ab.

## Stufen

### Datapack

`data/` wird zum Datapack `mod/<id>` (geplant; heute liest der Host daraus seine eigenen Schnittstellen). Wo Vanillas Datapacks aufhören, bietet der Host eigene Daten-Schnittstellen. Heute sind das Blöcke (`data/<ns>/blocks/*.json`), Items (`data/<ns>/items/*.json`) und Kreativ-Tabs (`data/<ns>/creative_tab.json`). Die [Docs](docs/README.md) zeigen jede davon. Neue Schnittstellen kommen in den Host, wenn Mods sie brauchen.

### WASM

Client- und Server-Code, geschrieben wie Plugins, aber **kein eigenständiges Plugin**. WASM-Module sind Teil des Mod-Bundles:

- eine Seite kann mehrere Module haben,
- sie teilen id, Version, Berechtigungen und Daten mit den Assets und dem Datapack des Mods,
- sie laden, aktualisieren und schalten sich zusammen mit dem Mod ab.

Module sind WebAssembly-Komponenten auf WASI 0.3 mit Grenzen für Zeit (Epochs) und Speicher. Der Host setzt die Berechtigungen des Mods über WASI durch: Ein Modul erreicht nur, was das Manifest verlangt und der Spieler erlaubt hat. Die [Modul-API](docs/api/README.md) listet, was Client- und Server-Module aufrufen können.

### Native

Client- und Server-Code als native Bibliothek, geladen über eine C-ABI. Er läuft mit allen Rechten des Spiels und ist deshalb **gefährlich**:

- Bevor ein nativer Mod zum ersten Mal lädt, sieht der Spieler eine Warnung mit den angefragten Berechtigungen und einer Anleitung, was das bedeutet.
- Die Zustimmung gilt pro Mod-id, Version und SHA-256 des Zips. Eine neue Version mit anderen Berechtigungen fragt erneut.
- Seine Berechtigungen sind deklariert, nicht durchgesetzt. Daher die Warnung.

**Quellcode ist der Standard.** Der Launcher baut `src/` mit `rustc` und cached das Ergebnis pro Ziel. Ein Mod kann zusätzlich **vorgebaute Ziele** in `native/<triple>/` mitliefern und im Manifest angeben. Eine passende vorgebaute Bibliothek wird zuerst genommen, sonst wird der Quellcode gebaut. Vorgebaute Bibliotheken helfen Spielern ohne `rustc` und iOS, das gar kein `rustc` erlaubt (sonst könnte es nur ein Mac-Build-Server bedienen). Ein reiner Binär-Mod muss das angeben (`source = false`).

## Berechtigungen

| Berechtigung | Erlaubt |
| --- | --- |
| `network.dns`, `network.tcp[.connect/.bind]`, `network.udp[.connect/.bind/.outgoingdatagram]`, `network.loopback`, `network.outbound` | Netzzugriff |
| `http.outbound` | HTTP-Anfragen |
| `fs.read.data`, `fs.write.data` | Lesen und Schreiben im Datenordner des Mods |
| `sys.env`, `sys.env.<NAME>` | alle Umgebungsvariablen oder eine |
| `sys.info`, `sys.info.cpu`, `sys.info.ram`, `sys.info.os` | Systeminformationen |
| `server.remote` | Ein Client-Mod bleibt auf Servern aktiv, die nicht dem Spieler gehören, und darf ihnen seine Payloads senden |
| `client.inventory` | Ein Client-Modul füllt Crafting-Raster (`PlaceRecipe`) und setzt Creative-Slots |
| `client.command` | Ein Client-Modul sendet Befehle für den Spieler |

Die Namen für Netz, HTTP, Dateien und System sind Pumpkins Plugin-Berechtigungen. WASM wird an sie gebunden; nativer Code deklariert sie nur.

## `melon-mod.toml`

```toml
[mod]
id = "hello"                    # 1-64 aus a-z 0-9 _ -; zugleich der Namespace
version = "0.1.0"               # semver
name = "Hello Melon"
description = "Ein Block und ein natives Hallo."
authors = ["Jemand"]
license = "MIT"
icon = "icon.png"               # ein PNG im Zip
side = "both"                   # client | server | both
api = 1                         # die Host-API, für die der Mod geschrieben ist
source = "https://github.com/jemand/hello"   # Git-Link, für Open-Source-Mods
permissions = ["fs.write.data"]

[provides]
assets = true                   # assets/
datapack = true                 # data/
config = true                   # config.toml, siehe docs/config.md

[provides.wasm]                 # die Module des Bundles: wasm/<seite>/<name>.wasm
client = ["hud"]
server = ["logic", "worldgen"]

[provides.native]               # ohne diese Tabelle: kein nativer Code
source = true                   # Standard: src/ wird mit rustc gebaut
prebuilt = ["linux-x64", "windows-x64"]   # mitgelieferte Ziele in native/<triple>/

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
- `api` muss eine sein, die der Host anbietet. Sie legt auch das älteste `rustc` fest, das den nativen Quellcode baut: API 1 braucht rustc 1.100.1 oder neuer.
- WASM-Module nur auf einer Seite, auf der der Mod läuft. `source = false` braucht mindestens ein vorgebautes Ziel. Vorgebaute Ziele sind `linux-x64`, `linux-arm64`, `windows-x64`, `macos-arm64`, `macos-x64` oder deren volle Triples.
- `[origin]` ist Pflicht. Ports und Cleanroom-Umsetzungen verlinken das Original.
- Das alte flache Format (`id = …` ganz oben) wird mit einem Verweis hierher abgelehnt.

## Abhängigkeiten

Versionen sind Semver-Bereiche (`"^1.2"`, `">=1.2, <2"`, `"*"`). Vor dem Start werden die aktiven Mods gegeneinander geprüft:

- jede nötige Abhängigkeit ist da und aktiv, in passender Version,
- sie läuft auf jeder Seite, auf der der Mod sie braucht,
- kein Mod trifft auf einen, den er als inkompatibel angibt,
- keine id ist doppelt installiert.

**Ist etwas nicht erfüllt, startet das Spiel nicht.** Der Server (eigenständig oder in Melon integriert) verweigert den Start und nennt den Grund; Melon zeigt ihn, wenn sich die Welt nicht öffnen lässt. Der Launcher prüft zusätzlich vor dem Start und nennt jedes Problem in einem Pop-up. Optionale Abhängigkeiten müssen nur dann zur Version passen, wenn sie da sind.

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
| Config | Schema, Werte-Datei, Config-Screen in Melon und im Launcher, Werte für Datendateien, nativen Code und WASM | |
| Mods-Screen | Melon: Liste, Details, Config (Titel- und Pausemenü); Launcher: Mod-Seite mit Details und Config | |
| WASM-Stufe | [Modul-API 0.2](docs/api/README.md) auf WASI 0.3; Client-Module in Melon mit Zeit- und Speichergrenzen; Server-Module als Pumpkin-Plugins plus die eigenen Schnittstellen des Mods | weitere Schnittstellen, wie Mods sie brauchen |
| Native Stufe | C-ABI, Bau mit `rustc` und Cache, vorgebaut pro Ziel | Warnung und Zustimmung mit Berechtigungen, Anleitung |
| Berechtigungen | deklariert und geprüft | durchgesetzt für WASM, angezeigt für Native |
| Mod-Portal | | verifizierte Mods, Signatur, Richtlinien oben |
| Andere Archivformate | | nach Zip |

## Nutzung

```rust
use pumpkin_mod::{PrepareOpts, Side, activate, prepare};

let opts = PrepareOpts { side: Side::Server, ..PrepareOpts::for_game_dir(game_dir) };
let report = prepare(&opts, |event| println!("{}: {}", event.id, event.message))?;
activate(&report.mods);
```

`activate` und `register_data` gehören zum Standard-Feature `host`, das `pumpkin-data` mitbringt. Ein Werkzeug, das Mods nur liest wie der Launcher (Manifeste, Config, Abhängigkeitsprüfung), schaltet es mit `default-features = false` ab.

Das [Tool `pumpkin-mod`](docs/tool.md) legt Mods an, prüft und packt sie (`pumpkin-mod new`, `pumpkin-mod pack`). Der [Beispiel-Mod](https://github.com/zinedinp/pumpkin-melon-mod-example) zeigt einen fertigen.

## Lizenz

GPL-3.0
