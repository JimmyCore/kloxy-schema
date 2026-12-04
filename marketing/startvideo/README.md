# Startvideo der Webseite

Motion-Video für den Start von kloxy.ai (rund 51 s, 1920×1080, ohne Ton), Webfassung in `website/src/assets/start/`.

Ein Eingabefeld, ein Auftrag wird getippt, das Feld öffnet sich zum Programmfenster. Darin laufen **echte Aufnahmen aus dem
Programm** (keine nachgezeichnete Oberfläche), links die Titel der Kapitel: KI-Agent, Typicals, Pakete, Verweise, Simulation.
Der getippte Auftrag ist wörtlich der, den die KI in der ersten Aufnahme abarbeitet (Szene 10 im Drehbuch).

Alle Aufnahmen verwenden nur eigene Symbole (Bibliothek «Firma Elektro», eigene Prinzip- und SPS-Symbole).

| Datei | Inhalt |
| --- | --- |
| `video.html` | die Animation; Kapitel, Zeiten und Tempo in `KAP` |
| `clips/` | Aufnahmen (jedes Bild ein Schlüsselbild, damit das Suchen genau ist); Zwischenstand, gross |
| `render.mjs` | rendert Bild für Bild über Chrome (wartet, bis jedes Videobild gesucht ist) und ffmpeg |
| `video-skizze.html` | frühere, nachgezeichnete Fassung: **nicht verwenden**, sie zeigt nicht das echte Programm |
| `fonts/` | Geist und Geist Mono (SIL Open Font License) |

## Neu machen

1. Aufnahmen drehen: `marketing/demo-aufnahmen/eigene.sh` (Programm einsetzen, Beispielprojekt, Zwischenstände,
   Symbolprüfung), dann `node szene1.mjs s1`, `szene2`, `szene3`, `szene5`, `szene10` (KI-Auftrag, kostet einen Auftrag).
2. Zusammensetzen: `node compose.mjs s10 s10.mp4` usw., dann je Clip
   `ffmpeg -i s10.mp4 -vf scale=1600:1000 -c:v libx264 -crf 17 -g 1 -an clips/ki.mp4` (anlage = s1, pakete = s2,
   verweis = s3, sim = s5).
3. Rendern: `node render.mjs --ffmpeg <ffmpeg.exe> --fps 30 --out build/start_echt.mp4`
4. Webfassung: `ffmpeg -i build/start_echt.mp4 -c:v libx264 -preset slower -crf 24 -an -movflags +faststart
   website/src/assets/start/start.mp4`, Vorschaubild bei 11,9 s als `start.webp`.

Auf der Webseite steht darunter «Aufnahmen aus dem Programm, Wartezeiten gekürzt.» und ein Knopf zum Anhalten.
