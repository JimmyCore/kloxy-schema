#!/bin/sh
# nach dem Build: Programm einsetzen, Szene 6 und die breiteren Szenen 1, 2, 3, 5 drehen, zusammensetzen, Webfassung
S=/c/Users/ANDRIN~1.WIT/AppData/Local/Temp/claude/f593cf91cd78d559/100b2bcc-1bc2-4ea9-9a37-ff8baabc0c0b/scratchpad
cd $S/rec
node -e "import('./instanz.mjs').then(m=>m.beende())"
cp $S/target/release/msdesk.exe $S/app/bin/msdesk.exe || exit 1
node szene6.mjs s6 > s6.log 2>&1; tail -4 s6.log
for n in 1 2 3 5; do node szene$n.mjs s$n > s$n.log 2>&1; tail -1 s$n.log; done
node compose.mjs s6 s6.mp4 > /dev/null 2>&1 && ./web.sh s6.mp4 schritte > /dev/null && echo "fertig schritte"
for p in "s1 anlage" "s2 abgang" "s3 kette" "s5 strom"; do set -- $p; BREIT=0.4 node compose.mjs $1 $1.mp4 > /dev/null 2>&1 && ./web.sh $1.mp4 $2 > /dev/null && echo "fertig $2"; done
