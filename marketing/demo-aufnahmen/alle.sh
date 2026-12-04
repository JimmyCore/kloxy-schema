#!/bin/sh
# Neu drehen: Zwischenstände (mit Versionen), Szenen 6 und 7 (KI), 8, 9, Szenen 1, 2, 3, 5 breiter; zusammensetzen und Webfassung.
cd "$(dirname "$0")"
set -x
node staende.mjs || exit 1
node szene6.mjs s6 > s6.log 2>&1; tail -5 s6.log
for n in 7 8 9; do node szene$n.mjs s$n > s$n.log 2>&1; tail -2 s$n.log; done
for n in 1 2 3 5; do node szene$n.mjs s$n > s$n.log 2>&1; tail -2 s$n.log; done
for p in "s1 anlage" "s2 abgang" "s3 kette" "s5 strom"; do set -- $p; BREIT=0.4 node compose.mjs $1 $1.mp4 > /dev/null 2>&1 && ./web.sh $1.mp4 $2 > /dev/null && echo "fertig $2"; done
node compose.mjs s6 s6.mp4 > /dev/null 2>&1 && ./web.sh s6.mp4 schritte > /dev/null && echo "fertig schritte"
for p in "s7 verwerfen" "s8 zurueckholen" "s9 festhalten"; do set -- $p; node compose.mjs $1 $1.mp4 > /dev/null 2>&1 && ./web.sh $1.mp4 $2 > /dev/null && echo "fertig $2"; done
