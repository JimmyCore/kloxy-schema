// Standbilder für die Webseite (Abschnitt Arbeitsweise): echter KI-Auftrag auf Blatt 102 (Stand 3), Aufnahmen mit vierfacher
// Pixeldichte (5120 × 3200): 1) KI-Verlauf mit offenem Vorschlag, 2) Blatt mit dem grünen Vorschlag nah, 3) nach «Übernehmen»
// der Revisionsbaum. Ausschnitte schneidet danach zuschnitt.mjs.
import { buehne } from './baumbuehne.mjs';
import { schlaf } from './lib.mjs';
import { klickJetzt } from './hilfe.mjs';
import { mkdirSync, writeFileSync } from 'node:fs';
const OUT = 'standbilder'; mkdirSync(OUT, { recursive: true });
const MODELL = 'claude-opus-5-5';
const c = await buehne(102, true, 300);
await c.ev(`window.__TAURI_INTERNALS__.invoke('settings_set', { patch: { tasks: { cost_limit: 15 } } }).then(() => 1)`);
const neu = await c.ev(`(() => { const b = [...document.querySelectorAll('button')].find((q) => q.offsetParent && (q.title || q.getAttribute('aria-label') || '').startsWith('Neuer Auftrag')); if (!b) return null; const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
if (neu) { await klickJetzt(c, neu); await schlaf(600); }
const knopfM = await c.ev(`(() => { const b = document.querySelector('.ch-model').getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()`);
await klickJetzt(c, knopfM); await schlaf(500);
const e = await c.ev(`(() => { let best = null, ba = 1e9; for (const q of document.querySelectorAll('*')) { if (!q.offsetParent || !(q.innerText || '').trim().startsWith(${JSON.stringify(MODELL)})) continue; const b = q.getBoundingClientRect(); if (b.width * b.height < ba) { ba = b.width * b.height; best = [b.x + b.width / 2, b.y + b.height / 2]; } } return best; })()`);
if (e) await klickJetzt(c, e); await schlaf(500);
if (await c.ev(`[...document.querySelectorAll('*')].some((q) => q.offsetParent && q.children.length === 0 && q.innerText.trim() === 'Denkstufe')`)) { await klickJetzt(c, knopfM); await schlaf(400); }
const SATZ = 'Setze auf Blatt 102 einen vierten Motorabgang für die Umwälzpumpe. Ohne Rückfragen, antworte in einem kurzen Satz.';
await c.ev(`(() => { const t = document.querySelector('textarea'); const set = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set; set.call(t, ${JSON.stringify(SATZ)}); t.dispatchEvent(new Event('input', { bubbles: true })); return 1; })()`);
await schlaf(400);
const senden = await c.ev(`(() => { const b = [...document.querySelectorAll('button')].find((q) => q.offsetParent && /senden/i.test(q.getAttribute('aria-label') || q.title || '')); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
await klickJetzt(c, senden);
const t0 = Date.now();
for (;;) { await schlaf(700); if (await c.ev(`(() => { const b = [...document.querySelectorAll('.sg-proposal button')].find((q) => q.innerText.trim() === 'Übernehmen'); return !!b && !b.disabled; })()`)) break; if (Date.now() - t0 > 480000) throw new Error('KI fertig?'); }
console.log('Vorschlag nach', ((Date.now() - t0) / 1000).toFixed(0), 's');
await c.ev(`(() => { const b = [...document.querySelectorAll('.sg-proposal button')].find((q) => q.innerText.trim() === 'Übernehmen'); b.scrollIntoView({ block: 'nearest' }); return 1; })()`);
// Zeiger weg vom Bild
await c.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 795 });
const scharf = async (name) => {
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 4, mobile: false });
  await schlaf(1500);
  const s = await c.send('Page.captureScreenshot', { format: 'png', captureBeyondViewport: false });
  writeFileSync(`${OUT}/${name}.png`, Buffer.from(s.result.data, 'base64'));
  console.log('Bild', name);
};
const rechteck = (sel) => c.ev(`(() => { const e = ${sel}; if (!e) return null; const r = e.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; })()`);
const lage = {};
lage.proposal = await rechteck(`document.querySelector('.sg-proposal')`);
lage.eingabe = await rechteck(`document.querySelector('textarea')`);
// die KI-Spalte von oben: Auftrag und erste Schritte
const rolle = (oben) => c.ev(`(() => { const t = document.querySelector('textarea'); let n = 0; for (const e of document.querySelectorAll('*')) { const r = e.getBoundingClientRect(); if (r.left < 880 || !e.offsetParent) continue; const st = getComputedStyle(e); if (/(auto|scroll)/.test(st.overflowY) && e.scrollHeight > e.clientHeight + 4 && !e.contains(t)) { e.scrollTop = ${oben ? 0 : 1e6}; n++; } } return n; })()`);
console.log('gerollt', await rolle(true)); await schlaf(500);
await scharf('0-auftrag');
await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 2, mobile: false }); await schlaf(400);
await rolle(false); await schlaf(500);
await scharf('1-verlauf');
// Blatt nah: die vier Abgänge mit dem grünen Vorschlag
await c.ev(`(() => { const s = window.__sg.view.sheet; s.setZoom(0.62); return 1; })()`); await schlaf(400);
await c.ev(`(() => { const s = window.__sg.view.sheet; const p = s.pages.find((q) => q.info.num === 102); s.focusOn(102, [960, p.info.paper[3] - 420], null); return 1; })()`); await schlaf(1500);
await scharf('2-vorschlag');
// übernehmen, Baum zeigen
const ueb = await c.ev(`(() => { const b = [...document.querySelectorAll('.sg-proposal button')].find((q) => q.innerText.trim() === 'Übernehmen'); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 2, mobile: false }); await schlaf(600);
await klickJetzt(c, ueb); await schlaf(2000);
await c.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 5, y: 795 });
lage.baum = await rechteck(`document.querySelector('.vt')`);
await scharf('3-versionen');
writeFileSync(`${OUT}/lage.json`, JSON.stringify(lage));
console.log(JSON.stringify(lage), await c.ev(`window.__sg.store.get().message`));
c.schliessen(); process.exit(0);
