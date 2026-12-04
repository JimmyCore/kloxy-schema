#!/bin/sh
# Neu drehen mit eigenen Symbolen (Firma Elektro): Programm einsetzen, Beispielprojekt und Zwischenstände neu bauen,
# Symbolbestand prüfen (kein fremdes Symbol), dann die Szenen für das Startvideo.
S=/c/Users/ANDRIN~1.WIT/AppData/Local/Temp/claude/f593cf91cd78d559/100b2bcc-1bc2-4ea9-9a37-ff8baabc0c0b/scratchpad
R=/c/Users/andrin.witschi/Desktop/ki-eplanung/macschema-rs
cd $S/rec
node -e "import('./instanz.mjs').then(m=>m.beende())"
cp $S/target/release/msdesk.exe $S/app/bin/msdesk.exe || exit 1
node p2.mjs > p2.log 2>&1; tail -3 p2.log
node staende.mjs > staende.log 2>&1; tail -2 staende.log
echo "--- Symbole Stand 3 (nur FE, FH, SP erlaubt):"
(cd $R && CARGO_TARGET_DIR=$S/target cargo run -q -j 2 -p msformat --example symbestand -- "$(cygpath -w $S/rec/stand/3/Mehrzweckhalle_Nord.ewf)") | awk '{print substr($2,1,2)}' | sort | uniq -c
