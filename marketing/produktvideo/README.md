# kloxy.ai – Produktvideo (Motion Ad)

50 s · 1920×1080 · 60 fps · Deutsch · mit Musik und Sounddesign

| Datei | Inhalt |
|---|---|
| `kloxy.ai-Produktvideo.mp4` | fertiges Video mit Ton |
| `kloxy.ai-Produktvideo-ohne-Ton.mp4` | gleiches Video ohne Ton (für eigene Musik/Sprecher) |
| `video.html` | die ganze Animation; jede Eigenschaft hängt nur von der Zeit `t` ab |
| `render.mjs` | rendert `video.html` Bild für Bild über Chrome (headless) und ffmpeg |
| `audio.py` | erzeugt Musik (120 BPM, A-Moll) und Sounddesign aus `build/cues.json` |

## Ablauf (Storyboard)

| Zeit | Szene |
|---|---|
| 0–6 s | Intro: «Zeichnen. Verbinden. Prüfen. Mit KI.» → Logo |
| 6–8 s | App öffnet sich (3D) |
| 8–23 s | Zeichnen: Netz, Pakete, Verbinden (C), Leitung 90°/45°, Ordnen, Reihe (Strg ⇧ D), Schema einschalten |
| 23–25 s | «Keine Lust zu zeichnen? Sag es der KI.» |
| 25–35 s | KI-Assistent: Agenten, Auftrag tippen, Zeichner setzt Wendestarter als grünen Vorschlag, Konsistenzprüfung, Übernehmen |
| 35–40 s | Sprachassistent: Listen-Agent aktualisiert Klemmenplan und Stückliste |
| 40–41 s | Modelle: Claude, GPT oder eigener Server |
| 41–45 s | «Die KI schlägt vor. Du entscheidest.» |
| 45–50 s | Schluss: Logo, Claim, schemagpt.ch |

## Ändern und neu rendern

Texte, Zeiten und Kamerafahrten stehen in `video.html` (`CAPS`, `CAM`, `CUR`, `KEYS`, Texte im Markup).

```powershell
node render.mjs --serve                       # Vorschau im Browser: http://127.0.0.1:8123/video.html
node render.mjs --stills 12.5,30              # Einzelbilder nach build/stills
node render.mjs --ffmpeg <pfad\ffmpeg.exe> --fps 60 --out build/video_60.mp4
python audio.py                               # Ton nach build/audio.wav (braucht numpy + scipy)
<ffmpeg> -i build/video_60.mp4 -i build/audio.wav -c:v copy -c:a aac -b:a 192k -shortest -movflags +faststart kloxy.ai-Produktvideo.mp4
```

ffmpeg z. B. über `pip install imageio-ffmpeg`. Chrome wird unter `C:/Program Files/Google/Chrome/Application/chrome.exe` erwartet (`--chrome` ändert den Pfad).

Schriften: Barlow und Fira Mono (OFL, Lizenztexte in `fonts/`). Das Logo-Zeichen (S als Leitung) ist ein Platzhalter.
