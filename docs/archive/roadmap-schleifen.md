---
status: archived
summary: Early feature roadmap in loops 0-15 towards EWF Pro parity, with review log; done.
---

# Roadmap: Funktionsumfang wie EWF Pro

Quelle der Funktionsliste: `Handbuch.pdf`, das im EWF-Programmpaket liegt (Kapitel 2 Menüs, 5 Zeichnen, 6–7 Schema und Fenster).
Leitregel für jede Funktion: **Was der Editor schreibt, muss EWF öffnen und normal weiterbearbeiten können.**
Deshalb wird pro Funktion zuerst im Korpus nachgesehen, wie EWF dieselbe Sache speichert.

Ablauf einer Schleife: Format im Korpus prüfen → umsetzen → Tests (Round-Trip und Konsistenz) → Review → Status hier eintragen.

Legende: ✅ fertig · 🟡 teilweise · ⬜ offen · 🔒 braucht Reverse Engineering (Binärformat)

## Schleife 0 – Basis (erledigt)

| Funktion | Status |
|---|---|
| Lesen/Schreiben ewm/ewd/ewp/ews, byte-identischer Round-Trip | ✅ |
| Darstellung (Linien, Flächen, Texte, Symbole, Logos, Felder) | ✅ |
| Symbol platzieren, Leitung, Punkt, Text, verschieben, löschen, Undo | ✅ |
| BMK/Typ/Anschluss bearbeiten, Ken/Kle/Typ in main.ewm | ✅ |
| Neues Blatt aus Formular, neues Projekt aus Vorlage, SVG-Export | ✅ |

## Schleife 1 – Bearbeiten & Zeichnen

| Funktion | Status |
|---|---|
| Ausschneiden / Kopieren / Einsetzen / Einsetzen an gleicher Position / Duplizieren (auch projektübergreifend) | ✅ |
| Alles auswählen / Auswahl aufheben | ✅ |
| Rotieren/Spiegeln freier Grafik (Linien, Formen, Texte) | ✅ |
| Rotieren/Spiegeln von Geräten | 🟡 Referenzdatei R1 nötig |
| Ganz nach vorne/hinten | ✅ |
| Am Raster ausrichten | ✅ |
| Werkzeuge Rechteck, Rundeck, Oval, Bogen, Vieleck, Pfeillinie | ✅ |
| Schützen / Schutz aufheben (nur belegte `_lck`-Arten) | ✅ |
| Suchen & Ersetzen (alle Blätter, BMK wird neu zugeordnet) | ✅ |
| Blattnavigation, Zoomstufen | ✅ |
| Datum einfügen (Datumsformat des Blatts) | ✅ |

## Schleife 2 – Blätter

| Funktion | Status |
|---|---|
| Blatt entfernen (Geräte + Verweise darauf werden gelöscht) | ✅ |
| Blatt verschieben (Datei, Lage, Querverweise, Felder) | ✅ (Bestätigung durch R2 offen) |
| Blatt einsetzen aus anderem Schema/Vorlage (Geräte werden registriert) | ✅ |
| Als Vorlage sichern (.ewd) | ✅ |
| Felder aktualisieren (Pge_num/lst/nxt/prv/tit/anl/ort/idx/cre, Pro_0..2) | ✅ |
| Schemablatt-Einstellungen (Titel, Anlage, Ort, Index) | ✅ |
| Pfadeinteilung | ⬜ |

## Schleife 3 – Kennzeichnung

| Funktion | Status |
|---|---|
| Kennzeichnungsformat (bmk: Vorzeichen, Grossbuchstaben) + Anzeigeregel =Anlage/+Ort | ✅ |
| -Kennzeichnung nummerieren (Blatt → Pfad → oben/unten) | ✅ |
| =Anlage / +Ort ändern (Blattbereich, Kennzeichen folgen) | ✅ |
| Klemmen nummerieren, Kabel nummerieren (Start, Reserve, nur Nummern) | ✅ |
| Leiternummern, Input/Output-Nummerierung | ⬜ Referenzdatei R8 nötig |
| Typenbezeichnung wählen (Artikeldaten .txt, Filter nach Symbolgruppe) | ✅ |
| Artikelstamm .ewa lesen/schreiben | 🔒 |

## Schleife 4 – Verknüpfungen & Querverweise

| Funktion | Status |
|---|---|
| Kontakte ↔ Spule (Kontaktspiegel `que`-Blöcke, sQue, sLge, Anschlussnummern aus Spulensymbol) | ✅ |
| Hilfskontaktblock / Zusatz automatisch zuweisen (rechts daneben, gleicher Buchstabe) | 🟡 Klemmen ✅, Kontaktblöcke offen |
| Abbruchstellen neu zuweisen (sym/abb/ref, Regel = EWF auf allen 24 Stellen) | ✅ |
| Verbindungen nachziehen / Unterbrechen/Schliessen | ✅ |
| Verbindungen (CONNECT) rechnen | ⬜ |

## Projektfunktionen (kloxy.ai-Projekt)

Das EWF-Schema ist ein Teil des kloxy.ai-Projekts. Projektdaten liegen in `<Name>.kloxy.ai.json` **neben** dem `.ewf`, nie darin.

| Funktion | Status |
|---|---|
| Projektattribute verwalten (frei definierbar, Standard: Projektnummer, -name, Zusatz, Kunde, Bearbeiter, Geprüft, Norm) | ✅ |
| Attribut → Projektkopf `txt/tx1/tx2` (erscheint über `Pro_0..2` auf allen Blättern) | ✅ |
| Attribut → freies Formularfeld (`Feld kind 0`, erkannt per Beschriftung oder Klick ins Blatt), auf allen Blättern mit gleichem Formular | ✅ |
| Automatisch übernehmen beim Speichern (nur wenn Projektdatei existiert) | ✅ |
| Weitere Projektteile (SPS-Code, Dokumente, Lastenheft) | ⬜ |

## Firmenbranding (Firmenprofil)

Das Profil liegt in `kloxy.ai-firma.json` in einem wählbaren Ordner (z. B. Netzlaufwerk, Standard `%APPDATA%\SchemaGPT\Firma`), Makros in `Makros/`.

| Funktion | Status |
|---|---|
| Firmenlogo als Text (Zeilen, Grösse, fett): ersetzt die Logo-Grafik in `main.ewm` → alle Blätter | ✅ |
| Firmentexte mit Ziel (Projektkopf / freies Formularfeld), wie Projektattribute | ✅ |
| Standardformular für neue Blätter | ✅ |
| Firmenmakros: Auswahl als `.ewd` speichern, einsetzen (Geräte werden registriert) | ✅ |
| Automatisch beim Speichern anwenden (optional; danach Projektattribute, diese haben Vorrang) | ✅ |
| Bild-Logo (PNG → eingebettetes PDF wie EWF `image pdf`, `Pict_lck` im Logofeld, Seitenverhältnis + Transparenz; umkehrbar zum Text-Logo) | ✅ |
| Bilder in Anzeige/PDF/SVG (eingebettete `image pdf`-Raster, sonst Platzhalter) | ✅ |
| EWF-Makros `.ewc` lesen | 🔒 R6 |

## Schleife 5 – Listen

| Funktion | Status |
|---|---|
| Darstellung `Obj List` mit Inhalt (Blattverzeichnis, Stückliste, Klemmenplan, Kabelliste; gedrehte Listen) | ✅ |
| Listenzeilen nachführen (Stückliste, Klemmenplan, Kabelliste; Regel = EWF) | ✅ |
| Geräteliste, E/A-Liste als Listenblatt | ⬜ (kein Beispiel im Korpus, R5) |
| Klemmenplan neu aufbauen (KLEMMEN `kab/ext/int` aus Leitungsverfolgung) | ✅ 26/31 wie EWF, Rest = Widersprüche in EWF Daten |
| Kabelliste, Verbindungsliste | ⬜ |
| Listen exportieren (CSV) | ✅ |

## Schleife 6 – Schaltschrank

| Funktion | Status |
|---|---|
| CABINET / Work-Objekte darstellen und bearbeiten | ⬜ |
| Bauteilliste, Schaltschrank neu rechnen | ⬜ |

## Schleife 7 – Import/Export/Druck

| Funktion | Status |
|---|---|
| PDF-Export (alle Blätter / Blatt, Vektor, PDF-Standardschriften) und Drucken über das System-PDF-Programm | ✅ |
| Vorschau beim Speichern erneuern (`PREVIEW pdf` je Blatt + `QuickLook/Preview.pdf`) | ✅ |
| DXF-Export (R12, mm; geprüft mit ezdxf: 0 Fehler) | ✅ |
| DXF-Import, SVG-Import | ⬜ |

## Schleife 8 – Symbole, Makros, Übersetzung

| Funktion | Status |
|---|---|
| Symbol-Editor (.ews erstellen/ändern, Symbolarten, Symboltexte) | ⬜ |
| Makros/Clips .ewc | 🔒 |
| Übersetzen (Texte_xx.txt UTF-16) | ⬜ |
| Vermassung, Layer, Lineale, Objektfang | ⬜ |

## Schleife 9 – Arbeiten im Schema (Verweise, Verbinden, Prüfen, Struktur)

| Funktion | Status |
|---|---|
| Verweis-Sprung: Doppelklick auf Kontaktspiegel, Verweislage, Unterbrechungsstelle; Strg+Klick auf Gerät; J; Alt+←/→ und Maus-Seitentasten zurück/vor; Ziel wird markiert und zentriert | ✅ |
| Verweise in den Eigenschaften (klickbar) | ✅ |
| Tastenkürzel (F1-Übersicht, Pfeiltasten verschieben, Pos1/Ende, F2, Strg+R/M, Strg+P/E/O/N, G, E …) | ✅ |
| Raster einstellbar (1–25 pt, eigene Weite), Rasterpunkte ein/aus, Fangen an Anschlüssen/Leitungsenden | ✅ |
| Leitungen automatisch verbinden: Verbindungspunkt bei Abzweig, L-Weg zum Anschluss, Ende auf Anschluss beendet die Leitung | ✅ |
| Potentiale (Netze über Leitungen, Punkte, Klemmen, Adern, Unterbrechungsstellen, blattübergreifend) | ✅ |
| Verbindungen prüfen (Abzweig ohne Punkt, offenes Ende, überbrückter Kontakt, übereinanderliegende Leitungen, Punkt ohne Leitung, Unterbrechungsstelle ohne Gegenstück, offener Anschluss) mit Liste und Markierungen | ✅ (Original: 0 Fehler) |
| Schema einschalten: Simulation (Taster/Schalter per Klick, Sicherungen aus, Kontakt erzwingen, Spulen mit Selbsthaltung, Lasten), Leitungen nach Spannung gefärbt | ✅ |
| Blätter als Baum =Anlage → +Ort → Blatt → Funktionen (Spaltentitel) | ✅ |
| Neue Anlage nach Gewerk (H/L/K/S/E/G, Blattblock z.B. 100–199), Bezeichnung im kloxy.ai-Projekt | ✅ |
| Aggregat einfügen (AKS-Code PU/VE/KL/RV/TF …, laufende Nummer je Anlage, optional Firmenmakro) | ✅ |
| Wahlschalter 1-0-2 in der Simulation (Klick schaltet 0→1→2; jeder Pol gehört zu einer Stellung) | ✅ |
| Zeitrelais mit Verzögerung in der Simulation | ⬜ |
| Prüfung „verschiedene Potentiale verbunden“ (L1 mit N …) | ✅ |
| Anlagenliste als CSV (Anlage, Ort, Blatt, Aggregate) | ✅ |
| Kennbuchstaben-Profil (DIN 40719 / IEC 81346-2:2009 / 2020): prüfen und umstellen, Neunummerierung je Buchstabe; im Beispiel hin und zurück ohne Fehler (Zuordnung = Vorschlag, gegen die Norm prüfen) | ✅ |
| Neue Geräte gleich mit dem Buchstaben des Profils kennzeichnen | ⬜ |
| Datenpunktliste: Geräte an Kanälen (DI/DO/AI/AO) einer DDC/SPS je Anlage und Aggregat, AKS-Funktion (A/B/R/S/X/Y) mit laufender Nummer, Klemmen unterwegs, CSV; Steuergeräte im kloxy.ai-Projekt | ✅ (nur an synthetischem Fall geprüft: das Beispiel hat keine DDC) |

