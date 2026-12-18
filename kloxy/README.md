# kloxy.ai (Rust + Tauri)

Local Windows schematic editor with a native Kloxy model. A `.kxs` folder holds a schematic and a `.kxp` file
groups schematics in a project. The compatibility adapter handles MacSchema files. Editing works offline.
Cloud AI providers need an internet connection. See the [schematic work packages](../docs/reference/schematic-integration.md)
for the remaining dependencies on EWF templates and forms.

```
crates/kxproject   Project model and solution file (.kxp)
crates/kxkxp       Native schematic store (.kxs)
crates/kxadapter   Foreign format conversion and synchronisation
crates/kxewf       MacSchema file support
crates/kxsdk   Anwendungslogik ohne Oberfläche (Pläne, Anlagenmodell, Typicals, Prüfungen)
crates/kxai        KI-Transport (mehrere Anbieter, Schlüsselbund, Streaming, Sprache)
crates/kxcatalog   Firmenkatalog
crates/kxcore      Kern: Dokument, Rückgängig, Werkzeuge als Automaten, Befehle, KI-Agenten (ohne Oberfläche)
desktop/           Oberfläche: Tauri 2 (src-tauri = Hülle `kxdesk`) + Vite/React/TypeScript (src)
```

Das frühere egui-Programm (`msedit`) ist abgelöst und liegt unverändert in `../archiv/msedit-2026-11-26/`.
Aufbau und Entscheide: `../docs/reference/architecture.md` und `../docs/decisions/`.

## Bauen und starten

```powershell
cd desktop
npm install
npm run build                                   # Oberfläche
cd ..
cargo build --release -p kxdesk --features tauri/custom-protocol
target\release\kloxy.exe "C:\…\Schema.kxs"     # Open a native schematic or start without an argument

cd desktop; npx tauri build --bundles msi       # Installer: target\release\bundle\msi\kloxy.ai_<Version>_x64_en-US.msi (unsigniert)
cargo test --workspace                          # Kern- und Formattests
```

Ohne `--features tauri/custom-protocol` lädt die exe die Entwicklungsseite (localhost:1420).

## Bedienung (Kurzform, vollständig mit F1)

| Aktion | So geht's |
|---|---|
| Befehle, Blätter, Geräte suchen | `Strg+K` |
| Tastenübersicht / Einstellungen | `F1` / `Strg+,` |
| Zoom / Verschieben | Mausrad / mittlere Maustaste oder Leertaste + Ziehen |
| Leitung, Punkt, Text, Symbol | Menüband „Start“ oder Befehlszeile (AutoCAD-ähnlich, Enter wiederholt, Esc bricht ab) |
| Auswählen / Verschieben / Löschen | Klick, Rahmen ziehen; Ziehen; `Entf`; Pfeiltasten schieben |
| Rückgängig / Speichern | `Strg+Z` / `Strg+Y` / `Strg+S`, Speichern unter `Strg+Umschalt+S` |
| Sperren | `Strg+Umschalt+L` (gesperrte Objekte sind im Bild gekennzeichnet) |
| KI-Spalte | immer rechts sichtbar; Agenten unter „KI“, Zugang und Schlüssel unter Datei > KI-Zugang |

The workspace areas are Prinzip, Elektro and SPS-E/A. The project file owns project-wide plants and data
points. A schematic can also work on its own. For linked EWF files, keep the accompanying Kloxy data with
the drawing. EWF alone cannot preserve all engineering information.

### KI-Arbeitsplatz

Agenten arbeiten über Anbieter mit eigenem Schlüssel (Windows-Schlüsselbund, nie in Dateien). Beim Arbeiten gehen
Blattinhalte (Symbole, Kennzeichen, Texte, Koordinaten) an den gewählten Anbieter. Alles ist ein **Vorschlag**: Änderungen
erscheinen grün im Blatt, **Übernehmen** ist ein Rückgängig-Schritt und nur möglich, wenn die Konsistenzprüfung keine
neuen Befunde meldet; **Verwerfen** stellt den Stand exakt wieder her.

## Kompatibilität

Was sichergestellt und getestet ist (`cargo test --workspace`):

* **Unveränderte Dateien bleiben byte-identisch** (Korpus-Tests über die EWF-Referenzdateien in `../vendor/ewf/referenz`).
* **Stil-Attribute** (`lsize`, `tsize`, `rotate` …) gelten in EWF für alle Folgeobjekte; der Writer setzt fehlende
  Attribute neu, damit jedes Objekt gleich aussieht.
* **Projektdatenbank `main.ewm`** wird mitgeführt (Symbole, Kennzeichen, Klemmen, Typen, Umnummerierung).
* **Sicherungskopie:** Vor dem ersten Speichern pro Sitzung wird das ganze Projekt kopiert
  (`Name.ewf.backup-JJJJMMTT-hhmmss` neben dem Projekt). Geschrieben wird atomar über eine temporäre Datei.

Offen bzw. nicht geprüft:

* **Nicht in EWF selbst geprüft** (kein Mac). Bitte zuerst eine *Kopie* eines Projekts bearbeiten und in EWF öffnen.
* Querverweise, Inhaltsverzeichnis, Klemmen- und Kabelpläne werden nicht von EWF-Logik neu berechnet, sondern
  von den eigenen Listen des Programms.
* Die eingebettete PDF-Vorschau einer geänderten Seite bleibt die alte (nur QuickLook/Finder).
* Binärformate werden nicht unterstützt: Artikelstamm `.ewa`, Makros `.ewc`, alte `eDocv001`-Dateien.
* Schriften: Statt Helvetica wird Arial verwendet; Textbreiten weichen leicht ab.
* Der Installer ist unsigniert (Windows zeigt eine SmartScreen-Warnung) und nur auf dem Entwicklungsrechner geprüft.

### Testplan auf dem Mac

1. Kopie eines echten Projekts öffnen, einen BMK-Text ändern, speichern → in EWF öffnen.
2. Symbol platzieren (z. B. Motor + Klemmen), Leitung ziehen, speichern → öffnen, Klemmenplan neu aufbauen.
3. Ein Gerät löschen, speichern → öffnen, Stückliste/Klemmenplan prüfen.
4. Neues Blatt aus Formular → öffnen.
5. In EWF speichern und die Datei wieder im Programm öffnen.

## Entwicklerwerkzeuge

```powershell
cargo run --release -p kxewf --example inspect -- "…\Schema.ewf"    # Konsistenzprüfung Projekt
cargo run --release -p kxewf --example render  -- "…\0011.ewd" out "…\main.ewm"  # SVG+PNG
cargo run --release -p kxewf --example rewrite -- "…\0011.ewd"     # Round-Trip-Prüfung
```

Prüfstand für die Oberfläche (Entwickler): `kloxy.exe <Projekt> --top --page N` mit WebView2-Debugport 9222, Skripte
steuern über `window.__sg`.
