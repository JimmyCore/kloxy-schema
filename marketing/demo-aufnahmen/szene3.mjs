// Szene 3 «Das Feldgerät auf einen Klick»: aus «Zu platzieren» zwei Temperaturfühler der Anlage auf Blatt 104 (Stand 2),
// je mit Klemmen, Kabel, Gerät, Texten und Verweis ins Prinzip; Strg+Klick auf den Fühler springt ins Prinzipschema.
import { vorbereiten, blattPt, ansicht } from './vorbereiten.mjs';
import { STAND, POS } from './staende.mjs';
import { regie, schlaf } from './lib.mjs';
import { knopf, zeile, kern, klickJetzt } from './hilfe.mjs';
import { rmSync } from 'node:fs';
const OUT = process.argv[2] || 's3';
rmSync(OUT, { recursive: true, force: true });
const c = await vorbereiten(104, 'elektro', { links: true, rechts: false }, STAND(2));
const tab = await knopf(c, 'Zu platzieren', 800); if (tab) { await klickJetzt(c, tab); await schlaf(500); }
await ansicht(c, 104, 0.75, 720, 560);
const ky = 1188 - POS.klemmen;
const z1 = await blattPt(c, 104, POS.chain[0][1] + 20, ky), z2 = await blattPt(c, 104, POS.chain[1][1] + 20, ky);
const row1 = await zeile(c, 'L01.TF02');
const r = regie(c, OUT);
await r.start();
r.kamera(row1[0] + 60, row1[1] + 10, 1.5, 0);
r.setze(row1[0] + 170, row1[1] + 110); await r.fahre(row1[0] + 165, row1[1] + 105, 0.05); await r.warte(500);
await r.fahre(row1[0] - 20, row1[1], 0.8); await r.warte(150);
await r.klickNurBild(); console.log('kette 1', await kern(c, 'pr.chain', `aks=L01.TF02;geraet=${POS.fuehler}`)); await r.warte(250);
r.pfeil(false);
r.kamera(z1[0] + 30, z1[1] + 60, 1.35, 1.2);
await r.fahre(z1[0], z1[1], 1.2); await r.warte(250); await r.klick(); await r.warte(150);
r.pfeil(true);
// Zeiger auf freie Fläche (über der Klemmenlinie), sonst zeigt das Programm Hinweise zur Leitung darunter
r.kamera(z1[0] + 70, z1[1] + 115, 1.3, 0.8);
await r.fahre(z1[0] + 150, z1[1] - 110, 0.6); await r.warte(900);
// der zweite Fühler, schneller
const t0 = r.zeit();
const row2 = await zeile(c, 'L01.TF01');
r.kamera(640, 450, 1.0, 1.0);
await r.fahre(row2[0] - 20, row2[1], 0.8); await r.warte(100);
await r.klickNurBild(); console.log('kette 2', await kern(c, 'pr.chain', `aks=L01.TF01;geraet=${POS.fuehler}`)); await r.warte(150);
r.pfeil(false); await r.fahre(z2[0], z2[1], 0.9); await r.warte(150); await r.klick(); await r.warte(300); r.pfeil(true);
// Klick ins Leere: beide Abgänge in ihren Farben
const leer = await blattPt(c, 104, 1050, 300);
await r.fahre(leer[0], leer[1], 0.6); await r.klick(); await r.warte(400);
r.raffer(t0 + 0.4, r.zeit() - 0.3, 1.6);
// Strg+Klick auf den ersten Fühler: Sprung ins Prinzipschema, das Symbol ist gewählt
const dev = await blattPt(c, 104, POS.chain[0][1] + 15, ky + 110);
r.kamera(dev[0] + 30, dev[1] + 20, 1.35, 1.0);
await r.fahre(dev[0], dev[1], 0.9); await r.warte(300); await r.klick(2); await r.warte(700);
const sym = await blattPt(c, 100, 698, 512);
r.kamera(sym[0] + 80, sym[1] + 10, 1.6, 1.0);
await r.fahre(sym[0] + 30, sym[1] - 120, 1.0); await r.warte(1500);
r.kamera(640, 400, 1, 1.2); await r.warte(1300);
await r.stopp();
console.log('Szene 3', r.log.bilder.length, 'Bilder', r.log.dauer.toFixed(1), 's', await c.ev(`window.__sg.store.get().message`));
c.schliessen(); process.exit(0);
