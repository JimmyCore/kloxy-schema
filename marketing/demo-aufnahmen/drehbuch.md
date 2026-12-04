# Drehbuch Demo-Abschnitt: «Ein Klick, ein Stromkreis»

Stand 3. Dezember 2026. Ersetzt die vier Clips «Heizgruppe, Stromkreis, KI, Ausgabe».

## Was der Zuschauer mitnehmen soll

Ein Zeichner, der seit Jahren mit einem gewohnten CAD arbeitet, soll in einer Minute sehen: Hier setze ich ganze Blöcke,
keine Linien. Linien ziehen und Symbole einzeln verbinden kann jedes CAD, das zeigen wir nicht. Jede Szene zeigt
einen Klick und ein grosses Ergebnis.

## Regeln für alle Szenen

- **Sofort mitten drin.** Die Kamera steht in der ersten Sekunde schon am Ort der Handlung, keine Anfahrt über leere Oberfläche.
- **Klein klicken, gross zeigen.** Nah am Klick, dann fährt die Kamera zurück und das Ergebnis füllt das Bild.
- **Eine Aussage pro Szene**, 8 bis 14 Sekunden. Wiederholungen (zweiter, dritter Abgang) laufen schneller.
- **Ruhige Kamera, breit**: in den grossen Demo-Videos höchstens 1,25-fach (Zusammensetzen mit `BREIT=0.4`), damit das
  Ergebnis im Zusammenhang sichtbar bleibt. Weiche Fahrten, kein Wackeln. Der Pfeil ist nur da, wo geklickt wird.
- **Alles echt**, ein durchgehendes Projekt, Raster an, Farbschema Standard. Nur Wartezeit wird gerafft.
- **Text steht auf der Webseite**, nicht im Video: Titel und ein Satz je Szene, gestochen scharf und übersetzbar.

## Beispielprojekt «Mehrzweckhalle Nord»

Eigenes Projekt nur für die Aufnahmen, mit eigenem Formular (kloxy.ai A3 Band 1–8), Projekt E-2026-07, Anlage =L01
«Lüftung Halle», Ort +TZ01, Kennzeichen nach Blatt und Pfad (-102M2).

| Blatt | Inhalt | Stand vor den Aufnahmen |
|---|---|---|
| 1 | Deckblatt | fertig |
| 100 | Prinzipschema | leer |
| 101 | Einspeisung 3×400 V | aus Firmenvorlage, fertig |
| 102 | Leistungsteil Ventilatoren | leer |
| 103 | SPS-Station | aus Firmenvorlage, fertig |
| 104 | Feldgeräte | leer |
| 105 | Sicherheitskette | leer |

Jede Szene startet aus einem gespeicherten Zwischenstand. So lässt sich jede Szene einzeln neu drehen.

## Szene 1: «Die Anlage auf einen Klick»

- **Aussage:** Ein Lüftungsgerät mit Wärmerückgewinnung steht in Sekunden im Prinzipschema, mit allen Aggregaten beschriftet.
- **Ablauf:** Menüband «Typical», im Dialog «Lüftungsgerät Zu-/Abluft mit WRG», Anlage L01, «Mit Maus setzen», ein Klick in
  die Blattmitte. Klappen, Ventilatoren, Register, Fühler und Rohre erscheinen.
- **Kamera:** nah am Menüband, dann am Dialog. Beim Setzen fährt sie aufs Blatt und beim Erscheinen zurück, bis die
  ganze Anlage im Bild ist. Kurzer Blick auf die Liste «Aggregate» links (sechs neue Einträge).
- **Dauer:** etwa 11 s.

## Szene 2: «Der Motorabgang auf einen Klick»

- **Aussage:** Ein Klick setzt einen kompletten Motorabgang: Sammelschienen, Motorschutz, Klemmen, Motor, fertig verdrahtet
  und richtig gekennzeichnet.
