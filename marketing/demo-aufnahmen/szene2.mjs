// Szene 2 «Der Motorabgang auf einen Klick»: Paket Motorabgang 3~ dreimal auf das leere Blatt 102 (Stand 1).
// Der erste Klick zieht auch die Sammelschienen L1–PE mit Verweis auf die Einspeisung. Kennzeichen nach Pfad.
import { vorbereiten, blattPt, ansicht } from './vorbereiten.mjs';
import { STAND, POS } from './staende.mjs';
import { regie, schlaf } from './lib.mjs';
import { knopf, zeile } from './hilfe.mjs';
import { rmSync } from 'node:fs';
const OUT = process.argv[2] || 's2';
rmSync(OUT, { recursive: true, force: true });
const c = await vorbereiten(102, 'elektro', { links: false, rechts: false }, STAND(1));
await ansicht(c, 102, 0.7, 800, 520);
// «Paket» steht im Reiter «Einfügen»
await c.ev(`window.__sg.store.set({ ribbonTab: 'einfuegen' }), 1`); await schlaf(400);
const p = await knopf(c, 'Paket');
const k = await Promise.all(POS.kits.map((x) => blattPt(c, 102, x + 20, 420)));
const q4 = await blattPt(c, 102, 800, 425);
const leer = await blattPt(c, 102, 1010, 640);
const r = regie(c, OUT);
await r.start();
r.kamera(p[0] + 120, 250, 1.4, 0);
r.setze(p[0] + 210, 380); await r.fahre(p[0] + 205, 375, 0.05); await r.warte(400);
await r.fahre(p[0], p[1], 0.8); await r.warte(150); await r.klick(); await r.warte(450);
const m = await zeile(c, 'Motorabgang 3~');
r.kamera(m[0] + 40, m[1] + 10, 1.5, 0.8);
await r.fahre(m[0] - 30, m[1], 0.7); await r.warte(150); await r.klick(); await r.warte(250);
// setzen: Vorschau am Zeiger, der Pfeil ist aus
r.pfeil(false);
r.kamera(k[0][0] + 80, k[0][1] - 30, 1.3, 1.1);
await r.fahre(k[0][0], k[0][1], 1.1); await r.warte(250); await r.klick(); await r.warte(650);
r.kamera(640, 430, 1.0, 1.1);
await r.fahre(k[1][0], k[1][1], 0.85); await r.warte(150); await r.klick(); await r.warte(350);
await r.fahre(k[2][0], k[2][1], 0.75); await r.warte(150); await r.klick(); await r.warte(350);
await r.taste('Escape', 'Escape', 27); r.pfeil(true);
await r.fahre(leer[0], leer[1], 0.6); await r.klick(); await r.warte(300);
// Kennzeichen nach Pfad: -102Q4, -102X…, -102M4
r.kamera(q4[0] - 30, q4[1] + 70, 1.6, 1.1);
await r.warte(1500);
r.kamera(640, 400, 1, 1.2); await r.warte(1500);
await r.stopp();
console.log('Szene 2', r.log.bilder.length, 'Bilder', r.log.dauer.toFixed(1), 's', await c.ev(`window.__sg.store.get().message`));
c.schliessen(); process.exit(0);
