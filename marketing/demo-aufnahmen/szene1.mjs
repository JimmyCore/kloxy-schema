// Szene 1 «Die Anlage auf einen Klick»: Typical Lüftungsgerät mit WRG ins leere Prinzipschema (Stand 0).
// Kamera: Menüband nah → Dialog → Blattmitte beim Setzen → ganze Ansicht → Aggregatliste links → ganze Ansicht.
import { vorbereiten, blattPt, ansicht } from './vorbereiten.mjs';
import { STAND, POS } from './staende.mjs';
import { regie, schlaf } from './lib.mjs';
import { knopf, zeile, klickJetzt } from './hilfe.mjs';
import { rmSync } from 'node:fs';
const OUT = process.argv[2] || 's1';
rmSync(OUT, { recursive: true, force: true });
const c = await vorbereiten(100, null, { links: true, rechts: false }, STAND(0));
const tab = await knopf(c, 'Aggregate', 800); if (tab) { await klickJetzt(c, tab); await schlaf(400); }
await ansicht(c, 100, 0.72, POS.typical[0], POS.typical[1] - 20);
const ziel = await blattPt(c, 100, ...POS.typical);
const t = await knopf(c, 'Typical');
const r = regie(c, OUT);
await r.start();
r.kamera(t[0] + 170, 270, 1.4, 0);
r.setze(t[0] + 230, 400); await r.fahre(t[0] + 225, 395, 0.05); await r.warte(450);
await r.fahre(t[0], t[1], 0.85); await r.warte(150); await r.klick(); await r.warte(500);
// Dialog
const kopf = await r.finde('Typical einfügen'); const abbr = await r.finde('Abbrechen', 'button');
r.kamera((kopf[0] + abbr[0]) / 2 + 40, (kopf[1] + abbr[1]) / 2, 1.5, 0.9);
const lue = await zeile(c, 'Lüftungsgerät Zu-/Abluft');
await r.fahre(lue[0] - 30, lue[1], 0.75); await r.warte(150); await r.klick(); await r.warte(350);
const wert = await c.ev(`document.querySelector('input[placeholder^="z. B."]')?.value ?? ''`);
if (wert.trim() !== 'L01') {
  const anl = await r.mitte('input[placeholder^="z. B."]');
  await r.fahre(anl[0], anl[1], 0.5); await r.klick(); await r.taste('a', 'KeyA', 65, 2); await r.tippe('L01', 8); await r.warte(250);
}
const maus = await r.finde('Mit Maus setzen', 'button');
await r.fahre(maus[0], maus[1], 0.6); await r.warte(150); await r.klick(); await r.warte(200);
// setzen: das Programm zeigt die Anlage am Zeiger, der Pfeil ist aus
r.pfeil(false);
r.kamera(ziel[0], ziel[1] + 10, 1.18, 1.2);
await r.fahre(ziel[0], ziel[1], 1.3); await r.warte(250); await r.klick(); await r.warte(250);
await r.taste('Escape', 'Escape', 27); r.pfeil(true);
// Klick ins Leere hebt die Auswahl auf: die Anlage steht in ihren Farben da
const leer = await blattPt(c, 100, 1300, 820);
r.kamera(640, 420, 1.0, 1.1);
await r.fahre(leer[0], leer[1], 0.9); await r.klick(); await r.warte(600);
// die Aggregate stehen links in der Liste
const ve = await zeile(c, 'L01.VE01');
if (ve) { r.kamera(200, ve[1] + 30, 1.6, 1.1); await r.fahre(ve[0] + 30, ve[1], 1.0); await r.warte(1300); }
r.kamera(640, 400, 1, 1.3);
await r.fahre(leer[0], leer[1], 1.1); await r.warte(1500);
await r.stopp();
console.log('Szene 1', r.log.bilder.length, 'Bilder', r.log.dauer.toFixed(1), 's', await c.ev(`window.__sg.store.get().message`));
c.schliessen(); process.exit(0);