## Schleife 10 – Zeichnen effizient

| Funktion | Status |
|---|---|
| Anschlusspunkte sichtbar: beim Zeichnen von Leitungen/Punkten/Klemmen alle (frei = orange, belegt = grün), beim Überfahren eines Geräts dessen Punkte; nächster Punkt mit Beschriftung „-M1 : U1“ | ✅ |
| Auswahl mit gestricheltem Rahmen und Griffen je Gerät; heller Rahmen um das Objekt unter dem Cursor; Ziehen irgendwo im Rahmen verschiebt | ✅ |
| Raster: Punkte / Kreuze / Linien, passt sich dem Zoom an (immer sichtbar, jede 5. Linie stärker), Pfadeinteilung (Spalten) einblendbar | ✅ |
| Symbolpalette: Vorschaubilder, Suche über die ganze Bibliothek (Name, Nummer, Gruppe), Schnellzugriff, Favoriten (Rechtsklick), zuletzt verwendet | ✅ |
| Symbol-Schnellsuche im Blatt (Einfg / I) | ✅ |
| Klemmen-Werkzeug (X): Klick auf Leitung setzt die nächste Klemme der Leiste, Umschalt+Klick neue Leiste | ✅ |
| Anschlusspunkte immer anzeigen (Schalter oben, Taste A, mit Bezeichnung ab 120 % Zoom) | ✅ |
| Bereich prüfen: Auswahl (z.B. Spulenschaltung) in eigenem Fenster schalten, mit Geräte-Zuständen und Ablaufprotokoll (Taste B) | ✅ |
| Symbole drehen/spiegeln | 🔒 R1 |
| Symbol tauschen (Gerät behält Kennzeichen und Leitungen) | ⬜ |

## Schleife 11 – Revisionen (Index, Änderungen, Vergleich)

| Funktion | Status |
|---|---|
| Revisionsverwaltung pro Schema (`<Name>.schemagpt/`: `revisions.json` + `.bak`, gepackte Stände je Revision, atomar geschrieben) | ✅ |
| Index einstellbar (A, B, C / 01, 02 / eigene Liste, Ausgangsindex), Stufen frei definierbar (letzte = Freigabe) | ✅ |
| Beim Öffnen eines freigegebenen Schemas: Frage „Neue Revision starten?“, Hinweis bei Änderungen ausserhalb (z.B. EWF) | ✅ |
| Änderungserkennung je Blatt: Geräte neu/entfallen/verschoben/geändert (Kennzeichen, Artikel, Anschlüsse), Texte, Leitungen gebündelt (nachgezogene Leitungen am verschobenen Gerät eingerechnet), Blatt neu/entfallen/Titel | ✅ |
| Änderungsliste: ein-/ausschliessen, Text bearbeiten, Einträge von Hand (mit Auswahl als Stelle) | ✅ |
| Farbige Markierungen im Blatt (grün neu, orange geändert, blau verschoben, rot entfallen) | ✅ |
| Vergleich: aktuell links, früherer Stand rechts (Auswahl der Indizes), Markierungen auf beiden Seiten | ✅ |
| Freigeben: Index auf geänderte (oder alle) Blätter (`PAGES idx`), Änderungsblatt am Anfang (normale Seite aus Textobjekten), Stand sichern | ✅ |
| Revisions-PDF (geänderte Blätter mit farbigen Rahmen) | ✅ |
| Freigegebene Revision wieder öffnen (die letzte: Änderungen neu erfassen; jede: Einträge, Titel, Datum bearbeiten, Änderungsblatt wird erneuert) | ✅ |
| Früheren Stand zurückholen (Schema auf eine freigegebene Revision zurücksetzen; heutiger Stand wird vorher als `vor-zurueck-N` gesichert); Sicherungen werden unter „Verlauf“ aufgelistet und lassen sich wieder einspielen | ✅ |
| Änderungstabelle im Schriftfeld (Zeilen „Änderung/Datum/Visum“ als freie Felder, je Blatt eine Zeile pro Revision; Formulare 1 und 2, in den Einstellungen abschaltbar) | ✅ |
| Revisionswolken: um die Auswahl ins Blatt zeichnen („Änderung von Hand“), beim Freigeben automatisch um alle Änderungen (Einstellung, rote Linie, Wolken der vorigen Revision werden entfernt; zählen nicht als Änderung) | ✅ |
| Revisions-PDF: Änderungsliste vorn (A4, je Blatt), Wolken und Index-Dreieck statt Rechtecken | ✅ |
| Wolken mit der Maus frei ziehen (eigenes Werkzeug), Wolken pro Revision getrennt behalten | ⬜ |

## Schleife 12 – Geräte tauschen, ausrichten, Leitungslisten

| Funktion | Status |
|---|---|
| Symbol tauschen (W): Standard dieselbe Geräteart, optional ganze Gruppe; Kennzeichen, Artikeltyp, Anschlusstexte, Kontakte und Leitungen bleiben; Abbruch ohne Änderung, wenn Kontakte keinen Platz hätten oder Teilsymbole hängen | ✅ |
| Ausrichten (links, rechts, oben, unten, Mitte) und gleichmässig verteilen | ✅ |
| Einfügen/Duplizieren mit neuer Kennzeichen-Nummer (K1 → K2), abschaltbar; Kontakte ohne Spule behalten das Kennzeichen | ✅ |
| Kabelliste: Adern mit Querschnitt, Typ, Aderfarbe (nach Potential, von Hand änderbar), Von/Nach; CSV | ✅ |
| Verbindungsliste: Geräteanschlüsse je Leitung mit Nummer, Potential, Adern; CSV | ✅ |
| Leiternummern als Texte an den Leitungen (setzen, ersetzen, entfernen) | ✅ (als normale Texte, EWF-eigene Leiternummern nicht belegt) |
| Geräte drehen/spiegeln | 🔒 R1: im Korpus nirgends gedreht (alle `rotate 0`), Format unbekannt |
| Aderfarben nach Kabelart (Steuerkabel nummeriert, Farbcode je Hersteller) | ⬜ |

## Schleife 13 – Norm, Auswertungen, Schaltschrank

| Funktion | Status |
|---|---|
| Neue Geräte nehmen die Buchstaben des gewählten Profils (DIN 40719 / IEC 81346-2:2009/2020), Nummern je Buchstabencode | ✅ |
| Mehrstufige Kennzeichnung ==Funktion, ++Ort im kloxy.ai-Projekt (nicht im Schema), erscheint in Geräteliste, E/A-Liste und Listenblättern | ✅ |
| Geräteliste und E/A-Liste als Listenblatt (Text und Linien, mehrere Blätter, wird bei Wiederholung ersetzt) | ✅ |
| Bauteilliste je Schaltschrank mit Preis, Lieferant, Hersteller, Masse, Breite (Artikeldaten + Firmenpreisliste), CSV und Listenblatt | ✅ |
| Preisliste importieren (CSV mit Typ, Preis, Lieferant, ETIM; Spalten nach Namen) | ✅ |
| ETIM-Klasse je Artikel (aus Preisliste; die EWF-Artikeldaten haben keine ETIM-Spalte) | 🟡 |
| Hilfskontaktblock einem anderen Schütz zuordnen (Kennzeichen von Block und Kontakten folgen) | ✅ |
| Übersetzen fester Texte mit `Texte_xx.txt` (UTF-16): im Schema ersetzen, zurück, übersetztes PDF ohne Schema zu ändern, fehlende Texte als CSV | ✅ |
| Zeitrelais in der Simulation (anzugs- und abfallverzögert, Zeit per Knopf ablaufen lassen) | ✅ |
| Schaltschrank-Ansicht (`Work`-Objekt der Seite „Schaltkasten“): Gehäuse mit Linealen, Kanäle, Hutschienen, Geräte-Bilder aus der Schrank-Bibliothek, Kennzeichen; gegen EWF PDF-Vorschau geprüft, im Editor, PDF und Vorschau | ✅ |
| Schaltschrank aktualisieren (fehlende Geräte auf die Schiene mit gleichartigen Geräten setzen, `CABINET`-Liste und `first`/`count` der Schienen nachführen) | ✅ |
| Schaltschrank bearbeiten (Dialog: Geräte mit ihren Teilgeräten nach links/rechts oder auf eine andere Schiene setzen, Belegung in mm) | ✅ |
| Schaltschrank-Ansicht anlegen (neues Blatt, Gehäuse als Gerät -A1, `Work`-Objekt mit Schienen und Kanälen wie EWF, Schrank-Liste, Geräte auf die Schienen; SK 600x600 und 800x600, zu grosse Gehäuse werden abgelehnt) | ✅ |
| Geräte in der Schaltschrank-Ansicht mit der Maus wählen und ziehen (auf der Schiene oder auf eine andere, Einfügemarke und Zielschiene sichtbar); die Ansicht wird beim Wählen nicht mehr komplett grün | ✅ |
| Auswahl im Blatt: nur die Eckpunkte der gewählten Elemente (Leitungsenden und Knicke, Ecken von Geräten und Texten) statt eines gestrichelten Rahmens | ✅ |
| Schienen und Kanäle hinzufügen oder verschieben | ⬜ (beim 800x600-Gehäuse ist kein Platz für eine vierte Schiene) |
| Eigene Artikelliste der Firma direkt bearbeiten (Dialog „Artikelliste bearbeiten“: Typ, Bezeichnung, Hersteller, Lieferant, Preis, ETIM-Klasse, Bemerkung; Suche, Typen des Projekts übernehmen, Import mit Zusammenführen ohne Löschen, ETIM-Format `EC`+6 Ziffern geprüft und ergänzt, doppelte Typen und unlesbare Preise markiert, `.csv.bak` vor dem Speichern; Bezeichnung/Hersteller füllen die Bauteilliste für Typen ohne EWF-Artikeldaten). Offen: ETIM-Klassennamen und Merkmale (braucht die ETIM-Datei, nicht offline vorhanden) | ✅ |

## Schleife 14 – KI-Anbieter und Sprachassistent

Aufbau siehe `ARCHITEKTUR.md`. KI-Transport liegt im Crate `msai` (kein egui, kein msformat), die Agenten im Modul `msedit/src/ai/`.

