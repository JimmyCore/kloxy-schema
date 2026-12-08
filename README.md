# KI-ePlanung

Internes Projekt: Elektroschemata (Schaltschrank) und SPS-Software sollen agentisch erstellt werden, nicht mehr von Hand.

## Ziel-Pipeline

```
Lastenheft → Anforderungs-Agent → Anlagenmodell (eigene Wahrheit)
           → Auslegung (feste Regeln) → Generator → EWF-Projekt (.ewf)
           → SPS-Agent → SPS-Code
           → Prüf-Agent (Schema ↔ Modell ↔ Code) → Freigabe durch Ingenieur
```

## Struktur

| Pfad | Inhalt |
|---|---|
| `docs/` | Pläne, Entscheide, Anleitungen und Referenz (`docs/README.md`), u. a. `docs/reference/ewf-format.md` |
| `kloxy-rs/` | Rust: verlustfreier Reader/Writer (`msformat`) + lokaler Schema-Editor (`msedit`), siehe dortige README |
| `vendor/ewf/downloads/` | Original-Downloads von macschema.ch (Version 7.1, Data, Package) |
| `vendor/ewf/referenz/MacSchema_Data/` | Symbolbibliotheken, Artikelstamm, Artikeldaten, Formulare |
| `vendor/ewf/referenz/MacSchema_Package/` | Installationspaket mit Beispielschema (`…/01_Schemas/01_Elektrotechnik/Schema_A3.ewf`) und Makros |

## Nächste Schritte

1. Parser: bestehende `.ewf`-Projekte einlesen (Geräte, BMK, Klemmen, I/O)
2. Echte, anonymisierte Projekte als Testdaten ergänzen
3. Schreib-Test auf dem Mac (siehe offene Fragen in `docs/`)
4. Straumann Software anfragen (Erlaubnis, Doku, Formatstabilität)
5. SPS-Plattform festlegen (TIA / CODESYS / TwinCAT)
