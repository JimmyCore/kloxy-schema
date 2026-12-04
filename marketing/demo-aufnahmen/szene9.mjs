// Szene 9 «Stand festhalten» (Webseite, Abschnitt Versionen): auf Blatt 102 ist ein vierter Abgang dazugekommen (vor der
// Aufnahme gesetzt, noch nicht festgehalten). Im Reiter «Versionen» ein kurzer Satz, «Festhalten», die neue Version steht oben.
import { buehne, zeileVon, knopfVon, KAM } from './baumbuehne.mjs';
import { regie, schlaf } from './lib.mjs';
import { kern, klickJetzt } from './hilfe.mjs';
import { blattPt } from './vorbereiten.mjs';
import { rmSync } from 'node:fs';
const OUT = process.argv[2] || 's9';
rmSync(OUT, { recursive: true, force: true });
const c = await buehne(102);
console.log('kit', await kern(c, 'insert.kit', 'Motorabgang 3~@1500'));
await kern(c, 'tool.select'); await schlaf(400);
// Klick ins Leere: der neue Abgang ist nicht mehr gewählt
await klickJetzt(c, await blattPt(c, 102, 600, 640)); await schlaf(400);
await c.ev(`window.__sg.store.set({ message: '' }), 1`); await schlaf(600);
const feld = await c.ev(`(() => { const r = document.querySelector('.vt-text').getBoundingClientRect(); return [r.x + 40, r.y + r.height / 2]; })()`);
const fest = await knopfVon(c, 'Festhalten');
const r = regie(c, OUT);
await r.start();
// neu auf dem Blatt: der vierte Abgang
r.kamera(...KAM.blatt, 0);
r.setze(900, 430); await r.fahre(904, 427, 0.05); await r.warte(1400);
// unten: «nicht festgehalten», Satz eingeben, festhalten
r.kamera(...KAM.baum, 1.0);
await r.fahre(feld[0], feld[1], 1.0); await r.warte(200); await r.klick(); await r.warte(200);
await r.tippe('Abgang Umwälzpumpe ergänzt', 16); await r.warte(300);
await r.fahre(fest[0], fest[1], 0.6); await r.warte(150); await r.klick(); await r.warte(800);
console.log('fest', await c.ev(`window.__sg.store.get().message`));
const t = await zeileVon(c, 'Abgang Umwälzpumpe');
await r.fahre(t[0] + 200, t[1] + 50, 0.8); await r.warte(2600);
await r.stopp();
console.log('Szene 9', r.log.bilder.length, 'Bilder', r.log.dauer.toFixed(1), 's');
c.schliessen(); process.exit(0);
