#!/bin/sh
# Webfassung eines Videos: web.sh <quelle.mp4> <ziel-name>  -> website/src/assets/demo/<name>.mp4 und .webp (Vorschau = Schlussbild mit dem Ergebnis)
FF="C:/Users/andrin.witschi/AppData/Roaming/Python/Python311/site-packages/imageio_ffmpeg/binaries/ffmpeg-win-x86_64-v9.0.2.exe"
D=/c/Users/andrin.witschi/Desktop/ki-eplanung/website/src/assets/demo; mkdir -p $D
"$FF" -y -loglevel error -i "$1" -vf "scale=1600:1000:flags=lanczos" -c:v libx264 -preset slower -crf 25 -tune animation -pix_fmt yuv420p -g 120 -color_primaries bt709 -color_trc bt709 -colorspace bt709 -movflags +faststart -an "$D/$2.mp4"
"$FF" -y -loglevel error -sseof -0.4 -i "$1" -frames:v 1 -vf "scale=1600:1000:flags=lanczos" "poster-$2.png"
node -e 'require("C:/Users/andrin.witschi/Desktop/ki-eplanung/website/node_modules/sharp")(process.argv[1]).webp({quality:82}).toFile(process.argv[2]).then(()=>0)' "poster-$2.png" "$D/$2.webp"
ls -la "$D/$2.mp4" "$D/$2.webp"
