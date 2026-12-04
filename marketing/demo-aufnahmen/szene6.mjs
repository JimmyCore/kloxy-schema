// Szene 6 «Vorschlag übernehmen» (Webseite, Abschnitt Versionen): echter KI-Auftrag auf Blatt 102 (Stand 3 mit Verlauf).
// Kein Tippen (das zeigt Kapitel 4): der Auftrag steht schon im Feld, die Aufnahme beginnt mit Senden. Dann füllen sich die
// Schritte im Verlauf, der Vorschlag erscheint grün im Blatt, die Schritte werden aufgeklappt, «Übernehmen», und unten im
// Reiter «Versionen» wächst der Revisionsbaum um die Version der KI.
// Bühne und Kamera wie die Szenen 7 bis 9 (baumbuehne.mjs).
import { buehne, KAM } from './baumbuehne.mjs';
import { regie, schlaf } from './lib.mjs';
import { klickJetzt } from './hilfe.mjs';
import { rmSync } from 'node:fs';
const OUT = process.argv[2] || 's6';
const MODELL = process.argv[3] || 'claude-opus-5-5';
rmSync(OUT, { recursive: true, force: true });
const c = await buehne(102, true);
await c.ev(`window.__TAURI_INTERNALS__.invoke('settings_set', { patch: { tasks: { cost_limit: 15 } } }).then(() => 1)`);
// neues Gespräch, Modell wählen, Auftrag ins Feld (vor der Aufnahme)
const neu = await c.ev(`(() => { const b = [...document.querySelectorAll('button')].find((q) => q.offsetParent && (q.title || q.getAttribute('aria-label') || '').startsWith('Neuer Auftrag')); if (!b) return null; const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
if (neu) { await klickJetzt(c, neu); await schlaf(600); }
const knopfM = await c.ev(`(() => { const b = document.querySelector('.ch-model').getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2]; })()`);
await klickJetzt(c, knopfM); await schlaf(500);
const e = await c.ev(`(() => { let best = null, ba = 1e9; for (const q of document.querySelectorAll('*')) { if (!q.offsetParent || !(q.innerText || '').trim().startsWith(${JSON.stringify(MODELL)})) continue; const b = q.getBoundingClientRect(); if (b.width * b.height < ba) { ba = b.width * b.height; best = [b.x + b.width / 2, b.y + b.height / 2]; } } return best; })()`);
if (e) await klickJetzt(c, e); await schlaf(500);
if (await c.ev(`[...document.querySelectorAll('*')].some((q) => q.offsetParent && q.children.length === 0 && q.innerText.trim() === 'Denkstufe')`)) { await klickJetzt(c, knopfM); await schlaf(400); }
console.log('Modell', await c.ev(`document.querySelector('.ch-model').innerText`));
const SATZ = 'Nummeriere auf Blatt 102 die Klemmen und schreib die Leiternummern an die Leitungen. Prüfe danach Verbindungen und Firmenstandard. Ohne Rückfragen, antworte in zwei kurzen Sätzen.';
// Text wie getippt ins Feld (React-Wert über den nativen Setter)
await c.ev(`(() => { const t = document.querySelector('textarea'); const set = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set; set.call(t, ${JSON.stringify(SATZ)}); t.dispatchEvent(new Event('input', { bubbles: true })); return 1; })()`);
await schlaf(400);
const senden = await c.ev(`(() => { const b = [...document.querySelectorAll('button')].find((q) => q.offsetParent && /senden/i.test(q.getAttribute('aria-label') || q.title || '')); if (!b) return null; const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
console.log('senden', JSON.stringify(senden));
const r = regie(c, OUT);
await r.start();
// Kamera nah (die Webseite zeigt das Video in einer halben Spalte): erst am Senden-Knopf
r.kamera(senden[0] - 200, senden[1] - 120, 1.6, 0);
r.setze(senden[0] - 240, senden[1] - 40); await r.fahre(senden[0] - 235, senden[1] - 44, 0.05); await r.warte(500);
await r.fahre(senden[0], senden[1], 0.8); await r.warte(200); await r.klick();
const gesendet = r.zeit();
// die KI arbeitet: Kamera auf die Schritte im Verlauf, der Zeiger ruht auf freier Blattfläche
r.kamera(senden[0] - 220, 470, 1.5, 1.1);
await r.fahre(760, 480, 1.0);
const fertig = await r.warteBis(`(() => { const b = [...document.querySelectorAll('.sg-proposal button')].find((q) => q.innerText.trim() === 'Übernehmen'); return !!b && !b.disabled; })()`, 480000, 350);
const da = r.zeit();
// Zeitraffer auf rund 4 s: die Schritte laufen lesbar ein
r.raffer(gesendet + 1.2, da - 0.3, Math.max(2, (da - gesendet - 1.5) / 4));
console.log('fertig', fertig, 'nach', (da - gesendet).toFixed(0), 's');
await r.warte(500);
// der Vorschlag: Karte mit Prüf-Tor, dann Übernehmen
const ueb = await c.ev(`(() => { const b = [...document.querySelectorAll('.sg-proposal button')].find((q) => q.innerText.trim() === 'Übernehmen'); b.scrollIntoView({ block: 'nearest' }); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
r.kamera(ueb[0] - 60, ueb[1] - 60, 1.6, 1.0);
await r.fahre(ueb[0], ueb[1], 1.0); await r.warte(500); await r.klick(); await r.warte(500);
// der Baum wächst: unten der Reiter «Versionen», die neue Version der KI oben
const baum = await c.ev(`(() => { const t = document.querySelector('.vt-table tbody tr'); if (!t) return null; const r = t.getBoundingClientRect(); return [r.x, r.y + r.height / 2]; })()`);
console.log('baum', JSON.stringify(baum));
if (baum) {
  r.kamera(...KAM.baum, 1.2);
  await r.fahre(baum[0] + 640, baum[1] + 40, 1.1); await r.warte(2600);
}
await r.stopp();
console.log('Szene 6', r.log.bilder.length, 'Bilder', r.log.dauer.toFixed(1), 's', await c.ev(`window.__sg.store.get().message`));
c.schliessen(); process.exit(0);