- **Ablauf:** Blatt 102 leer. «Paket», «Motorabgang 3~», Klick links: Schienen L1 bis PE mit Verweis auf die Einspeisung
  und der erste Abgang erscheinen. Zweiter und dritter Klick, schneller. Kennzeichen -102Q2, -102M2 folgen dem Pfad von selbst.
- **Kamera:** nah am ersten Klick, dann zurück auf das ganze Blatt mit drei Abgängen.
- **Dauer:** etwa 10 s.

## Szene 3: «Das Feldgerät auf einen Klick»

- **Aussage:** Was im Prinzipschema steht, kommt mit einem Klick ins Elektroschema, mit Klemmen, Kabel, Gerät, Texten und Verweis.
- **Ablauf:** Blatt 104 leer, links «Zu platzieren» mit den offenen Geräten aus der Anlage. Klick auf «L01.TF02
  Aussenlufttemperatur», Klick ins Blatt: Klemmen, Kabel und Fühler PT100 mit Anlage, Funktion und AKS. Der zweite Fühler
  schneller. Zum Schluss Strg+Klick auf den Fühler: Sprung ins Prinzipschema, dort steht «-104R2 /104.2».
- **Hinweis:** Das allgemeine Symbol «Fühler» der Bibliothek legt Anlagentext und Kennzeichen übereinander, darum PT100.
  Klappen bleiben weg, bis es ein Klappenantrieb-Symbol mit Anschlüssen in einer Reihe gibt (heute nur «Magnetventil»).
- **Kamera:** auf der Liste links, dann am Klickpunkt, zurück auf die Reihe der Abgänge, Sprung ins Prinzip nah am Fühler.
- **Dauer:** etwa 14 s.

## Szene 4: «Die Sicherheitskette nach Auftrag»

- **Aussage:** Eine Beschreibung in normaler Sprache genügt. Die KI zeichnet, der Zeichner entscheidet.
- **Ablauf:** Blatt 105 leer, rechts die KI. Auftrag tippen: Sicherheitskette mit Frostschutz, Rauchmelder und Not-Aus
  vor die Relaisspule, gespeist mit 24 V AC über Klemmen. Die KI arbeitet (gerafft), der Vorschlag erscheint grün im Blatt.
  «Übernehmen».
- **Kamera:** nah am Eingabefeld, beim Arbeiten Gesamtansicht, dann auf den grünen Vorschlag, zum Schluss «Übernehmen».
- **Dauer:** etwa 13 s. Kostenzeile nie im Bild.

## Szene 5: «Das Schema unter Spannung»

- **Aussage:** Das Schema lässt sich einschalten. Fehler zeigen sich vor dem Bau, nicht bei der Inbetriebnahme.
- **Ablauf:** Blatt 102, «Schema einschalten»: Leitungen färben sich nach Phase, die Motoren laufen. Klick auf den
  Schaltgriff des Motorschutzes -102Q4: der Abgang wird spannungslos, der Motor steht. Wieder einschalten.
- **Kamera:** Gesamtansicht beim Einschalten, nah am Klick, zurück auf das ganze Blatt.
- **Dauer:** etwa 10 s.

## Abschnitt «Versionen»: Szenen 6 bis 9 (nicht im Demo-Abschnitt)

Vier Kapitel zum Revisionsbaum, je eine Aufnahme: übernehmen, verwerfen, zurückholen, festhalten. Alle starten aus Stand 3
(Blatt 102, unten der Reiter «Versionen»), Bühne und Kamera-Ausschnitte in `baumbuehne.mjs`. Jede Szene endet auf dem Baum
(das Schlussbild ist das Vorschaubild).

## Szene 6: «Vorschlag übernehmen»

- **Aussage:** Die KI arbeitet offen. Jeder Schritt steht im Verlauf, der Zeichner entscheidet, und jede Entscheidung
  steht im Revisionsbaum wie bei Git.
- **Abgrenzung zu Szene 4:** kein Tippen, kein neuer Stromkreis. Der Auftrag steht schon im Feld, die Szene beginnt mit
  Senden. Gezeigt werden Verlauf, Entscheidung und Baum, nicht das Zeichnen.
