// Gemeinsame Vorbereitung jeder Aufnahme: Instanz frisch starten, Standard-Schema, Raster an, unterer Bereich zu,
// Schriftfeld ohne fremde Adresse, gespeichert, Blatt im Bild.
import { starte } from './instanz.mjs';
import { verbinde, schlaf } from './lib.mjs';

// leisten: welche Seitenleisten offen sind, z. B. { links: true, rechts: false }
export async function vorbereiten(page, ws = null, leisten = { links: true, rechts: true }, quelle) {
  await starte(page, true, quelle);
  let c;
  for (let i = 0; i < 40; i++) { try { c = await verbinde(); if (await c.ev(`!!(window.__sg && typeof window.__sg.execKernel === "function" && window.__sg.store.get().ready)`)) break; } catch {} await schlaf(300); }
  await schlaf(1200);
  await c.send('Emulation.setDeviceMetricsOverride', { width: 1280, height: 800, deviceScaleFactor: 2, mobile: false });
  await c.ev(`(async () => {
    const sg = window.__sg;
    try { localStorage.removeItem('sg.sheetTheme'); } catch {}
    // nur eigene Symbole: keine fremde Bibliothek in den Einstellungen; das Programm lädt seine eigene Elektro-Bibliothek
    // («Firma Elektro», beim Start in den Firmenordner geschrieben) und die erzeugten SPS-Symbole selbst
    await window.__TAURI_INTERNALS__.invoke('settings_set', { patch: { paths: { libraries: [] } } });
    await sg.runCommand('view.layout.reset');
    await sg.runCommand('scheme.standard');
    ${ws ? `await sg.runCommand('ws.${ws}');` : ''}
    if (!sg.store.get().showGrid) await sg.runCommand('view.grid');
    await sg.execKernel('proj.data', 'web=kloxy.ai');
    await sg.runCommand('file.save');
    sg.store.set({ bottomOpen: false, ribbonTab: 'start', leftOpen: ${!!leisten.links}, rightOpen: ${!!leisten.rechts} });
    return 1;
  })()`);
  await schlaf(1200);
  // gelöste Reiter (eigene Fenster) wieder andocken; erst, wenn sie fertig gestartet sind, darum mehrmals prüfen
  for (let i = 0; i < 8; i++) {
    const offen = await c.ev(`Object.keys(window.__sg.dock.get().floats || {})`);
    if (!offen.length) break;
    for (const z of offen) await c.ev(`window.__sg.dockActions.attachWindow(${JSON.stringify(z)}), 1`).catch(() => 0);
    await schlaf(900);
  }
  await c.ev(`window.__sg.store.set({ message: '' }); 1`);
  // nur in der Testinstanz: Kostenzeile der KI nie zeigen
  await c.ev(`(() => { const st = document.styleSheets[document.styleSheets.length - 1]; st.insertRule('.ch-strip .txt { visibility: hidden }', st.cssRules.length); st.insertRule('[aria-label*="Befunde, unteren Bereich"], [aria-label*="Befund, unteren Bereich"] { visibility: hidden }', st.cssRules.length); st.insertRule('[data-dk-tab="pruefen"] .count { display: none }', st.cssRules.length); return 1; })()`);
  await schlaf(300);
  return c;
}

/** Bildschirmpunkt (CSS-Pixel) zu einem Punkt auf dem Blatt in Bruchteilen der Blattfläche (0..1, oben links = 0,0). */
export const blattPunkt = (c, page, fx, fy) => c.ev(`(() => {
  const s = window.__sg.view.sheet; const r = (s.base.canvas || s.base).getBoundingClientRect();
  const q = s.layout().find((k) => k.num === ${page});
  return [r.left + q.left + q.w * ${fx}, r.top + q.top - s.scrollY + q.h * ${fy}];
})()`);

/** Blatt ganz ins Bild: Zoom so, dass das Blatt die Ansicht füllt, dann hinscrollen. */
export const zeigeBlatt = async (c, page, rand = 1.0) => { await c.ev(`(() => {
  const s = window.__sg.view.sheet; const p = s.pages.find((q) => q.info.num === ${page}); const [, , pw, ph] = p.info.paper;
  const z = Math.min((s.vw - 40) / pw, (s.vh - 50) / ph) * ${rand};
  s.setZoom(z); s.scrollToPage(${page}, false); return z;
})()`); await schlaf(700); };

/** Bildschirmpunkt (CSS-Pixel) zu einem Blattpunkt in pt (x von links, y von oben). */
export const blattPt = (c, page, xpt, ypt) => c.ev(`(() => {
  const s = window.__sg.view.sheet; const r = (s.base.canvas || s.base).getBoundingClientRect();
  const q = s.layout().find((k) => k.num === ${page});
  return [r.left + q.left + ${xpt} * s.zoom, r.top + q.top - s.scrollY + ${ypt} * s.zoom];
})()`);

/** Ansicht: Zoom z, Blattpunkt (cx, cy in pt von oben links) in die Mitte. */
export const ansicht = async (c, page, z, cx, cy) => {
  await c.ev(`(() => { const s = window.__sg.view.sheet; s.setZoom(${z}); return 1; })()`);
  await schlaf(300);
  await c.ev(`(() => { const s = window.__sg.view.sheet; const p = s.pages.find((q) => q.info.num === ${page}); s.focusOn(${page}, [${cx}, p.info.paper[3] - ${cy}], null); return 1; })()`);
  await schlaf(1300);
};

/** Blattgrösse in pt. */
export const papier = (c, page) => c.ev(`window.__sg.view.sheet.pages.find((q) => q.info.num === ${page}).info.paper.slice(2)`);
