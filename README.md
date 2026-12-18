# KI-ePlanung

[Kloxy Studio](docs/reference/studio.md) brings schematics, PLC software, web HMI and commissioning into one
AI-assisted building automation project. See the [current architecture](docs/reference/architecture.md).

## Current priority

Finish the schematic editor. Start with the [work packages and joint acceptance test](docs/reference/schematic-integration.md)
and check [the current stages](docs/STATUS.md). Kloxy schematics (`.kxs`) work alone or as part of a Kloxy
project (`.kxp`). EWF is the MacSchema compatibility format. Removing the remaining EWF prerequisites for
native creation is part of the [native workflow](docs/plans/native-schematics.md).

```
Requirements and evidence → typed engineering operations → plant and schematic model
                         → generated proposal → independent checks → engineer review
                         → Kloxy schematic (.kxs) → optional EWF exchange
```

## Struktur

| Pfad | Inhalt |
|---|---|
| `docs/` | Pläne, Entscheide, Anleitungen und Referenz (`docs/README.md`), u. a. `docs/reference/ewf-format.md` |
| `kloxy/` | Rust-Crates (`crates/`), Desktop-App (`desktop/`), Werkzeuge (`xtask/`), siehe dortige README |
| `vendor/ewf/downloads/` | Original-Downloads von macschema.ch (Version 7.1, Data, Package) |
| `vendor/ewf/referenz/MacSchema_Data/` | Symbolbibliotheken, Artikelstamm, Artikeldaten, Formulare |
| `vendor/ewf/referenz/MacSchema_Package/` | Installationspaket mit Beispielschema (`…/01_Schemas/01_Elektrotechnik/Schema_A3.ewf`) und Makros |

## Compatibility follow-up

- Extend coverage with anonymised real projects and check saved copies in MacSchema on a Mac.
- Clarify permissions, documentation and format stability with Straumann Software.
