// Gemeinsame Bühne für die Versionen-Szenen 7 bis 9: Stand 3, Elektro, Blatt oben ganz im Bild, unten der Reiter «Versionen».
import { vorbereiten } from './vorbereiten.mjs';
import { STAND } from './staende.mjs';
import { schlaf } from './lib.mjs';
export const zeileVon = (c, text) => c.ev(`(() => { const t = [...document.querySelectorAll('.vt-table tbody tr')].find((q) => q.innerText.includes(${JSON.stringify(text)})); if (!t) return null; const r = t.querySelector('.vt-msg').getBoundingClientRect(); return [r.x + 60, r.y + r.height / 2]; })()`);
export const knopfVon = (c, text, sel = '.vt button') => c.ev(`(() => { const b = [...document.querySelectorAll(${JSON.stringify(sel)})].find((q) => q.offsetParent && q.innerText.trim() === ${JSON.stringify(text)}); if (!b) return null; const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
export async function buehne(page = 102, rechts = false, unten = 250) {
  const c = await vorbereiten(page, 'elektro', { links: false, rechts }, STAND(3));
  if (rechts) await c.ev(`window.__sg.dockActions.setDockSizes({ rightSplit: 0.14, right: 380, bottom: ${unten} }), 1`);
  else await c.ev(`window.__sg.dockActions.setDockSizes({ bottom: ${unten} }), 1`);
  await c.ev(`(window.__sg.store.set({ bottomOpen: true }), window.__sg.dockActions.showTab('versionen'), 1)`);
  await schlaf(700);
  await c.ev(`(() => { const s = window.__sg.view.sheet; const p = s.pages.find((q) => q.info.num === ${page}); const [, , pw, ph] = p.info.paper; s.setZoom(Math.min((s.vw - 30) / pw, (s.vh - 40) / ph) * 0.97); s.scrollToPage(${page}, false); return 1; })()`);
  await schlaf(800);
  return c;
}
// Kamera-Ausschnitte (CSS-Pixel im 1280×800-Bild): die Abgänge oben auf Blatt 102, der Baum unten (links bündig), alles
export const KAM = { blatt: [665, 305, 2.7], baum: [380, 645, 1.7], alles: [640, 430, 1.2] };
