# Demo-Aufnahmen für die Webseite

Fünf Szenen für den Demo-Abschnitt und eine für den Abschnitt Arbeitsweise nach dem Drehbuch `drehbuch.md`
(«Klicken statt zeichnen»), alle im eigenen Beispielprojekt
«Mehrzweckhalle Nord». Echte Abläufe im Programm (1280 × 800, doppelte Auflösung), Bild für Bild aufgenommen und zu einem
Produktvideo gesetzt:

- Das Programm füllt das Bild. Rahmen, Ecken und Schatten macht die Webseite.
- Die Kamera fährt weich hinein und heraus.
- Der Cursor zeigt eine Klick-Welle. Beim Setzen und Zeichnen ist er aus, dann zeigt das Programm Vorschau und Fadenkreuz.
- Wartezeiten laufen im Zeitraffer.

## Beispielprojekt

`projekt/stand-0` bis `stand-3` sind die Zwischenstände (Schema `.ewf` mit Begleitdatei `.schemagpt.json`):

| Stand | Inhalt |
|---|---|
| 0 | leer, eigenes Formular, Einspeisung und SPS-Station aus den Firmenvorlagen, Kennzeichen nach Pfad |
| 1 | + Lüftungsgerät mit WRG im Prinzipschema (Blatt 100) |
| 2 | + drei Motorabgänge auf Blatt 102 |
| 3 | + zwei Temperaturfühler auf Blatt 104 |

Jeder Stand trägt seine Versionen mit (Ordner `<Name>.schemagpt/versionen`, Reiter «Versionen» im Programm): Formular,
Lüftungsgerät, Motorabgänge, ein Zweig «Variante Elektro-Nachheizung», Temperaturfühler.

Das eigene Formular `projekt/kloxy.ai A3 Band 1-8.ewp` erzeugt `cargo run -p kxcore --example formtausch -- <ausgabe.ewp> [<Schema.ewf>]`
(mit Schema: setzt es auf allen Blättern ein).

## Ablauf

Benötigt werden Node 24, Chrome und ffmpeg aus `imageio-ffmpeg`.

1. **Programm:** Es muss als Release gebaut sein, und `instanz.mjs` muss auf die Datei zeigen (`EXE`). Die Skripte starten
   eine eigene Testinstanz mit eigenen Profilen (APPDATA, WebView2) und DevTools-Port 9233 und beenden nur diese.
   Die Firmenvorlagen gehören in das Test-APPDATA (`SchemaGPT/Firma`).
2. **Zwischenstände:** `node staende.mjs` baut sie neu aus dem leeren Projekt.
3. **Szenen:** `node szene1.mjs s1` bis `node szene9.mjs s9` (`alle.sh` dreht alles ausser Szene 4 neu). Die Szenen 6 bis 9 (Abschnitt «Versionen») teilen Bühne und Kamera aus `baumbuehne.mjs`; 6 und 7 sind echte KI-Aufträge.
   - Szenen 4 und 6 sind echte KI-Aufträge mit Opus 5.5 und kosten etwas.
   - Der Prüfstand braucht einen Firmenstandard (`SchemaGPT/Firma/Standard/standard.json` im Test-APPDATA).
   - Den Windows-Speicherdialog nie fernsteuern.
4. **Video:** `BREIT=0.4 node compose.mjs s1 s1.mp4` erzeugt 1920 × 1200 mit 60 fps. `BREIT` verkleinert die
   Kamerafahrten (0,4: höchstens rund 1,25-fach); Szene 6 läuft ohne, weil sie in einer halben Spalte steht.
   - Kamera-Marken lassen sich danach in `s?/log.json` anpassen und neu zusammensetzen, ohne neu aufzunehmen.
   - Nie zwei Zusammensetzungen gleichzeitig auf denselben Ordner starten.
5. **Webfassung:** `./web.sh s1.mp4 anlage` legt die Webfassung und das Vorschaubild (Schlussbild) in
   `website/src/assets/demo/` ab. Die Namen sind anlage, abgang, kette, ki, strom (Demo) und schritte, verwerfen, zurueckholen, festhalten (Szenen 6 bis 9, Abschnitt «Versionen»).

## Was nie im Bild sein darf

- Das Raster ist in jeder Aufnahme an.
- Kostenzeile der KI und Befunde-Anzeige sind ausgeblendet (`vorbereiten.mjs`).
- Keine fremden Namen.
- Keine überlagerten Texte: Wo das Programm Texte übereinander setzt, wird die Ursache im Programm behoben, nicht im Video versteckt.
- Der Zeiger ruht auf freien Flächen, sonst zeigt das Programm Hinweise zur Leitung darunter.