| Funktion | Status |
|---|---|
| Anbieterneutrales Gesprächsmodell (`msai::chat`), Werkzeuge als `ToolSpec` | ✅ |
| Adapter Anthropic Messages (Thinking, Effort, Prompt-Cache, Server-Fallback), offline getestet | ✅ |
| Adapter OpenAI Responses (`store: false`, verschlüsseltes Reasoning zurück, Wiederholung ohne Reasoning bei alten Modellen) | ✅ |
| Adapter OpenAI-kompatibel (Chat Completions): Mistral, OpenRouter, Groq, Azure, Ollama, LM Studio, vLLM | ✅ |
| Modellklassen Schnell/Ausgewogen/Stark je Anbieter; Agenten folgen dem Standard-Anbieter oder haben ein festes Modell | ✅ |
| Dialog „KI-Zugang“: mehrere Anbieter, Adresse/Gateway, „Verbindung testen und Modelle laden“, eigene Preise | ✅ |
| API-Schlüssel im Schlüsselbund des Betriebssystems; alter Klartext-Schlüssel wird beim Start übernommen | ✅ |
| Kostenanzeige nur mit bekanntem Preis („≥“ bzw. „Kosten unbekannt“ statt erfundener Zahl) | ✅ |
| Live-Test mit echtem Schlüssel je Anbieter (Anthropic, OpenAI, Ollama) | ⬜ |
| Streaming (Text erscheint während der Antwort; Voraussetzung für „Sign in with ChatGPT“): SSE-Parser, alle drei Adapter (Anthropic inkl. Thinking/Signatur und Werkzeug-Argumente, Responses, Chat Completions inkl. Tool-Fragmenten), `Backend::stream`, `spawn_stream`, Schalter „Antworten streamen“ je Anbieter, Live-Text im Chat; Endergebnis identisch mit nicht-streamender Antwort (Fixture-Tests) | ✅ |
| **Sprachassistent Phase 2:** Push-to-Talk (Taste F8 oder Mikrofon-Knopf im Chat, gehalten), Aufnahme (`cpal`, Standard-Mikrofon, Mono, 16 kHz, max. 60 s, Pegel), Erkennung über `msai::voice::EndpointStt` (OpenAI, Groq oder lokaler Whisper-Server) im Hintergrund-Thread, Fachwörter-Hinweis, feste Zustandszeile mit Pegel im Chat, Dialog „KI-Zugang“ > Reiter „Sprache“, Text ins Eingabefeld oder automatisch senden; Zustandsautomat, Resampling, Konfigurationsauflösung und Transport (Mock-Server) mit Tests | ✅ (Mikrofon öffnet, Aufnahme-Pfad 1 s von Hand geprüft; Erkennung gegen echten Dienst noch nicht live getestet) |
| Sprachausgabe (Stimme des Betriebssystems über `tts`, WinRT/SAPI): fertige Agentenantworten vorlesen („Antworten vorlesen“), neue Aufnahme oder Nachricht stoppt sie | ✅ (Systemstimme wird angelegt, deutsche Stimme gewählt; Ton selbst nicht abgehört) |
| Sprachausgabe über Cloud-TTS | ⬜ optional |
| „Sign in with ChatGPT“ als Anmeldeart im OpenAI-Adapter (erst nach Freigabe durch OpenAI, Warteliste) | ⬜ |
| Claude-Abo-Anmeldung | ❌ von Anthropic für Fremdprogramme untersagt – nur API-Schlüssel |
| Echtzeit-Sprachmodus (OpenAI Realtime), der Zeichenaufträge an die Agentenschleife gibt | ⬜ optional |

## Schleife 15 – Katalog, Anlagenmodell, Prinzipschema

Plan: `docs/katalog-prinzipschema-plan.md`. Entscheide 2026-11-17: Katalogverwalter-Rolle, AKS, direkter Verweis auf den Katalog, EWF-HLK-Symbole als Stempel.