- **Ablauf:** Blatt 102 (drei Motorabgänge), rechts die KI, unten der Reiter «Versionen» mit der Geschichte des Projekts:
  Formular, Lüftungsgerät, Motorabgänge, ein Zweig «Variante Elektro-Nachheizung» (verworfen durch Zurückholen),
  Temperaturfühler. Auftrag: Klemmen nummerieren, Leiternummern schreiben, Verbindungen und Firmenstandard prüfen.
  Senden, die Schritte laufen ein (gerafft), der Vorschlag erscheint grün. Schritte aufklappen, «Übernehmen». Oben im Baum
  erscheint die Version der KI mit Titel des Auftrags und der Marke «aktuell».
- **Kamera:** nah an der KI-Spalte (der Abschnitt zeigt das Video in einer halben Spalte, die Schrift muss lesbar
  bleiben), beim Vorschlag kurz aufs Blatt, zum Schluss auf den Baum.
- **Dauer:** etwa 14 s, läuft auf der Webseite in Schleife.

## Szene 7: «Vorschlag verwerfen»

- **Aussage:** Was nicht passt, wird verworfen. Das Schema bleibt exakt, wie es war, der Vorschlag bleibt als
  gestrichelter Seitenzweig im Baum.
- **Ablauf:** echter KI-Auftrag (steht schon im Feld): vierter Motorabgang für die Umwälzpumpe auf Blatt 102. Senden,
  gerafft, der Vorschlag grün im Blatt, «Verwerfen», das Blatt wie vorher, oben im Baum der Seitenzweig «(verworfen)».
- **Dauer:** etwa 17 s.

## Szene 8: «Stand zurückholen»

- **Aussage:** Jede Version lässt sich zurückholen, auch eine aufgegebene Variante. Wer weiterarbeitet, beginnt einen Zweig.
- **Ablauf:** im Baum «Variante Elektro-Nachheizung» wählen, «Zurückholen», auf Blatt 102 steht wieder der
  Heizungsabgang, im Baum wandert «aktuell» auf den Zweig. Kein KI-Auftrag.
- **Dauer:** etwa 10 s.

## Szene 9: «Stand festhalten»

- **Aussage:** Eigene Schritte hält man mit einem Satz fest.
- **Ablauf:** vor der Aufnahme ein vierter Abgang auf Blatt 102 (noch nicht festgehalten). Im Feld «Was hat sich
  geändert?» den Satz «Abgang Umwälzpumpe ergänzt» tippen, «Festhalten», die Version steht oben mit «aktuell».
- **Dauer:** etwa 10 s.

## Für alle Aufnahmen

- Befunde-Anzeige und KI-Kostenzeile sind in der Testinstanz ausgeblendet (das Beispielprojekt ist absichtlich unfertig).
- Werkzeug: `staende.mjs` baut die Zwischenstände samt Versionen (Revisionsbaum), `szene1.mjs` bis `szene9.mjs` drehen, `compose.mjs` setzt zusammen
  (das Programm füllt das Bild; Rahmen und Ecken macht die Webseite), `web.sh` erzeugt die Webfassung.

## Webseite

- **Titel:** «Ein Klick, ein Stromkreis.» Zweite Zeile: «Fertig verdrahtet.» (keine Zahl im Titel)
- **Kapitel:** ein Wort je Kapitel (Anlage, Motorabgang, Feldgerät, KI-Auftrag, Simulation), darunter ein kurzer Satz.
- **Layout:** grosser Videorahmen, darunter fünf Kapitel als Reiter mit Fortschrittslinie. Beim Scrollen bleibt der
  Abschnitt stehen, bis alle Kapitel durch sind. Je Kapitel ein Titel und ein Satz, keine Nummern.
- **Nicht zeigen:** Kostenzeile der KI, fremde Firmennamen, Schema_A3.
