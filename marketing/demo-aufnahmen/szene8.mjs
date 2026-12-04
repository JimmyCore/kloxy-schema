// Szene 8 «Stand zurückholen» (Webseite, Abschnitt Versionen): im Revisionsbaum die Variante wählen, «Zurückholen»,
// der Heizungsabgang steht wieder auf Blatt 102 und der Kopf wandert auf den Zweig.
import { buehne, zeileVon, knopfVon, KAM } from './baumbuehne.mjs';
import { regie, schlaf } from './lib.mjs';
import { rmSync } from 'node:fs';
const OUT = process.argv[2] || 's8';
rmSync(OUT, { recursive: true, force: true });
const c = await buehne(102);
const r = regie(c, OUT);
await r.start();
const zurueck = await knopfVon(c, 'Zurückholen');
r.kamera(...KAM.baum, 0);
r.setze(700, 470); await r.fahre(705, 466, 0.05); await r.warte(500);
// Variante wählen
const v = await zeileVon(c, 'Variante');
await r.fahre(v[0], v[1], 0.9); await r.warte(200); await r.klick(); await r.warte(400);
await r.fahre(zurueck[0], zurueck[1], 0.7); await r.warte(200); await r.klick(); await r.warte(900);
console.log('1', await c.ev(`window.__sg.store.get().message`));
// das Blatt: der Heizungsabgang ist wieder da
r.kamera(...KAM.blatt, 1.1);
await r.fahre(900, 420, 1.0); await r.warte(1700);
// der Baum: «aktuell» steht jetzt auf dem Zweig; wer weiterarbeitet, beginnt dort
r.kamera(...KAM.baum, 1.0);
const t = await zeileVon(c, 'Variante');
await r.fahre(t[0] + 220, t[1] + 50, 0.9); await r.warte(2600);
await r.stopp();
console.log('Szene 8', r.log.bilder.length, 'Bilder', r.log.dauer.toFixed(1), 's');
c.schliessen(); process.exit(0);
