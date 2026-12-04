#!/usr/bin/env bash
# UX-Prüfstand (docs/ux-analyse-plan.md, Etappe 0).
#
# Fotografiert die wichtigsten Zustände von msedit in mehreren Fenstergrössen und
# Themes und legt je Grösse einen Kontaktbogen an. Arbeitet nur mit einer Kopie des
# Beispielprojekts. Die echten Einstellungen (%APPDATA%\Schema-Editor\data\app.ron)
# werden vorher gesichert und am Ende byte-genau zurückgespielt, auch bei Abbruch.
#
# Aufruf (aus kloxy-rs):
#   tools/ux-shots.sh [Ausgabeordner] [Grössen] [Themes]
#   tools/ux-shots.sh                               # alles, Ausgabe target/ux-shots
#   tools/ux-shots.sh target/ux-shots "1024x640" "light"
#
# Voraussetzung: cargo build --release -p msedit (oder EXE=… setzen).

set -u
cd "$(dirname "$0")/.."
OUT="${1:-target/ux-shots}"
SIZES="${2:-1024x640 1280x720 1440x900 1920x1080}"
THEMES="${3:-light dark}"
EXE="${EXE:-target/release/msedit.exe}"
PROJECT_SRC="${PROJECT_SRC:-../projekte/Schema_A3.ewf}"

[ -x "$EXE" ] || { echo "msedit fehlt: $EXE (cargo build --release -p msedit)"; exit 1; }
[ -d "$PROJECT_SRC" ] || { echo "Beispielprojekt fehlt: $PROJECT_SRC"; exit 1; }

RON="$APPDATA/Schema-Editor/data/app.ron"
WORK="$(mktemp -d)"
BACKUP="$WORK/app.ron.bak"
[ -f "$RON" ] && cp "$RON" "$BACKUP"
restore() {
    if [ -f "$BACKUP" ]; then cp "$BACKUP" "$RON"; fi
    rm -rf "$WORK"
}
trap restore EXIT INT TERM

cp -r "$PROJECT_SRC" "$WORK/"
PROJECT="$WORK/$(basename "$PROJECT_SRC")"
mkdir -p "$OUT"

# Zustände: Name | Schalter
STATES=(
  "01-start|--ribbon 0 --right ki --tab pages --page 11"
  "02-objekt|--ribbon 1 --right props --tab devices --page 11 --select-first-device"
  "03-blatt|--ribbon 2 --right check --tab layers --page 12 --check"
  "04-projekt|--ribbon 3 --right rev --tab symbols --page 11"
  "05-listen|--ribbon 4 --right ki --tab pages --page 11"
  "06-ansicht|--ribbon 5 --right props --tab pages --page 11"
  "07-ki|--ribbon 6 --right ki --tab pages --page 11"
  "08-eingeklappt|--collapse --page 11"
  "09-dialog|--ribbon 0 --page 11 --gallery"
  "10-palette|--ribbon 0 --page 11 --palette"
  "11-einst-darstellung|--ribbon 0 --page 11 --settings look"
  "12-einst-zeichnen|--ribbon 0 --page 11 --settings draw"
  "13-einst-ordner|--ribbon 0 --page 11 --settings folders"
  "14-einst-ki|--ribbon 0 --page 11 --settings ai"
  "15-einst-tasten|--ribbon 0 --page 11 --settings keys"
)

for size in $SIZES; do
  for theme in $THEMES; do
    for st in "${STATES[@]}"; do
      name="${st%%|*}"; flags="${st#*|}"
      file="$OUT/${size}-${theme}-${name}.png"
      # shellcheck disable=SC2086
      timeout 60 "$EXE" "$PROJECT" --size "$size" --theme "$theme" --screenshot "$file" $flags >/dev/null 2>&1
      [ -f "$file" ] && echo "ok  $file" || echo "FEHLT $file"
    done
  done
done

# Kontaktbogen je Grösse und Theme (Pillow, falls vorhanden)
python - "$OUT" <<'EOF' || echo "(kein Kontaktbogen: Python/Pillow fehlt)"
import sys, glob, os
from PIL import Image, ImageDraw
out = sys.argv[1]
groups = {}
for f in sorted(glob.glob(os.path.join(out, "*-*-*.png"))):
    b = os.path.basename(f)
    if b.startswith("sheet-"):
        continue
    size, theme = b.split("-")[0], b.split("-")[1]
    groups.setdefault((size, theme), []).append(f)
for (size, theme), files in groups.items():
    ims = [Image.open(f).convert("RGB") for f in files]
    w = 720
    thumbs = [im.resize((w, int(im.height * w / im.width))) for im in ims]
    cols = 2
    rows = (len(thumbs) + cols - 1) // cols
    th = max(t.height for t in thumbs) + 28
    sheet = Image.new("RGB", (cols * (w + 16) + 16, rows * th + 16), "white")
    d = ImageDraw.Draw(sheet)
    for i, (t, f) in enumerate(zip(thumbs, files)):
        x, y = 16 + (i % cols) * (w + 16), 16 + (i // cols) * th
        d.text((x, y), os.path.basename(f), fill="black")
        sheet.paste(t, (x, y + 18))
    p = os.path.join(out, f"sheet-{size}-{theme}.png")
    sheet.save(p)
    print("Kontaktbogen", p)
EOF