| Funktion | Status |
|---|---|
| Phase 0: Entscheide, Befund EWF-Prinzipschemata (Stempel statt Geräte), Datenmodell, AKS-Vorlagen der 18 Startcodes | ✅ (fachliche Prüfung der Vorlagen offen) |
| Phase 1: Crate `mscatalog` (Modell, Ablage mit Versionsprüfung, Änderungslog, Prüfung, Startinhalt) | 🟡 Kern und Produkt-Import fertig (CSV/Tab aus Excel: UTF-8/UTF-16/Windows-ANSI, Spalten nach Namen, Dezimalkomma, `1'250.50`, `212.-`; erst Plan, dann schreiben; leere Zellen löschen nie etwas; 21 Tests; Werkzeug `mscatalog --example importcsv`). Elektro-Artikel (`Artikeldaten`) werden bewusst nicht kopiert. Suche (mehrere Wörter in beliebiger Reihenfolge, Umlaute und Gross/Klein egal, AKS-Kürzel zuerst, Abgekündigtes nur auf Wunsch) und lokale Lese-Kopie (`Catalog::open_cached`: Ordner nicht erreichbar → Kopie, nur lesend, Speichern wird mit klarer Meldung abgelehnt; leerer Ordner überschreibt die Kopie nicht) fertig, 28 Tests. Offen: Anzeige „Katalog offline (Stand …)“ in der Statuszeile (UI) |
| Phase 2: Reiter „Katalog“ und Katalog-Editor | 🟡 Reiter „Katalog“ in der linken Spalte steht (`shell/catalogui.rs`, 2026-11-18): Suche, Baum nach Kategorie, Treffer als Liste, Details in fester Höhe, „Abgekündigte zeigen“, „Neu laden“, „Offline, Stand …“, leerer Katalog → „Startkatalog anlegen“; „Als Aggregat einfügen“ öffnet den Aggregat-Dialog mit Typ und Produkt (Parameter aus den Produktdaten, Produkt im Modell gespeichert). Am Bildschirm geprüft (1280×720, Testschalter `--tab catalog --cat-select <id> [--agg-dialog]`). **Katalog-Editor 2026-11-19** (`shell/catalogedit.rs`): Rolle „Katalogverwalter“ in Einstellungen › Ordner; im Reiter „+ Typ“, „+ Produkt“, „Prüfen (n)“ und Stift am Eintrag; Dialog Aggregattyp (Code, Bezeichnung, Kennung, Kategorie, Gewerke, Symbol, Firmenmakro, Parameter-Tabelle, Datenpunkt-Tabelle mit Funktion/Kanal/Pflicht/Bedingung/Reihenfolge und Vorschau der Codes, Status mit Nachfolger, Änderungsnotiz), Dialog Produkt (Artikel, technische Daten nach den Parametern des Typs), „Katalog prüfen“ mit Sprung zum Eintrag; Prüfung läuft beim Tippen (`Catalog::check_type/check_product`), Fehler sperren Speichern, Versionskonflikt bleibt im Dialog stehen; offline gesperrt. Speichern am Ordner geprüft (`--cat-manager --cat-edit <id> --do catsave:released`: v1→v2, Protokollzeile „Status: freigegeben“). **Produktliste einlesen 2026-11-19** (`shell/catalogimport.rs`, Knopf mit Datei-Symbol neben „+ Produkt“): Excel `.xlsx`/`.xlsm` direkt (eigener Leser `mscatalog::xlsx`, ZIP + XML, ohne neue Abhängigkeit) oder CSV; Tabellenblatt und Kopfzeile werden erkannt (Titelzeilen darüber), Spalten an ihren Titeln erkannt und je Spalte umstellbar (Feld, Parameter des Typs, nicht übernehmen), Vorgabe-Aggregattyp für Listen ohne Spalte „Aggregat“, Vorschau je Zeile mit echter Excel-Zeilennummer (neu / geändert mit Feldern / unverändert / übersprungen mit Grund), „Neue Produkte gleich freigeben“; Spalten und Vorschau teilen eine Fläche fester Höhe (passt auf 13"). Am Ordner geprüft (`--cat-import <datei> --cat-import-code PU --cat-import-map E=power_kw --do catimport`: 5 neu, 1 geändert, je eine Protokollzeile; dieselbe Liste noch einmal: 6 unverändert). Offen: BMEcat/ETIM sobald eine echte Datei da ist, Favoriten, Ziehen und Ablegen aufs Blatt (Phase 5) |
| Phase 3: Anlagenmodell (`msproject::plant`): Aggregat als Objekt im Projekt (Anlage, Code, Nummer, Bezeichnung, Katalogverweis mit gesehener Version, Parameter), Nummern nie doppelt (auch entfernte bleiben reserviert), Spaltentitel finden/einlesen („Aggregate aus Spaltentiteln einlesen“ im Kontextmenü der Anlage), Dialog „Aggregat einfügen“ mit Katalogtypen und Parametern (Rückfall auf die eingebaute Liste, „Startkatalog anlegen“) | 🟡 Modell, Dialog und Einlesen fertig (8+1 Tests, am Bildschirm geprüft); Bereich „Im Projekt“ kommt mit Phase 5, Verknüpfung der Elektro-Geräte (Ken + Fingerabdruck) mit Phase 6 |
| Phase 4: Prinzipschema (Blattart, Rohrleitungen mit Medien, Fliesspfeile, Datenpunkt-Kreise) | ⬜ |
| Phase 5: Ziehen und Ablegen aus Katalog und „Im Projekt“ | ⬜ |
| Phase 6: Abgleich Soll/Ist, Umbenennen über alle Ansichten | 🟡 Kern und Oberfläche fertig: `msproject::reconcile` (ohne Fenster, 7 Tests, ändert nichts): Ansicht fehlt, Titel ohne Aggregat, Name im Schema abweichend, Katalog geändert (mit Zeilen aus `aenderungen.log`) / abgekündigt (mit Nachfolger) / fehlt, Parameterwert nicht mehr erlaubt, Soll-Datenpunkte gegen verdrahtete (Funktion + Kanal, Bus „nicht prüfbar“). Umbenennen/Umnummerieren als Plan (`msproject::rename`, 7 Tests, dazu `plan_reset_titles` und `follow_schema`): schreibt alle Spaltentitel der Anlage und das Modell in einem Zug um, lehnt doppelte, schon im Schema stehende und früher vergebene Nummern ab, die alte Nummer bleibt gesperrt. **UI 2026-11-19:** Abgleich im Reiter „Prüfen“ (Umschalter Verbindungen/Abgleich, läuft von selbst 0,7 s nach einer Änderung an Schema, Modell oder Katalog, nach Aggregat gruppiert, Aktionen im festen Bereich unten: ins Modell übernehmen, Schema zurücksetzen, „ist umnummeriert“, entfernen, als gesehen markieren, Katalogtyp verknüpfen, Wert entfernen, Zeigen), Dialog „Aggregat umbenennen“ (Vorschau aller Titeländerungen, Ablehnungsgrund sofort sichtbar), jede Aktion **ein** Rückgängig-Schritt für Schema und Anlagenmodell (Neben-Stapel `plant_undo/redo` in `DocState`, am Bildschirm mit `--do rename,undo,redo` geprüft). Befehle in Strg+K. Offen: Symboltexte/Kennzeichen beim Umbenennen, Ken + Fingerabdruck der Elektro-Geräte, „Jetzt setzen“ mit Geistbild (Phase 5), Datenpunkt-Aktionen (Kanal vorschlagen, zur Vorlage hinzufügen) |
| Phase 7: Automatisierung (Auswahlregeln, Aggregateliste, Revisionsanbindung) | ⬜ |
| Phase 8: Anlagenvorlagen (Typicals) und KI-Befehle | ⬜ |
| CAD-Kern C3a: Prüfung Kanaltexte (`docs/cad-kern-plan.md` 0a): Datenpunkt-Text jedes I/O-Kastens (`lMod…`, `LAbb_inp/out`; Feld egal, z.B. `L01.TF21.MW01`) gegen das angeschlossene Gerät (über Netze, AKS in einem Textfeld des Geräts, z.B. `L01.TF21`); Befunde falsches Gerät / doppelt / kein Gerät / Kürzel passt nicht zum Kanal (MW AI, BM/SM DI, SB DO, SW AO) / Gerät ohne AKS / Text fehlt; Korrektur per Klick oder „n Texte korrigieren“ (ein Rückgängig-Schritt). Ansicht „Kanaltexte“ im Reiter Prüfen, Testschalter `--chan [--chan-select <text>]`, Beispiel `msformat --example chandemo` | ✅ 3 Tests |
| CAD-Kern C3 Teil 1: verknüpfte Kanaltexte. Nach jedem Bearbeiten (0,3 s Ruhe) führt `App::chan_follow` Kanaltexte nach, die das Bearbeiten falsch gemacht hat (kopierter oder neu verdrahteter I/O-Kasten, geänderte AKS am Gerät, neuer Kasten ohne Text), im selben Rückgängig-Schritt; alte Fehler (Stand beim Öffnen) und von Hand getippte Texte bleiben Befunde (`msformat::session::chantext::ChanBaseline`). AKS am Gerät umbenannt → freie Texte mit der alten AKS ziehen mit (`Session::aks_text_fixes`, nur wenn die alte AKS keinem anderen Gerät mehr gehört). Schalter „Texte nachführen“ in Prüfen → Kanaltexte (noch nicht gespeichert, standardmässig an) | ✅ 2 Tests |
| CAD-Kern C3 Teil 2: Beschriftungsvorlagen (`msproject::labels`): je Symbolart (Wörter des Symbolnamens, `=Kennbuchstabe`, `Kanal`) welcher Text in welchem freien Feld steht (sBez, sTx2–4, sBem; BMK/Typ/Ort pflegt EWF, sTx1 = AKS), Platzhalter `{aks} {bmk} {typ} {artikel.<Spalte>} {aggregat[.code|.name]} {anlage} {ort} {lage} {datenpunkt} {geraet.…}`. Gespeichert im Firmenprofil (`CompanyProfile::labels`, ohne Eintrag = Startvorlagen). Nachführen wie Kanaltexte (`LabelBaseline`: neue Geräte bekommen Texte, generierte folgen, Getipptes bleibt). Ansicht Prüfen → „Texte“ (vorher „Kanaltexte“) mit Befunden „weicht von Vorlage ab“ / „Symbol ohne Feld“, Knöpfe „n Kanaltexte korrigieren“, „n leere Felder füllen“, Dialog „Beschriftungsvorlagen“. Testschalter `--chan --label-editor` | ✅ 2 Tests |
| CAD-Kern C6 Teil 1: Firmenbibliothek mit HLK-Feldgeräten. `msformat::symwrite` schreibt Symbole (`.ews`: 256-Byte-Kopf, GRAPHIC, OBJECTS, TYPES) und Bibliotheken (`.ewl` mit `_index.txt` je Ebene), Round-Trip byte-genau. `msproject::fieldsymbols`: Bibliothek „Firma HLK“ (Sektor FH) in `<Firmenordner>/Symbole/`: FHB001 Fühler passiv (1, 2), FHB002 Fühler aktiv 0-10 V (G, G0, U), FHB003 Messumformer 4-20 mA (+, -), FHB004 Wächter Öffner (1, 2), FHM001 Stellantrieb 0-10 V (1, 2, 3, 5), FHM002 3-Punkt (1, 2, 3), FHM003 Klappenantrieb Auf/Zu Federrücklauf (1, 2), FHD001 I/O-Kasten mit 2 Textzeilen; alle mit Feldern BMK, AKS (Text 1), Bezeichnung, Typ, Text 2, Bemerkung, Ort. Knopf „Firmensymbole anlegen“ (Prüfen → Texte bei „Symbol ohne Feld“ und im Dialog Beschriftungsvorlagen) trägt die Bibliothek ein. Beispiel `msproject --example fielddemo <ewf-Kopie> <Firmenordner>`. **In echtem EWF nicht geprüft** (Mac-Testliste) | ✅ 2 Tests |
| CAD-Kern C6 Teil 2: Symbol-Editor v1. Öffnen: Prüfen → Texte „Symbol bearbeiten …“ (gewähltes Gerät) oder „Symbol ergänzen …“ beim Befund „Symbol ohne Feld“. Links Name, Art (Kennbuchstabe), Artikelgruppe, Zielgruppe der Firmenbibliothek, Textfelder (Grösse, Ausrichtung, hinzufügen/entfernen), Anschlüsse (Name, x/y); rechts Vorschau mit Raster, Klicken wählt, Ziehen und Pfeiltasten verschieben (2,5 pt). Speichern immer als Firmensymbol (`symwrite::save_symbol`, nächste freie Nummer ab 101, Gruppe wird angelegt; `write_library` behält eigene Gruppen/Symbole); Grundbibliotheken bleiben unverändert, Grafik wird unverändert übernommen (`spec_from_file`, `raw_stream`/`extra`). Testschalter `--symed <ID> [--symed-add sTx1,sBez] [--symed-save]` | ✅ 1 Test + Ende-zu-Ende-Lauf |
| CAD-Kern C6 Teil 3: Grafik zeichnen im Symbol-Editor. `msformat::symdraw` liest die Zeichnung (`stream`) als Formen (`parse_shapes`: Line, Rect, Oval, Text, übrige Befehle Arc/RRect/Poly/CPath/Point unverändert) mit aufgelöstem Stil und schreibt sie wieder (`shape_lines`, nur geänderte Stilzeilen; löschen/einfügen ändert das Aussehen der Nachbarn nicht). Prüfung an allen 1427 Symbolen der Grundbibliothek: gleiche Bildelemente nach dem Umschreiben (auf 2 Stellen gerundet). Dabei behoben: Anschluss- und Feldbeschriftungen behielten Schrift, Ausrichtung, Drehung und Farbe nicht (`FieldSpec.style`, `PinSpec.size/just/style`), leere Anschlusstexte wurden als leerer Text geschrieben. Editor: Werkzeugleiste Wählen/Linie/Rechteck/Oval/Text (Ziehen im 2,5-pt-Raster, Umschalt = 0/45/90° bzw. Quadrat), Strichstärke/gestrichelt/gefüllt, Griffe an Linienenden und Rechteck-/Ovalecken, Formenliste mit Zahlenfeldern, Rückgängig/Wiederholen (Strg+Z/Y, wirkt nur auf Zeichnung, Felder, Anschlüsse), Entf, Pfeiltasten; die Tasten erreichen das Blatt nicht (`app/keyboard.rs`). Testschalter `--symed-draw "R:x:y:x2:y2,L:…,O:…,T:x:y:text"` | ✅ 4+3 Tests |
| CAD-Kern C6 Teil 4: Prinzip-Symbole mit benannten Anschlusspunkten. `SymbolSpec.ports` (`Obj sPnt`, bleibt bei allen 1427 Symbolen erhalten, Art darf leer sein wie bei EWF HLK-Symbolen). `msproject::principle`: Gruppe P „Prinzip HLK“ der Firmenbibliothek (FHP001 Pumpe Saug/Druck, FHP002 Absperrarmatur, FHP003 Rückschlagventil Eintritt/Austritt, FHP004 Strangregulierventil, FHP005 Regelventil 2-Weg mit Stellantrieb, FHP006 Dreiwegventil A/B/AB, FHP007 Ausdehnungsgefäss, FHP008 Luftklappe mit Antrieb), Format wie `KT…` (Symb ohne Art + sPnt, Rohre 2 pt, weisse Körper), keine Textfelder. `msproject::ports`: `PortTable` (`<Firmenordner>/Symbole/ports.json`, Symbol-Id → Namen je Punkt, Zuordnung über die Lage, nicht benannte Punkte heissen P1…, Startnamen füllen nur Lücken, keine Namen für EWF Ventile geraten). Symbol-Editor: Abschnitt „Rohranschlüsse“ (Name, x/y, hinzufügen/entfernen), blaue Rauten in der Vorschau, ziehen, Rückgängig mit Namen; Speichern schreibt die Namen für die neue Id. Inventar `docs/symbol-inventar.md` (Skript `tools/symbol-inventar.py`). Beispiele `princdemo` (Blatt mit allen Symbolen), `princprobe` (was das Setzen eines Prinzip-Symbols schreibt) | ✅ 7 Tests |
| CAD-Kern C6 Teil 5: fehlende Prinzip-Symbole ergänzt (Gruppe P, jetzt 15): FHP009 Doppelpumpe (Saug/Druck), FHP010 Sicherheitsventil (Eintritt/Austritt), FHP011 Wärmepumpe (Quelle Ein/Aus, Vorlauf, Rücklauf), FHP012 Brandschutzklappe (Eintritt/Austritt), FHP013 Wärmerückgewinnung Plattentauscher und FHP014 Rotor (Aussenluft, Zuluft oben; Abluft, Fortluft unten), FHP015 CO2-Fühler (Messstelle). Namen im Port-Tabelle-Startsatz. Optik mit `princdemo` + `render` geprüft (Doppelpumpe nach erstem Entwurf neu gezeichnet). Inventar: nichts aus der Wunschliste der ersten Typicals fehlt mehr | ✅ |
| CAD-Kern E4 Teil 1: Textgruppe am Prinzip-Symbol (`msproject::princlabel`). Prüfen → Texte → „Prinzip beschriften …“ legt neben dem gewählten Symbol Textzeilen an: `{aks}`, `{aggregat.name}` (Anlagenmodell, Zuordnung über AKS: letzte Ebene = Code + Nummer, davor die Anlage), `{bmk}` und `{artikel.bezeichnung}` des elektrischen Geräts mit derselben AKS; leere Zeilen entfallen. Die Zeilen sind gewöhnliche freie Texte, die Verknüpfung steht im Anlagenmodell (`PlantModel.princ_labels`: Blatt, `Sym`-Nummer, AKS, Lage je Zeile relativ zum Symbol in 0,1 pt, zuletzt geschriebener und vorheriger Text) – ein Rückgängig-Schritt für Texte und Eintrag. Nachführen nach jeder Änderung (in `chan_follow`): neue Werte, mit dem Symbol verschoben (Zeilen, die noch am alten Ort stehen), AKS-Umbenennung; von Hand überschriebene Zeilen bleiben, von Hand verschobene oder gelöschte Zeilen werden losgelassen (Hinweis), Rückgängig wird erkannt (`prev`). „Beschriftung entfernen“. Dialog mit Vorschau und Auswahl der AKS aller Geräte. Testschalter `--princ "L01.PU01=Name"` (mit `--chan`), `--princ-move dx:dy`. Noch ohne Vorlagen-Editor (eine Startvorlage `princlabel::starter_template`) und nur für als Gerät gesetzte Symbole (Stempel: R10) | ✅ 6 Tests |
| CAD-Kern E4 Teil 2: Editor für die Vorlagen der Textgruppen (Prüfen → Texte → „Gruppen-Vorlagen …“, auch aus dem Dialog „Prinzip beschriften“). Vorlage = Name, „Gilt für“ (Anfang der Symbol-Id wie `FHP`/`KTB` oder Wort des Symbolnamens, leer = allgemein), Lage (rechts/links/unten), Schriftgrösse, Zeilen mit Platzhaltern (↑ ↓ ×, rechts daneben das Ergebnis mit Beispielwerten). Im Firmenprofil (`CompanyProfile.princ_templates`, ohne Eintrag: Startvorlage `princlabel::starter_templates`). Für ein Symbol gilt die erste Vorlage, die es nennt, sonst die allgemeine (`pick_template`); im Beschriften-Dialog wählbar. Die Gruppe merkt sich den Vorlagennamen (`PrincipleLabel.template`) und folgt dieser Vorlage; nach dem Speichern folgen bestehende Gruppen der geänderten Vorlage (neue Zeilen kommen dazu, Handänderungen bleiben, entfernte Zeilen bleiben stehen). Testschalter `--princ-editor` | ✅ 3 Tests |
| CAD-Kern E4 Teil 3: Beschriften beim Setzen. Nach dem Klick des Platzieren-Werkzeugs (`Tool::Place` in `sheet/sheetview.rs`) ruft `on_symbol_placed` für ein Prinzip-Symbol den Dialog „Symbol beschriften“ auf: Cursor im AKS-Feld, Vorlage vorgewählt (`pick_template`), Enter beschriftet, „Ohne Beschriftung“ lässt das Symbol ohne Gruppe. Prinzip-Symbol = Symbol ohne Art und mit Anschlusspunkten (`princlabel::is_principle_symbol`; Symbole der Gruppen `FT…`/`VT…` ohne `sPnt` fragen nicht). Einstellung Blatt → „Prinzip-Symbole beim Setzen beschriften“ (`SheetSettings.princ_ask_off`, Standard: fragen; Einstellungen › Zeichnen). Die Dialoge der verknüpften Texte (Beschriftungsvorlagen, Beschriften, Gruppen-Vorlagen) werden jetzt jedes Bild gezeichnet (`text_dialogs` in `main.rs`), nicht nur bei offener Ansicht „Texte“. Testschalter `--place <Id>` (mit `--chan`) | ✅ 1 Test |

## Referenzdateien vom Mac (Wunschliste)

Für diese Funktionen gibt es im Korpus kein Beispiel. Jede Datei ist ein kleines Projekt, mit EWF erstellt und gespeichert:

| Nr | Inhalt | Wofür |
|---|---|---|
| R1 | Ein Motor und ein Schütz, jeweils um 90° gedreht; ein Kontakt horizontal gespiegelt | Drehen/Spiegeln von Geräten |
| R2 | Projekt vor und nach „Blatt verschieben“ (zwei Kopien) | Blatt verschieben |
| R3 | Spule K1 mit 2 Kontakten auf anderem Blatt, nach „Verweise eintragen“ | Kontaktspiegel/Querverweise |
| R4 | Klemmenplan vor/nach „Klemmenplan neu aufbauen“ | KLEMMEN-Felder `kab/ext/int` |
| R5 | Eine Stückliste und eine Geräteliste auf je einem Blatt | `Obj List`-Inhalt |
| R6 | Ein Makro `.ewc` und dasselbe als Blatt `.ewd` | Binärformat Clip |
| R7 | Artikelstamm `.ewa` mit 2–3 bekannten Artikeln + Export als Text | Binärformat Artikel |
| R8 | Blatt mit Leiternummern und SPS-Modul mit E/A-Nummerierung | Leiter-/E/A-Nummern |

## Review-Protokoll

### Schleife 1

- *Schützen:* Zuerst war `_lck` auch für `Point`/`Arc`/`RRect` erlaubt. Belegt sind aber nur Line/Text/Feld/Rect/Oval/Poly/Pict/Logo → eingeschränkt.
- *Einsetzen in ein anderes Projekt:* Die `ken`-Nummern des Quellprojekts wären falsch. Jetzt wird das Kennzeichen über den BMK-Text im Zielprojekt neu zugeordnet. Zusatzsymbole folgen ihrem mitkopierten Hauptgerät.
- *Drehen von Geräten:* bewusst nicht umgesetzt, kein Beleg im Korpus (siehe R1).
- Test `tests/loop1.rs` prüft danach: Sym lückenlos, jedes Sym genau einmal platziert, `Ext cnt` = Nutzung, alle `ken` existieren, alle Blätter round-trippen.

### Schleife 2

- *Regeltest gegen EWF-Ausgabe:* Auf dem unveränderten Beispielprojekt ändern die Blattsortierung, alle Formularfelder und alle Querverweistexte (`sLge` = „/“ + Lage des Partners) **nichts**. Die Regeln reproduzieren also EWF Ausgabe (`tests/loop2.rs`).
- *Korrektur aus Schleife 0:* Beim neuen Blatt stand die Gesamtzahl in `Pge_nxt`. Richtig ist `Pge_lst`; `Pge_nxt`/`Pge_prv` sind Folge- bzw. Vorgängerblatt.
- *Neues Blatt zwischen bestehenden:* Vorher wurde `Pge n+1` angehängt, unsortiert. Jetzt werden PAGES nach Nummer sortiert und `Sym pge` umgeschlüsselt, wie EWF es hält.
- *Feldreihenfolge:* Neue Schlüssel in `Pge`/`Sym` stehen jetzt an der von EWF verwendeten Position (`set_ordered`), nicht am Ende.
- *Konsistenzprüfung:* `sym 0` (Querverweisblöcke) ist ein normales EWF-Muster und kein Fehler mehr.

### Schleife 3

- *Fehler aus Schleife 0 gefunden:* Beim Ändern des Artikeltyps wurde nur `Sym typ` gesetzt. EWF hält `Symb typ` auf der Seite immer gleich (Korpus: 51 von 51). Jetzt werden `Symb typ`, `Sym typ` und der `sTyp`-Text gemeinsam gesetzt.
- *Anzeigeregel für Kennzeichen, aus den Daten abgeleitet:*
  - `=Anlage`/`+Ort` erscheinen nur, wenn sie vom Blatt abweichen; Zeilentrenner ist CR.
  - Externe Geräte ohne Kennzeichen zeigen nur `+Ort`.
  - Gross-/Kleinschreibung bleibt wie gespeichert.
  - Ergebnis: 47 von 48 Texten im Beispiel stimmen. Der eine Ausreisser ist veraltet (derselbe K1 erscheint auf Blatt 12 mit `=LA21.G2`).
- *Eingabe:* `=Anl+Ort-K1` wird zerlegt; das Kennzeichen wird mit Anlage/Ort des Blatts oder den eingegebenen Werten zugeordnet.
- *Annahme:* Der Formatcode für „Nach Norm“ (Zählung pro Anlage) ist nicht belegt. Angenommen `nrm`; im Korpus kommen nur `knn` und `man` vor.

### Schleife 4

- **Schwerer Fehler gefunden und behoben:** Ein `Sym`-Eintrag einer Spule enthält mehrere `sym`-Zeilen (eine pro Kontaktplatz in den `que`-Blöcken). Der Code hatte bisher nur die erste Zeile umnummeriert, und `remove("sym")` entfernte beim Löschen eines Kontakts **alle** Zuordnungen der Spule. Neu gibt es `Record::remap_refs`, das jede Zeile einzeln behandelt. Ein Regressionstest ist dabei, und `verify()` prüft jetzt in allen Tests die Verknüpfung Spule → Kontakt → zurück.
- **Fehler beim Platzieren von Spulen behoben:** Library-`sQue`/`qPin` wurden roh übernommen. Jetzt gilt:
  - `qPin` wird als Text in die Symbolgrafik übernommen.
  - `sQue` bekommt die nummerierte Platzart und eine `que`-Nummer.
  - Die Spule bekommt `que`-Blöcke.

  Ergebnis bei ETK003: `L1_0, L2_0, L3_0, NC_1, NO_2`, identisch mit EWF eigener Platzierung im Beispiel.
- **Fehler:** Kontakt und Spule mit gleichem BMK bekamen getrennte Kennzeichen, weil zusätzlich die Symbolart verglichen wurde. Jetzt gilt: gleicher Text + Anlage + Ort = dasselbe Gerät (im Original Ken 31: Spule + 8 Kontakte).
- *Regeltests gegen EWF-Ausgabe:*
  - `que N` = N-ter `que`-Block in `main.ewm` (76/76).
  - Abbruchstellen-Zuordnung: 24/24.
  - Kontaktspiegeltexte: 75/76. Der eine Ausreisser ist derselbe veraltete K1 wie in Schleife 3.

### Schleife 5

- *Listeninhalt:* Die Zeilen stehen als `row <Index>` im Blatt; was der Index bedeutet, hängt von der Liste ab (Blattnummer / `Typ` / `Kle` / Kabel-Sym). Gedrehte Listen drehen um die obere linke Ecke ihres Rechtecks, ausgemessen an EWF PDF. Kabelliste und Blattverzeichnis sind inhaltlich identisch mit EWF Vorschau. Beim Klemmenplan weichen nur Zellen ab, deren Vorschau älter ist als die Projektdaten.
- **Fehler im Stilmodell gefunden:** Stilwerte *innerhalb* einer Liste gelten auch für alle folgenden Objekte. Beleg: Die zweite Liste des Inhaltsverzeichnisses hat kein `tsize`, EWF zeichnet sie trotzdem in 12 pt. Behoben im Lesen (`apply_inner`) und im Schreiben; Listen führen jetzt die Textattribute als benötigt. Regressionstest: Nach dem Löschen der ersten Liste behält die zweite ihre 12 pt.
- *Regeltest:* Das Nachführen der Listenzeilen ändert am Original nichts. Die Kabelliste führt ein Kabel pro Kennzeichen; das stellte sich beim ersten Testlauf heraus, als weitere Adern fälschlich als eigene Kabel auftauchten.
- *Vorfall:* Das Original-Beispielprojekt in `vendor/` war um 14:32 direkt im Editor gespeichert worden (Datum + ein Kontaktspiegeltext). Es ist aus der automatischen Sicherung wiederhergestellt und mit dem Download-ZIP verglichen; der gespeicherte Stand liegt als `Schema_A3.ewf.gespeichert-20261112-1432` daneben.

### Schleife 7 (Teil 1)

- *PDF-Export:* gleiche Zeichenprimitive wie Bildschirm und SVG. Geprüft mit einem unabhängigen Renderer (PyMuPDF): gültig, ohne Reparatur, Umlaute korrekt; die Blätter entsprechen EWF Vorschau.
- *Vorschau:* Geänderte Blätter bekamen bisher die alte EWF-Vorschau, Finder und Blattübersicht zeigten also einen veralteten Stand. Jetzt wird die Vorschau beim Speichern neu erzeugt, im gleichen Format (`PREVIEW pdf` / `data N`). Alle Round-Trip-Tests lesen die neuen Dateien byte-genau. Abschaltbar über `Session::update_previews`.
- Offen: DXF-Export/-Import, SVG-Import.

### Schleife 5b – Klemmenplan neu aufbauen

- Leitungsverfolgung ab jeder Klemme nach oben und unten; Kabeladern unterwegs werden mitgenommen. Gefundene Regeln:
  - Aussen ist die Seite mit dem Kabel, nicht einfach „unten“ (auf Blatt 12 liegt das Kabel oberhalb).
  - Ein T-Stoss verbindet nur mit Verbindungspunkt; ohne Punkt bog der Pfad auf die Nachbarleitung ab.
- 26 von 31 Einträgen wie EWF. Die 5 übrigen sind in EWF eigenem Stand widersprüchlich:
  - zweimal dieselbe Ader und derselbe Anschluss für zwei Klemmen
  - eine PE-Klemme zeigt auf Pin 6 eines Sicherungstrenners, der nicht an dieser Leitung liegt
  - zwei Fälle mit mehrdeutigen Schienen
- Ausprobierte und verworfene Varianten (Abbruchstellen bzw. andere Klemmen durchlaufen) trafen weniger Einträge.
- Läuft nur auf Befehl („Klemmenplan neu aufbauen“), wie in EWF. Danach werden die Listenzeilen nachgeführt.


### Schleife 9 – Arbeiten im Schema

- *Verweise:* Ziele kommen aus `Sym sym` (Kontakt → Spule, Unterbrechungsstelle → Gegenstück) und aus den `que`-Slots der Spule (`sQue` → Kontakt). Test: Jeder belegte Kontaktspiegel-Eintrag des Beispiels führt zu dem Kontakt, dessen Lage er anzeigt.
- *Leitung oder Grafik:* Erst wurden alle `Line` als Leitung gezählt. Das gab über 200 „offene Enden“ auf Zeichnungsblättern (Steuerstand, Listen).
  - Ausgewertet: Jede Linie, die einen Anschluss berührt, ist ≥ 1 pt stark und nicht `5_3` (kurz gestrichelt = Wirkverbindung). PE ist strichpunktiert und zählt mit.
  - Offene Enden und Abzweige werden nur in Netzen mit Anschluss gemeldet.
- *Kurzschluss:* Gemeldet wird nur ein überbrücktes Schaltpaar (13–14, 1–2, A1–A2). Sternbrücken (2–4–6) sind Absicht.
- *Kontaktart:* EWF Kennungen sind nicht IEC: `LKon_NC` ist im Beispiel ein „Schliesser“, `LKon_NO` ein „Öffner“. Die Simulation liest deshalb den Symbolnamen und erst danach die Anschlussnummern.
- *Quellen:* Benannte Unterbrechungsstellen hinter einer Sicherung heissen wieder „L1“. Quelle ist darum nur das früheste Potential eines Namens (die Einspeisung). Test: Steuersicherung F2 aus → nichts mehr erregt.
- *Spaltentitel:* Titel liegen im Band unter dem Rahmenoberrand (90 pt). Die Beschriftungen der Kontaktspiegel unten zählen nicht.

### Fehlersuche 2026-11-18 (Nutzermeldung „Netz L1 L2 L3 N PE kommt nicht richtig“)

- *Schienen über Abzweige:* EWF teilt eine Schiene an jedem Abzweig in Stücke. Erkannt wurde nur das erste Stück (Blatt 12: L1 nur x 120–200), neue Schienen auf Blatt 13 wurden deshalb 80 pt kurz. Jetzt folgt `rails_of` den waagrechten Stücken auf gleicher Höhe; die Länge für neue Schienen kommt nur von Schienen über mindestens 40 % der Blattbreite.
- *Fehlende Schienen auf belegten Höhen:* Auf einem Blatt mit L1 und N wurden L2/L3/PE auf feste Höhen gesetzt, auch auf die von N. Jetzt `plan_missing`: neben die Nachbarn im Satz (L2 unter L1, PE unter N), belegte Höhen werden übersprungen, Länge wie die vorhandenen Schienen.
- *Verweise ohne Namen:* Der Text des Anschlusses wurde nur im Blatt gesetzt, nicht in `Sym ans` (main.ewm). EWF und „Abbruchstellen neu zuweisen“ lesen dort: Die neuen Verweise hatten keinen Partner. `set_object_text` führt bei `sAns` jetzt die `ans`-Zeile nach (`kind` = Zeilennummer, am Beispiel belegt).
- *Verweise mit falschem Kennzeichen:* Verweise paaren über Potential **und** Kennzeichen (Q1 für L1–L3, k1E für N/PE, F2 auf Blatt 12/13). Neue Verweise bekamen ein zufälliges. Jetzt `break_tag_for`: Kennzeichen des Gegenstücks auf dem Nachbarblatt. Geprüft: neues Blatt 14 zeigt /13.8 für L1/N und /11.8 für L2/L3/PE.
- *Pakete an zu kurzen Schienen:* Ein Paket hängte sich an eine Schiene, die an der Stelle nicht vorbeiführt (offenes Leitungsende). Jetzt Meldung „Schiene N reicht nicht bis hierher“; das Werkzeug bleibt aktiv (vorher brach es bei der ersten ungültigen Stelle ab).
- *Netz und Pakete auf dem Schaltschrank-Blatt* liefen durch Schrankbild und Tabelle: dort jetzt gesperrt. Laufen neue Schienen durch Geräte/Texte, sagt die Statuszeile es (Formular-Objekte `*_lck` zählen nicht).
- *Ansicht startete mit 5 % Zoom,* wenn die Fläche im ersten Bild noch klein war: solange nicht von Hand gezoomt wurde, passt die Ansicht sich jetzt bei Grössenänderung neu an.
- *Datumsformat* mit kurzer Jahreszahl konnte abstürzen (`&y[2..]`).
- Geprüft ohne Befund: Clippy (correctness/suspicious), Zeichenketten-Schnitte, `unwrap` in der Oberfläche, „Blatt ordnen“ auf allen Blättern, Speichern/Wiederöffnen mit Projektprüfung. Testbefehle `--do newpage:N,save,check` und `--check-verbose` dazu.

### Schleife 16 – Leistung, eigene Netze, Sperren, Zoom, Verweise (2026-11-19)

- *Leistung bei grossen Projekten* (Messprojekt mit 211 Blättern und 7872 Geräte-Datensätzen, `cargo run -p msformat --example bigproject -- <ewf> <Ordner> 200`; Bildzeit in der App mit `--frame-times`):
  - Projektprüfung 1,3 s → 13 ms (Nachschlagetabelle statt Suche je Gerät, keine Kopie der Blätter).
  - Speichern nach einer Änderung 1,6 s → etwa 0,4 s. Die QuickLook-Vorschau zeichnet geladene Blätter ohne Kopie; PDF-Inhalte werden gepackt (12 MB → 3 MB); gleiche Bilder (Logo) stehen nur einmal im PDF.
  - Die erste Sicherungskopie je Sitzung kostet bei 31 MB etwa 0,45 s (einmalig).
  - Die App läuft auf jedem Blatt des grossen Projekts mit 60 Bildern pro Sekunde.
- *Eigene Netze:* Netz ▾ › Eigene Netze. „Blatt (oder Auswahl) als eigenes Netz speichern …“ legt `<Firmenordner>/Netze/<Name>.ewd` an.
  - Einsetzen geschieht an derselben Stelle.
  - Geräte bekommen neue Kennzeichen.
  - Die Verweise übernehmen das Kennzeichen ihres Gegenstücks auf dem Nachbarblatt (`Session::fit_breaks`) und verbinden sich.
  - Verweise ohne Gegenstück verlieren die alte Lage-Angabe (vorher stand rechts noch „/12.1“ vom Herkunftsblatt).
  - Schienen, die schon auf dem Blatt sind, werden abgelehnt.
  - Test `an_own_net_layout_pairs_with_the_sheet_before`.
- *Sperren / Entsperren* (Objekt › Schutz, Strg+Umschalt+L):
  - Gilt für Geräte, Leitungen, Texte und Formen. Gesperrtes lässt sich nicht wählen, verschieben oder löschen; „Blatt ordnen“ lässt es liegen.
  - Klick auf Gesperrtes meldet es, „Entsperren“ nimmt dann dieses Objekt. „Alle entsperren“ wirkt je Blatt.
  - Gespeichert in `<Name>.schemagpt/sperren.json`. Ein Objekt wird über Art, Lage und Text erkannt, ein Gerät über Symbolart und Einfügepunkt (`msproject::locks`). Die `.ewf` bleibt für EWF unverändert.
  - Vorher wurde aus einer geschützten Leitung `Line_lck`. Sie zählte dann nicht mehr als Leitung, und Geräte liessen sich gar nicht schützen.
- *Zoom:*
  - Strg+Mausrad und Touchpad zoomen an der Mausposition (vorher scrollte das Rad nur).
  - + / − wirken ohne Strg auf jeder Tastaturbelegung; Strg+Umschalt+1 (Schweizer „+“) zoomt ebenfalls.
  - Umschalt+F passt die Auswahl ein.
- *Verweise / Sprünge:*
  - `LAbb_*` (Grossbuchstabe, Blätter 12/13 des Beispiels) galt nicht als Verweis: Doppelklick sprang nicht. Jetzt `nav::is_reference_kind` ohne Rücksicht auf Gross/Klein.
  - Ein Verweis ohne verbundenes Gegenstück springt nach seinem Text („/12.1“ → Blatt 12, Spalte 1).
  - PDF-Export: Jeder Kontaktspiegel-Eintrag und jede Lage-Angabe ist ein Link (`Session::page_links`, `pdf::to_pdf_linked`). Am EWF-Beispiel führen alle 120 auf das angezeigte Blatt (mit pymupdf geprüft, Beispiel `pdflinks`).
- Neue Testbefehle `--do savenet:<Datei>,ownnet:<Datei>,lock,unlock,unlockall,zoomsel,delete,link:x:y`. `sel:x:y` wählt jetzt wie ein Klick (Gesperrtes nicht).
- Offen: Agenten-Werkzeuge (KI) achten noch nicht auf Sperren. Gesperrtes ist nicht sichtbar markiert, ausser beim Anklicken. Inhaltsverzeichnis-Zeilen sind im PDF noch keine Links.

### Schleife 17 – KI-Agenten wie Claude/ChatGPT: Anhänge, Internet, neue Blätter, Links (2026-11-20)

Anlass: Der Zeichner sollte ein neues Blatt mit einem Link auf ein Datenblatt anlegen. Er antwortete, er könne keine Blätter anlegen und weder Adressen noch PDFs lesen.

- *Anhänge* (`msai::Attachment`, `Part::Attachment`):
  - Büroklammer im Chat oder Datei ins Fenster ziehen. Erlaubt sind PDF bis 20 MB, Bilder bis 5 MB, Text und CSV; Excel wird als Tabelle in Textform angehängt.
  - Höchstens 10 Dateien und 30 MB je Nachricht. Sie erscheinen als Chips mit ✕ und in der Nachricht.
  - Anthropic bekommt `document`- und `image`-Blöcke, OpenAI `input_file` und `input_image`.
  - Kompatible bzw. lokale Anbieter bekommen Bilder als `image_url`. Bei einem PDF erhalten sie einen Hinweis, dass sie es nicht lesen können.
- *Internet* (`msai::WebTools`):
  - Anthropic nutzt die Server-Werkzeuge `web_search_20260209` und `web_fetch_20260209`. Haiku und Konten ohne dynamisches Filtern bekommen die Grundversionen `_20250305` / `_20250910` mit dem Kopf `web-fetch-2025-09-10`; bei Ablehnung wird automatisch damit wiederholt.
  - OpenAI nutzt das Werkzeug `web_search`. `web_search_call` geht als `Opaque` zurück (`store: false`).
  - `pause_turn` wird zu `Stop::Pause`: dieselbe Anfrage wird erneut gesendet.
  - Der Chat zeigt live „Websuche: …“ und „Liest: …“ (`Delta::Activity`) und danach die Schritte mit Treffern bzw. gelesenen Adressen.
- *Einstellungen*:
  - KI-Zugang › Fähigkeiten › „Internet & Dateien“: Suche, Seitenabruf, Höchstzahl je Schritt, nur bzw. ohne bestimmte Domains, Anhänge ein/aus.
  - Pro Agent unter Rechte: „Internet“ (`Perms.web`, Standard ein).
  - Eine Sitzung friert Internetzugang und Blatt im Systemprompt bei ihrem Start ein. Werkzeugliste und Systemprompt dürfen sich in einem Gespräch nicht ändern, sonst wird das Denken ungültig (Fehler 400).
- *Zitierter Text bleibt Byte für Byte erhalten:*
  - Textblöcke mit Quellen (`citations`, auch `citations_delta` im Strom) gehen als `Opaque` unverändert zurück; `Message::text()` zeigt sie trotzdem.
  - Vorher wurden die Quellen verworfen. Ab der zweiten Runde hätte das bei Opus/Sonnet/Haiku 5.5 den Fehler „thinking … bound to a different conversation“ ausgelöst.
  - Direkt aufeinander folgende Textstücke sind ein Absatz (kein Zeilenumbruch mehr mitten im Satz).
- *Agenten-Werkzeuge* (`msproject::agent_tools`):
  - `add_page`: neues Blatt mit dem Formular eines bestehenden Blatts (`_lck`-Teile). Es gehört zum Vorschlag; Verwerfen entfernt das Blatt. Danach zeichnen alle Werkzeuge dort, und der Editor springt hin.
  - `add_link`: Text mit Adresse. Ragt er über den Zeichenrahmen, wird er abgelehnt.
- *Links in Texten:*
  - Jede Adresse in einem Text (`nav::url_in`, auch „www.…“) öffnet sich mit Doppelklick oder Strg+Klick im Browser.
  - Im PDF ist sie ein URI-Link (`PdfLink.uri`). Das gilt auch für „www.macschema.ch“ im Schriftfeld.
- *Chat:* Einfache Auszeichnung der Antworten (Überschriften, **fett**, `Code`, Aufzählungen) statt Sternchen.
- *Live geprüft* (Beispiel `cargo run -p msai --example webprobe -- <modell> [pdf]`, zwei Runden im selben Gespräch):
  - claude-haiku-5-5 und claude-sonnet-5-5 (mit Filtern über Code) sowie gpt-5-mini haben gesucht, das Belimo-Datenblatt NV24A-MP-TPC gelesen und das angehängte PDF erkannt.
  - Die zweite Runde lief jeweils ohne Fehler.
- Testbefehle: `--ai-tab web` und `--do attach:<Datei>,aitool:<name>@k=v@…,chatdemo`. Die Umgebungsvariable `SCHEMAGPT_NO_BROWSER` verhindert, dass ein Browser aufgeht.
- Offen:
  - Bild aus der Zwischenablage einfügen (Strg+V).
  - Kompatible/lokale Anbieter haben kein Internet (dafür bräuchte es eine eigene Suchmaschine).
  - Das Symbol „Klappenantrieb“ (ETY005) hat nur die Anschlüsse 1–3; für Klemme 5 (U/MP-Bus) fehlt ein Symbol mit 4 Anschlüssen (Symbol-Editor, CAD-Kern-Plan C6).

### Schleife 18 – Agenten-Zeiger: man sieht den Agenten zeichnen (2026-11-23)

Anlass: Die viralen „Agent Cursor Swarm“-Animationen (Zeiger mit Namen, die eine Fläche gemeinsam aufbauen). Stufe 1 und 2 sind gebaut, Stufe 3 (Schwarm aus mehreren Zeigern für einen Auftrag) ist offen.

- *Ablauf* (`ai/swarm.rs`): Die Werkzeugaufrufe einer Modellantwort laufen nicht mehr auf einmal. Sie warten in einer Runde; der Zeiger des Agenten gleitet zum Ort des nächsten Aufrufs (leichter Bogen, weich abgebremst), „klickt“, und erst dann läuft der Aufruf und das Element erscheint. Lesende Werkzeuge laufen sofort. Danach geht es wie bisher weiter (`runner::after_tools`).
- *Darstellung*: Pfeil und Namensschild in Agentenfarbe; Leitungen ziehen sich entlang ihres Wegs nach; Klick-Ring; neue Symbole und Texte blitzen kurz mit einem Rahmen auf; „Zeichner denkt …“, solange das Modell am nächsten Schritt arbeitet; nach dem Auftrag blendet der Zeiger aus. Die Ansicht folgt dem Zeiger nicht. Ist sein Blatt nicht sichtbar, erscheint unten im Blatt ein Schild „Zeichner · Blatt 14“. Der Zeiger folgt `ctx_page` (auch nach `add_page`).
- *Nichts ändert sich an der Sache*: Vorschlag, Übernehmen/Verwerfen, Rückgängig und die Ergebnisse für das Modell sind dieselben wie ohne Zeiger. Wird eine Sitzung geschlossen oder zurückgesetzt, verfällt der Rest der Runde.
- *Mehrere Sitzungen gleichzeitig* = mehrere Zeiger, je Agent eine Farbe.
- *Einstellung*: Einstellungen › KI › Im Blatt › Zeiger: Aus / Kurz (Standard) / Vorführen. „Aus“ führt alles auf einmal aus wie bisher.
- *Geprüft* mit einer Vorführung ohne KI (neues Blatt „Pumpengruppe“, 30 Aufrufe: Sammelschienen, zwei Abgänge mit Sicherung und Motor, Abzweigpunkte, Texte): bei „Vorführen“ rund 16 s, danach Chat-Meldung, Vorschlag mit 70 Objekten, Zeiger ausgeblendet. Bilder zu 2,5 s / 6 s / 9 s / 11 s / 22 s angeschaut.
- Testbefehle: `--anim off|short|show`, `--agent-demo <aufrufe.json>` (Format wie `--tool-script`), `--shot-after <ms>`.
- *Schwarm (Stufe 3, gebaut am selben Tag)*: Eine Antwort wird auf bis zu drei Zeiger verteilt: der Agent (Symbole und alles andere), „Leitungen“ (`draw_wire`, `add_junction`) und „Beschriftung“ (`add_text`, `add_link`, `set_text`, `set_device_tag`). Ein Helfer kommt erst ab 3 Aufrufen seiner Art und spaltet sich vom Zeiger des Agenten ab. Die Zeiger bewegen sich gleichzeitig, *ausgeführt wird strikt in der Reihenfolge des Modells*: Wer zu früh da ist, wartet an seinem Ort. So bleiben Handles gültig. `add_page`, `delete_objects` und `move_objects` sind Schranken: Nichts danach fährt los, bevor sie gelaufen sind. Ein Helfer fährt höchstens 4 Aufrufe im Voraus los. Ergebnis mit Schwarm und mit „Aus“ verglichen: identisch (70 Objekte); Vorführung 14 s statt 16 s. Einstellung: Einstellungen › KI › Im Blatt › „Helfer-Zeiger für Leitungen und Beschriftung (Schwarm)“ (`agent_solo`), Testschalter `--solo`.
- *Echt parallele Helfer (2026-11-24, `ai/parallel.rs`)*: Neues Werkzeug `delegate` für den Agenten (Rolle „Lead“, `prompt::Role`): Er zeichnet Gemeinsames selbst (Schienen, Einspeisung) und gibt 2–4 Teile an Helfer. Jeder Helfer ist ein eigenes KI-Gespräch (`ChatSession.worker`), alle laufen gleichzeitig, jeder mit eigenem Zeiger in eigener Farbe, benannt nach seinem Teil („Pumpe 1“). Regeln: Jeder Helfer hat einen eigenen Bereich `[x0, y0, x1, y1]` im Zeichenrahmen, Bereiche dürfen sich nicht überschneiden (`parse_tasks`); Aufrufe ausserhalb und alles ausser Lesen und Hinzufügen werden abgelehnt (`check_helper_call`, `HELPER_TOOLS`). Weil nur angehängt wird, bleiben alle Handles gültig. Alle schreiben in den Vorschlag des Agenten (ein Übernehmen/Verwerfen, ein Rückgängig-Schritt). Der Agent wartet („3 Helfer zeichnen gleichzeitig …“), bekommt dann die Berichte als Ergebnis von `delegate`, zeichnet Verbindungen über Bereichsgrenzen und prüft. Tokens und Kosten der Helfer werden ihm zugerechnet, die Helfer-Sitzungen schliessen sich. Wird der Agent geschlossen oder zurückgesetzt, stoppen seine Helfer. Helfer haben kein Internet und können nicht nachfragen. Die Rolle wird beim Gesprächsstart eingefroren (`ChatSession.may_delegate`). Einstellung: Einstellungen › KI › Im Blatt › „Parallele Helfer …“ (`agent_no_parallel`, Standard ein; mehr KI-Aufrufe, höhere Kosten).
- *Geprüft ohne Modell* (`--parallel-demo <datei>`: Agent legt Blatt und Schienen an, drei Helfer zeichnen je einen Pumpenabgang aus einer Datei): drei Zeiger gleichzeitig, nach 6 s alle fertig (ein Abgang allein brauchte vorher ~7 s), 103 Objekte in einem Vorschlag, Helfer-Sitzungen geschlossen, Abschlussmeldung im Chat. Unit-Tests für Bereiche und Rechte.
- Offen:
  - Live-Test mit einem echten Modell: Nutzt es `delegate` sinnvoll (Bereiche, vollständige Aufträge)?
  - Helfer auf mehreren Blättern (heute alle auf dem Blatt des Agenten).
- *Überspringen mit Esc (2026-11-24)*: Esc, solange Zeiger unterwegs sind, lässt den Rest des laufenden Auftrags sofort erscheinen (auch die folgenden Runden des Modells); die Zeiger verschwinden, die Statuszeile sagt es. Der nächste Auftrag wird wieder gezeigt. Esc wird am Ende des Bildes ausgewertet: Ein offener Dialog oder ein Werkzeug hat seine Esc dann schon genommen. Hinweis „Esc Überspringen“ unten rechts über der Werkzeugleiste. Geprüft: Überspringen nach 4 s → sofort fertig, 70 Objekte wie ohne Zeiger. Testschalter `--skip-after <ms>`.
- *Gerätenavigator (C1 Teil 1, 2026-11-24)*: Reiter Geräte, Ansicht „AKS“ (`shell/devnavui.rs`, Daten `msproject/devnav.rs`): je AKS eine Zeile mit den Marken E (Stromlaufplan), P (Prinzip-Textgruppe), K (I/O-Kasten), A (Artikel). Klick springt hin; fehlendes P legt den nächsten Prinzip-Symbol-Dialog mit der AKS vorbelegt an (`NavState.pending_aks`, `on_symbol_placed`); Suche, Filter, Zähler. Testschalter `--nav`, `--nav-arm <AKS>`. Dialograhmen: Breite nie negativ.
  - *Platzieren aus dem Navigator (2026-11-24)*: Fehlendes E arm't das nächste Gerät des Stromlaufplans (`NavState.pending_elek`, Schalter `--nav-arm-e`): `give_pending_aks` schreibt die AKS in Text 1 des gesetzten Symbols (Teil des Undo-Schritts vom Setzen). Freie Aggregate schlagen `Anlage.Tag` vor (`NavRow.suggest`, `target_aks`).
  - *Löschen mit Rückfrage (2026-11-24)*: Rechtsklick auf die Zeile → „Darstellungen löschen …“ (`nav_delete_dialog`, `devnav::delete_representations`): Symbole im Stromlaufplan und Textgruppe im Prinzip einzeln ankreuzbar, Kästen und Aggregat bleiben, ein Undo-Schritt über `plant_edit`. Schalter `--nav-del <AKS>` (mit `--nav-del-yes` sofort).
  - *Schrank-Marke (2026-11-24)*: fünfte Marke S (`devnav::cabinet_of`, `CabRef`, `NavFilter::NoCabinet`): Gerät oder sein Hauptgerät steht in einer Schrank-Liste (`CABINET`) = ist in der Schrank-Ansicht. Klick zeigt die Ansicht (Work-Objekt), bei fehlendem S ruft er `update_cabinet` für den Ort (ein Undo-Schritt, Statuszeile nennt die Geräte; Geräte ohne Masse im Projekt lassen sich nicht zeichnen). Gefragt wird nur, wo ein Gerät einen Ort mit Schrank-Ansicht hat. Schalter `--nav-cab <AKS>`.
  - *Aggregat-Baum (2026-11-24)*: AKS-Ansicht gegliedert nach Anlage (`devnav::group_by_anlage`, `NavRow::anlage/incomplete`), Anlagenkopf einklappbar (bei Suche/Filter alles offen), Gerät mit Pfeil aufklappbar in Zeilen E/P/K/S/A mit Ort und Klick (`rep_lines`, gemeinsame `mark_go` für Marken und Zeilen). Schalter `--nav-open <AKS>`.
  - Offen: Artikel (Typ, Klemmentexte) beim Setzen aus dem Navigator, Marke für Schrank, Baum Anlage → Aggregat.
- *C2 Artikel mit Anschlussbild, Teil 1 (2026-11-24)*: `mscatalog::{Connection, Terminal, SIGNALS}` am `Product` (optional, alte Dateien unverändert), Abschnitt „Anschlussbild“ im Produkt-Dialog (`catalogedit.rs`), Prüfung in `check_product`. `msproject/articleconn.rs`: `apply` (Typ + Pin-Texte, `Applied::fits/text`), `find_product`, `products_for`, `summary`. UI `shell/devnavart.rs`: Dialog „Artikel zuweisen“ (Marke A ohne Artikel; Anderer Artikel … führt in die Eigenschaften), `set_device_type_with_article` für den Artikeltyp-Wähler im Inspektor. Navigator zählt Katalogprodukte als bekannte Artikel. Schalter `--nav-art <AKS> [--nav-art-pick <Typ> [--nav-art-yes]]`.
  - Offen: Symbol aus dem Artikel beim Setzen, Artikel tauschen mit Vorher/Nachher, ETIM-Merkmale, Zuweisen am Prinzip-Symbol.
- *C2 Teil 2: Symbol aus dem Artikel beim Setzen (2026-11-24)*: Marke E (`nav_arm_elek`): `Aggregate.product_id` → Katalogprodukt → `Connection.symbol` → `pick_symbol` (Platzierwerkzeug); `NavState.pending_product`; `give_pending_aks` schreibt AKS und ruft `articleconn::apply` (Typ + Pin-Texte), danach Auswahlwerkzeug. Hilfen `catalog_product_by_id`, Schalter `--nav-agg <AKS>=<Name>=<ProduktId>`, `--nav-e <AKS> [--nav-e-place]`.
- *C2 Teil 3: Produkt nachträglich zuweisen (2026-11-24)*: `NavRow.product`, Rechtsklick „Produkt zuweisen …“ und Zeile „Produkt“ (Zeichen ·) im aufgeklappten Gerät, Dialog `nav_product_dialog` (`ProdAssign`, `nav_product_run`): setzt `Aggregate.product_id`, optional `articleconn::apply` an allen Geräten des Aggregats (Warnung bei Pin-Abweichung), „Produkt entfernen“ lässt die Artikel an den Geräten stehen. Schalter `--nav-prod <AKS> [--nav-prod-pick <Id>] [--nav-prod-yes]`.
- *C2 Teil 4: Artikel tauschen mit Vorher/Nachher (2026-11-24)*: `articleconn::{plan, SwapPlan, Row, swap, pin_texts, sign_of, typ_of}`; Dialog `nav_article_dialog` zeigt je Änderung `von → nach` (unveränderte Zeilen ausgeblendet), Pins, Warnungen und Häkchen für Symbol tauschen / Produkt beim Aggregat; `nav_article_apply` über `plant_edit` (ein Undo-Schritt). Marke A öffnet jetzt immer diesen Dialog (Tausch oder Zuweisen). Schalter `--nav-art-old <Typ>`.
- *C2 Teil 5: Zuweisen am Prinzip-Symbol (2026-11-24)*: `articleconn::as_articles` macht Katalogprodukte zu Artikeln (Gruppe `katalog:<id>`, Felder Signal/Speisung/VA/Messbereich/Artikel-Nr/Daten); `App::text_articles` (zwischengespeichert nach Artikeldateien + Katalogstand) speist Beschriftungen, Textgruppen und Navigator; `princlabel::values_for` nimmt das Produkt des Aggregats (`product_id`), der Artikel am Gerät geht vor. Einstiege: Knopf „Produkt zuweisen …“ im Texte-Reiter, Zeile „Produkt“ im Prinzip-Dialog (`open_product_assign_for_aks`). `values_for` setzt `typ` nur noch, wenn eins da ist.
- *C2 Teil 6: ETIM (2026-11-24)*: `mscatalog/etim.rs` (`parse_bmecat` mit roxmltree, `EtimArticle`, `EtimMap`/`Rule`/`Target`, `fill`, `Product::fill_from_etim`, `unit_text`), `Product.features: Vec<EtimFeature>`; `shell/catalogetim.rs`: Dialoge „ETIM-Zuordnung“ (`EtimMapEd`) und „BMEcat einlesen“ (`BmeEd`, Typ muss gewählt werden, neue als Entwurf, bestehende nur ergänzt), Abschnitt „ETIM-Merkmale“ mit „Zuordnen“ und „Aus ETIM vorbelegen“ im Produkt-Dialog. Schalter `--bme <Datei> [--bme-type <Id>] [--bme-yes]`, `--etim-map`. Die Zuordnung ist Firmendaten, keine eingebauten EF-Nummern.
  - Offen: ETIM-Wörterbuch (Merkmalsnamen, Wertecodes) einlesen, Zuordnung je Klasse vorschlagen.
- *Prinzipschema E4, Teil 1 (2026-11-24, gemeinsam mit der Sitzung für Zeichenfläche/Symbolreiter)*: Aufteilung: Zeichenfläche (Rohrwerkzeug, Einrasten, Fliesspfeile, Medien-Chips, Symbolreiter) dort; Blattart, Medientabelle, Rohrnetz, Prüfungen hier.
  - *Blattart*: `Session::is_principle_sheet(page)` (msformat/session/nets.rs: Wahl in `sheet_kind_override`, sonst Blatttitel mit „Prinzip“, sonst ≥2 kind-lose Symb und mehr als Geräte); `msproject::sheetkind` (`SheetKind{Auto,Electrical,Principle}`, Sidecar `KProject.sheet_kinds`, `is_principle`, `set_kind`, `apply` mit jedem `KProject::apply`). `potentials()` gibt Prinzipblättern einen leeren Graph (damit auch Leitungslisten, Datenpunkte, Kanaltexte sie auslassen), `check_connections()` und die Leitungsbreite der Norm-Prüfung (`standard.rs`) überspringen sie. Blattliste: Rechtsklick „Blattart“, „· Prinzip“ hinter dem Titel (`App::set_sheet_kind`).
  - *Medientabelle*: `msproject/media.rs` (Sitzung Zeichenfläche) um `MediaTable` erweitert (`<Firma>/Medien.json`, ohne Datei das Preset `MEDIA`; `problems()` für gleiche Optik, doppelte Namen, <1 pt, Strich 5_3); Dialog „Medien“ (`sheet/mediaedit.rs`, Befehlssuche „Medien bearbeiten“, Knopf in der Medium-Leiste); `App::media_table()`.
  - *Rohrnetz* `msproject/pgraph.rs`: aus dem Blatt abgeleitet, nichts gespeichert: Rohrabschnitte (Linien, die sich berühren, auch T-Abzweige und Punkte), Medium je Linie aus Farbe/Breite/Strich, Anschlusspunkte (`sPnt`) mit Namen aus `ports.json`, freie Anschlüsse, offene Enden. Befunde: verschiedene Medien in einem Strang (Fehler), Rohr ohne Medium an einem Anschluss, Anschluss „Vorlauf“/„Zuluft“ an Rohr der anderen Art, Rohr endet im Leeren, Anschluss ohne Rohr (Hinweis). „Verbindungen prüfen“ nimmt die Rohrnetze der Prinzipblätter mit (Text „Rohrnetz: …“). Schalter `--prinz-demo`.
  - Offen: Datenpunkt-Kreise aus dem Modell, Fliessrichtung im Netz (Pfeile baut die andere Sitzung), Typicals, Ziehen aus dem Katalog, HMI-Paket, Prüfung der Rohrnetz-Zuordnung zum Aggregat (welches Aggregat hängt an welchem Strang).
  - *Datenpunkt-Kreise (E4 Teil 2, 2026-11-24)*: `msproject/dpmarks.rs`: je Soll-Datenpunkt des Aggregats (`AggregateType::expected_points` für die Parameter des Aggregats, Codes `A01 B01 S01 X01 Y01`) ein Oval mit Code unter dem Prinzip-Symbol (4 je Zeile). Der Plan merkt sich nur Blatt, Symbol, AKS und die Codes (`PlantModel.dp_marks`); die Lage ist eine Funktion von Symbolrahmen und Index. `follow`: Symbol verschoben → Kreise ziehen mit; Datenpunkte geändert → Gruppe neu in Reihenfolge; Kreis von Hand verschoben/gelöscht → nicht mehr nachgeführt (Hinweis); unbekannte Datenpunkte löschen nie. Beim Beschriften (`princ_create`) werden sie angelegt (Einstellung „Datenpunkt-Kreise beim Beschriften anlegen“, `SheetSettings.dp_marks_off`), Prüfen → Texte: „Datenpunkte zeigen/ausblenden“. Nachgeführt in `chan_follow`. Offen: Farbe nach Soll/Ist (Kanal vergeben?), Fähnchen mit Namen.
  - *Rohrnetz Teil 2 + Typical + Textgruppe ohne Dialog (E4 Teil 3, 2026-11-24)*: `pgraph`: Fliesspfeile (`pipearrow`) geben die Richtung (`Arrow`, `PNet.arrows`), Befunde: Pfeil von „Saug/Eintritt“ weg bzw. zu „Druck/Austritt“ hin, Pfeile eines unverzweigten Strangs gegeneinander, Pfeil auf keinem Rohr; `check_model(graph, plant)`: Aggregat ohne Rohranschluss, Pumpe mit verschiedenen Medienarten an den Anschlüssen (in „Verbindungen prüfen“ eingebunden). `msproject/typical.rs` + `shell/typicalui.rs`: Typical als Daten (`Typical{parts,pipes,notes}`), `place` setzt Firmensymbole, Rohre (`pipearrow::route_pipe`, Ortho), Pfeile und Kürzel, legt die Aggregate im Modell an (nächste freie Nummern, Katalogtyp), Textgruppe und Datenpunkt-Kreise; erstes Typical „Heizgruppe gemischt“ (Beimischschaltung mit Dreiwegventil, Pumpe, Rückschlagventil, Absperrungen, Bypass); Dialog „Typical einfügen“ (Befehlssuche), ein Undo-Schritt, Ergebnis ausgewählt; Schalter `--typical L01`. Textgruppe beim Setzen ohne Dialog: Platzhalter „AKS?“ + Symbolname (`princlabel::create_placeholder`, leere AKS, wird von `princ_create` ersetzt), `Side::Above`, `clear_of_pipes` (Text nie auf einem Anschluss), Verweis „→ 12.3“ (`{verweis.elektro}`, in der Standardvorlage) und `{verweis.prinzip}` für die Beschriftungsvorlagen (`label_report_with`).
  - Offen: weitere Typicals (Lüftungsgerät Zu/Ab mit WRG, Kesselanlage) auf den neuen FHP016+ der anderen Sitzung, Typical am Mauszeiger setzen statt fester Stelle, Zuordnung Strang ↔ Aggregat für die Fühlerrolle (VL nach Mischpunkt), HMI-Paket, Ziehen aus dem Katalog.
  - *Weitere Typicals (E4 Teil 4, 2026-11-24)* auf den neuen Symbolen FHP016–043 der anderen Sitzung: „Lüftungsgerät Zu-/Abluft mit WRG“ (Klappen, Filter, Plattenwärmetauscher FHP013, Lufterhitzer FHP032 mit Heizwasser, Ventilatoren, Temperaturfühler) und „Kessel mit Pufferspeicher“ (Heizkessel FHP016, Pumpe, Pufferspeicher FHP018, Ausdehnungsgefäss, Sicherheitsventil, Wärmezähler, Fühler). `Part.side` (Seite der Textgruppe je Teil, Fühler: oben); Textgruppe über einem Symbol stapelt nach oben (erste Zeile am Symbol, leere Zeilen am fernen Ende ohne Lücke). Test `every_typical_makes_a_clean_network` setzt jedes Typical auf ein Blatt und prüft Rohrnetz (je Strang ein Medium, keine freien Anschlüsse ausser dem Auslauf des Sicherheitsventils, Pfeile auf Rohren und einig) und Abgleich mit dem Modell. Am gerenderten Blatt geprüft (`msformat --example render`).
  - *Typical am Zeiger (E4 Teil 5, 2026-11-24)*: Dialog „Typical einfügen“ → „Platzieren“: eine Vorschau (Symbole und Rohre in Grün, `typical::preview`) hängt mit ihrer Mitte am Zeiger, Raster-Fang (`App::snap`), Klick setzt sie ab (ein Undo-Schritt, danach ausgewählt), Esc/Rechtsklick bricht ab. `ViewState.typical_place` (state.rs), Zweig in `sheet/sheetview.rs` und Esc in `app/shortcuts.rs` (additiv, wie Feldabgang/Baustein), Werkzeug `App::typical_tool` in `shell/typicalui.rs`. Schalter `--typical-click <id>@<Anlage>@x,y`.

  - *Datenpunkt-Kreise und Drehen (2026-11-24)*: `DpMarks.frame` merkt den Rahmen des Symbols (relativ zum Einfügepunkt); wird das Symbol gedreht oder gespiegelt (`Session::rotate_symbols`, andere Sitzung), setzt `dpmarks::follow` die Kreise um den neuen Rahmen neu, statt die Nachführung aufzugeben. Die Textgruppe bleibt, wo sie ist (Lage relativ zum Einfügepunkt) und wird nicht neu ausgerichtet.
