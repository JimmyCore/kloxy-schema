// Szene 10 «Die KI zeichnet» (Startvideo): echter KI-Auftrag auf Blatt 102 (Stand 3). Der Auftrag steht schon im Feld (das
// Startvideo tippt denselben Satz vorher), die Aufnahme beginnt mit Senden. Der Vorschlag erscheint grün im Blatt,
// «Übernehmen», im Revisionsbaum steht die Version der KI oben.
import { buehne, zeileVon, KAM } from './baumbuehne.mjs';
import { regie, schlaf } from './lib.mjs';
import { klickJetzt } from './hilfe.mjs';
import { rmSync } from 'node:fs';
const OUT = process.argv[2] || 's10';
const MODELL = process.argv[3] || 'claude-opus-5-5';
rmSync(OUT, { recursive: true, force: true });
const c = await buehne(102, true);
await c.ev(`window.__TAURI_INTERNALS__.invoke('settings_set', { patch: { tasks: { cost_limit: 15 } } }).then(() => 1)`);
const neu = await c.ev(`(() => { const b = [...document.querySelectorAll('button')].find((q) => q.offsetParent && (q.title || q.getAttribute('aria-label') || '').startsWith('Neuer Auftrag')); if (!b) return null; const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
if (neu) { await klickJetzt(c, neu); await schlaf(600); }
const knopfM = await c.ev(`(() => { const b = document.querySelector('.ch-model').getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()`);
await klickJetzt(c, knopfM); await schlaf(500);
const e = await c.ev(`(() => { let best = null, ba = 1e9; for (const q of document.querySelectorAll('*')) { if (!q.offsetParent || !(q.innerText || '').trim().startsWith(${JSON.stringify(MODELL)})) continue; const b = q.getBoundingClientRect(); if (b.width * b.height < ba) { ba = b.width * b.height; best = [b.x + b.width / 2, b.y + b.height / 2]; } } return best; })()`);
if (e) await klickJetzt(c, e); await schlaf(500);
if (await c.ev(`[...document.querySelectorAll('*')].some((q) => q.offsetParent && q.children.length === 0 && q.innerText.trim() === 'Denkstufe')`)) { await klickJetzt(c, knopfM); await schlaf(400); }
console.log('Modell', await c.ev(`document.querySelector('.ch-model').innerText`));
export const SATZ10 = 'Setze auf Blatt 102 einen vierten Motorabgang für die Umwälzpumpe. Ohne Rückfragen.';
const SATZ = SATZ10;
await c.ev(`(() => { const t = document.querySelector('textarea'); const set = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set; set.call(t, ${JSON.stringify(SATZ)}); t.dispatchEvent(new Event('input', { bubbles: true })); return 1; })()`);
await schlaf(400);
const senden = await c.ev(`(() => { const b = [...document.querySelectorAll('button')].find((q) => q.offsetParent && /senden/i.test(q.getAttribute('aria-label') || q.title || '')); if (!b) return null; const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
// Blatt 102 im Bild: Ausschnitt auf die obere Hälfte (dort stehen die Abgänge)
const blatt = await c.ev(`(() => { const s = window.__sg.view.sheet; const r = (s.base.canvas || s.base).getBoundingClientRect(); const q = s.layout().find((k) => k.num === 102); return [r.left + q.left + q.w / 2, r.top + q.top - s.scrollY + q.h * 0.34, Math.min(2.7, 1280 / (q.w * 1.08))]; })()`);
console.log('senden', JSON.stringify(senden), 'blatt', JSON.stringify(blatt));
const r = regie(c, OUT);
await r.start();
r.kamera(senden[0] - 200, senden[1] - 120, 1.6, 0);
r.setze(senden[0] - 240, senden[1] - 40); await r.fahre(senden[0] - 235, senden[1] - 44, 0.05); await r.warte(500);
await r.fahre(senden[0], senden[1], 0.8); await r.warte(200); await r.klick();
const gesendet = r.zeit();
r.kamera(senden[0] - 220, 470, 1.5, 1.1);
await r.fahre(blatt[0], blatt[1] + 140, 1.0);
const fertig = await r.warteBis(`(() => { const b = [...document.querySelectorAll('.sg-proposal button')].find((q) => q.innerText.trim() === 'Übernehmen'); return !!b && !b.disabled; })()`, 480000, 350);
const da = r.zeit();
r.raffer(gesendet + 1.2, da - 0.3, Math.max(2, (da - gesendet - 1.5) / 3.5));
console.log('fertig', fertig, 'nach', (da - gesendet).toFixed(0), 's');
// der Vorschlag grün im Blatt
r.kamera(blatt[0], blatt[1], blatt[2], 1.0);
await r.warte(2200);
// übernehmen
const weg = await c.ev(`(() => { const b = [...document.querySelectorAll('.sg-proposal button')].find((q) => q.innerText.trim() === 'Übernehmen'); b.scrollIntoView({ block: 'nearest' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
r.kamera(weg[0] - 60, weg[1] - 60, 1.6, 1.0);
await r.fahre(weg[0], weg[1], 1.0); await r.warte(400); await r.klick(); await r.warte(500);
console.log('weg', await c.ev(`window.__sg.store.get().message`));
// das Blatt: der neue Abgang ist jetzt Teil des Schemas
r.kamera(blatt[0], blatt[1], blatt[2], 1.0);
await r.fahre(blatt[0], blatt[1] + 150, 1.0); await r.warte(1200);
// der Baum: die Version der KI oben, «aktuell»
const z = await zeileVon(c, 'Setze auf Blatt');
r.kamera(...KAM.baum, 1.1);
if (z) await r.fahre(z[0] + 260, z[1] + 40, 1.0);
await r.warte(2800);
await r.stopp();
console.log('Szene 10', r.log.bilder.length, 'Bilder', r.log.dauer.toFixed(1), 's');
console.log(JSON.stringify(await c.ev(`window.__TAURI_INTERNALS__.invoke('versions').then(v => v.rows.slice(0, 3).map(r => [r.lane, r.kind, r.message, r.head]))`)));
c.schliessen(); process.exit(0);
