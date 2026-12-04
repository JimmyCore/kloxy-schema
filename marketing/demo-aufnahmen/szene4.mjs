// Szene 4 «Die Sicherheitskette nach Auftrag»: echter KI-Auftrag auf dem leeren Blatt 105 (Stand 3), rechts die KI.
// Satz tippen, senden; die Arbeit läuft im Zeitraffer, der Vorschlag erscheint grün im Blatt, dann «Übernehmen».
// Kamera: Eingabe nah → ganze Ansicht während der Arbeit → Vorschlag im Blatt → Karte → Übernehmen → Ergebnis → ganze Ansicht.
import { vorbereiten, ansicht, papier } from './vorbereiten.mjs';
import { STAND } from './staende.mjs';
import { regie, schlaf } from './lib.mjs';
import { klickJetzt } from './hilfe.mjs';
import { rmSync } from 'node:fs';
const OUT = process.argv[2] || 's4';
const MODELL = process.argv[3] || 'claude-opus-5-5';
rmSync(OUT, { recursive: true, force: true });
const c = await vorbereiten(105, 'elektro', { links: false, rechts: true }, STAND(3));
await c.ev(`window.__sg.dockActions.setDockSizes({ rightSplit: 0.16, right: 360 }), 1`);
const [pw, ph] = await papier(c, 105);
await ansicht(c, 105, 0.8, pw * 0.3, ph * 0.38);
await c.ev(`window.__TAURI_INTERNALS__.invoke('settings_set', { patch: { tasks: { cost_limit: 15 } } }).then(() => 1)`);
// neues Gespräch, Modell wählen (vor der Aufnahme)
const neu = await c.ev(`(() => { const b = [...document.querySelectorAll('button')].find((q) => q.offsetParent && (q.title || q.getAttribute('aria-label') || '').startsWith('Neuer Auftrag')); if (!b) return null; const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
if (neu) { await klickJetzt(c, neu); await schlaf(600); }
const knopfM = await c.ev(`(() => { const b = document.querySelector('.ch-model').getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()`);
await klickJetzt(c, knopfM); await schlaf(500);
const e = await c.ev(`(() => { let best = null, ba = 1e9; for (const q of document.querySelectorAll('*')) { if (!q.offsetParent || !(q.innerText || '').trim().startsWith(${JSON.stringify(MODELL)})) continue; const b = q.getBoundingClientRect(); if (b.width * b.height < ba) { ba = b.width * b.height; best = [b.x + b.width / 2, b.y + b.height / 2]; } } return best; })()`);
if (e) await klickJetzt(c, e); await schlaf(500);
if (await c.ev(`[...document.querySelectorAll('*')].some((q) => q.offsetParent && q.children.length === 0 && q.innerText.trim() === 'Denkstufe')`)) { await klickJetzt(c, knopfM); await schlaf(400); }
console.log('Modell', await c.ev(`document.querySelector('.ch-model').innerText`));
const SATZ = 'Zeichne die Sicherheitskette: Frostschutz, Rauchmelder und Not-Aus als Öffner in Reihe vor die Relaisspule, 24 V AC über Klemmen. Ohne Rückfragen.';
const r = regie(c, OUT);
await r.start();
const feld = await r.mitte('textarea');
r.kamera(feld[0] - 110, feld[1] - 150, 1.6, 0);
r.setze(feld[0] - 220, feld[1] - 160); await r.fahre(feld[0] - 215, feld[1] - 155, 0.05); await r.warte(450);
await r.fahre(feld[0] - 60, feld[1], 0.8); await r.klick(); await r.warte(200);
const tippAnfang = r.zeit();
await r.tippe(SATZ, 34);
r.raffer(tippAnfang + 0.6, r.zeit() - 0.4, 2.2);
await r.warte(400);
await r.taste('Enter', 'Enter', 13);
const gesendet = r.zeit();
// die KI arbeitet: ganze Ansicht, Zeitraffer
r.kamera(640, 400, 1, 1.3);
await r.fahre(520, 470, 1.0);
const fertig = await r.warteBis(`(() => { const b = [...document.querySelectorAll('.sg-proposal button')].find((q) => q.innerText.trim() === 'Übernehmen'); return !!b && !b.disabled; })()`, 480000, 500);
const da = r.zeit();
r.raffer(gesendet + 1.3, da - 0.3, Math.max(4, (da - gesendet) / 6));
console.log('fertig', fertig, 'nach', (da - gesendet).toFixed(0), 's');
await r.warte(400);
// Vorschlag im Blatt
const box = await c.ev(`(() => { const s = window.__sg.view.sheet; const p = s.proposal; if (!p) return null; const b = s.proposalBox(p.page, p.from); if (!b) return null;
  const r = (s.base.canvas || s.base).getBoundingClientRect(); const q = s.layout().find((k) => k.num === p.page); const pg = s.pages.find((k) => k.info.num === p.page); const ph = pg.info.paper[3];
  const X = (x) => r.left + q.left + x * s.zoom, Y = (y) => r.top + q.top - s.scrollY + (ph - y) * s.zoom;
  return [X(b[0]), Y(b[3]), X(b[2]), Y(b[1])]; })()`).catch(() => null);
console.log('box', JSON.stringify(box));
const bx = box ? [(box[0] + box[2]) / 2, (box[1] + box[3]) / 2] : [460, 450];
const bz = box ? Math.min(1.6, Math.max(1.15, 0.8 * 800 / Math.max(100, box[3] - box[1]))) : 1.3;
r.kamera(bx[0] + 20, bx[1], bz, 1.3);
await r.fahre(bx[0] + 120, bx[1] + 30, 1.2); await r.warte(1500);
// Übernehmen
const ueb = await c.ev(`(() => { const b = [...document.querySelectorAll('.sg-proposal button')].find((q) => q.innerText.trim() === 'Übernehmen'); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
r.kamera(ueb[0] - 40, ueb[1] - 20, 1.6, 1.1);
await r.fahre(ueb[0], ueb[1], 1.0); await r.warte(250); await r.klick(); await r.warte(800);
// das Ergebnis in normalen Farben
r.kamera(bx[0] + 20, bx[1], bz, 1.2);
await r.fahre(bx[0] + 160, bx[1] + 90, 1.1); await r.warte(1300);
r.kamera(640, 400, 1, 1.2); await r.warte(1300);
await r.stopp();
console.log('Szene 4', r.log.bilder.length, 'Bilder', r.log.dauer.toFixed(1), 's', await c.ev(`window.__sg.store.get().message`));
c.schliessen(); process.exit(0);
