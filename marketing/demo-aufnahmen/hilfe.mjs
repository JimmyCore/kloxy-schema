// Kleine Helfer für die Szenen: Bildschirmpunkte von Knöpfen und Zeilen (CSS-Pixel), Kernbefehle.
export const mitteVon = (sel) => `(() => { const e = ${sel}; if (!e) return null; const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`;
/** Knopf mit genau diesem Text (Menüband: oberhalb von maxY). */
export const knopf = (c, text, maxY = 160) => c.ev(mitteVon(`[...document.querySelectorAll('button,[role=tab]')].find((q) => q.offsetParent && q.innerText.trim() === ${JSON.stringify(text)} && q.getBoundingClientRect().y < ${maxY})`));
/** Knopf mit genau dieser Beschriftung (aria-label). */
export const aria = (c, label) => c.ev(mitteVon(`[...document.querySelectorAll('[aria-label]')].find((q) => q.offsetParent && q.getAttribute('aria-label') === ${JSON.stringify(label)})`));
/** Kleinstes sichtbares Element, dessen Text mit `text` beginnt. */
export const zeile = (c, text) => c.ev(`(() => { let best = null, ba = 1e9; for (const q of document.querySelectorAll('*')) { if (!q.offsetParent || !(q.innerText || '').trim().startsWith(${JSON.stringify(text)})) continue; const b = q.getBoundingClientRect(); if (b.width * b.height < ba && b.width > 0) { ba = b.width * b.height; best = [b.x + b.width / 2, b.y + b.height / 2, b.x, b.width]; } } return best; })()`);
export const kern = (c, id, arg = '') => c.ev(`window.__sg.execKernel(${JSON.stringify(id)}, ${JSON.stringify(arg)}).then(r => (r.ok ? '' : 'FEHLER ') + r.message, e => 'ERR ' + e)`);
/** Echter Klick ausserhalb der Aufnahme (Vorbereitung). */
export const klickJetzt = async (c, p) => { for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) await c.send('Input.dispatchMouseEvent', { type, x: p[0], y: p[1], button: 'left', clickCount: 1 }); };
