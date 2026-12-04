# kloxy.ai (Rust + Tauri)

Lokaler Schema-Editor, der EWF-Dateien direkt liest und schreibt:
`.ewf`-Projekte (EWF Pro), `.ewd`-Dokumente (Light/Plan) und `.ewp`-Formulare. Reines Desktop-Programm (Windows,
offline lauffähig), die KI-Anbindung braucht Internet.

```
crates/msformat    Bibliothek: Dateiformat, Zeichnen, Bearbeiten (ohne GUI, getestet)
crates/msproject   Anwendungslogik ohne Oberfläche (Pläne, Anlagenmodell, Typicals, Prüfungen)
crates/msai        KI-Transport (mehrere Anbieter, Schlüsselbund, Streaming, Sprache)
crates/mscatalog   Firmenkatalog
crates/mscore      Kern: Dokument, Rückgängig, Werkzeuge als Automaten, Befehle, KI-Agenten (ohne Oberfläche)
desktop/           Oberfläche: Tauri 2 (src-tauri = Hülle `msdesk`) + Vite/React/TypeScript (src)
```

Das frühere egui-Programm (`msedit`) ist abgelöst und liegt unverändert in `../archiv/msedit-2026-11-26/`.
Aufbau und Entscheide: `ARCHITEKTUR.md` und `../docs/tauri-umbau-plan.md`.

## Bauen und starten

```powershell
cd desktop
npm install
npm run build                                   # Oberfläche
cd ..
cargo build --release -p msdesk --features tauri/custom-protocol
target\release\msdesk.exe "C:\…\Schema.ewf"     # Projekt direkt öffnen (ohne Argument: leer starten)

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

Arbeitsbereiche (links oben): Prinzip, Elektro, SPS-E/A. Die Daten der Anlage (Aggregate, Rohre, Datenpunkte) liegen
neben dem Projekt in `<Name>.schemagpt.json` und `<Name>.schemagpt/`, nie in der `.ewf`.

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
cargo run --release -p msformat --example inspect -- "…\Schema.ewf"    # Konsistenzprüfung Projekt
cargo run --release -p msformat --example render  -- "…\0011.ewd" out "…\main.ewm"  # SVG+PNG
cargo run --release -p msformat --example rewrite -- "…\0011.ewd"     # Round-Trip-Prüfung
```

Prüfstand für die Oberfläche (Entwickler): `msdesk.exe <Projekt> --top --page N` mit WebView2-Debugport 9222, Skripte
steuern über `window.__sg` (siehe `../docs/tauri-umbau-plan.md`).
