// Steuerung des echten Programms (WebView2, DevTools-Port 9233) für Demo-Aufnahmen.
// Echte Eingaben (Maus, Tastatur) über Input.dispatch*, Bildaufnahme per Screencast mit Zeitstempeln,
// Protokoll von Zeigerweg, Klicks und Kamera-Marken für den Compositor.
import { writeFileSync, mkdirSync } from 'node:fs';

export async function verbinde(port = 9233) {
  const list = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
  // Hauptfenster (Titel nur «SchemaGPT»); gelöste Reiter laufen in eigenen Fenstern mit Zusatz im Titel
  const seiten = list.filter((t) => t.type === 'page' && !t.url.includes('devtools'));
  const page = seiten.find((t) => t.title === 'SchemaGPT') || seiten.find((t) => !/[·/]/.test(t.title)) || seiten[0];
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  let id = 0; const pend = new Map(); const hoerer = [];
  ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id && pend.has(d.id)) { pend.get(d.id)(d); pend.delete(d.id); } else hoerer.forEach((h) => h(d)); };
  await new Promise((r) => (ws.onopen = r));
  const send = (method, params = {}) => new Promise((r) => { const i = ++id; pend.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
  const ev = async (e) => { const r = await send('Runtime.evaluate', { expression: e, awaitPromise: true, returnByValue: true }); if (r.result?.exceptionDetails) throw new Error(r.result.exceptionDetails.exception?.description ?? r.result.exceptionDetails.text); return r.result?.result?.value; };
  await send('Runtime.enable'); await send('Page.enable');
  return { ws, send, ev, hoerer, schliessen: () => ws.close() };
}

export const schlaf = (ms) => new Promise((r) => setTimeout(r, ms));
const glatt = (x) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);

// Einzelbildaufnahme: für jedes Videobild ein Schritt (Maus, Taste), warten bis gezeichnet, Bildschirmfoto.
// Die Videozeit (tv) führt das Skript selbst; so entstehen echte `fps` Bilder je Video-Sekunde, unabhängig vom Screencast.
export function regie(cdp, out, fps = 30) {
  mkdirSync(`${out}/frames`, { recursive: true });
  const { send, ev } = cdp;
  const log = { zeiger: [], klicks: [], kamera: [], marken: [], bilder: [], tempo: 1 };
  let tv = 0, x = 640, y = 400, unten = false, n = 0, aus = false;
  const foto = async () => {
    await ev('new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))');
    const s = await send('Page.captureScreenshot', { format: 'jpeg', quality: 93 });
    const datei = `f${String(n++).padStart(5, '0')}.jpg`;
    writeFileSync(`${out}/frames/${datei}`, Buffer.from(s.result.data, 'base64'));
    log.bilder.push({ t: tv, datei });
  };
  const maus = (type, extra = {}) => send('Input.dispatchMouseEvent', { type, x, y, button: unten ? 'left' : 'none', buttons: unten ? 1 : 0, ...extra });
  const r = {
    log,
    async start(breite = 1280, hoehe = 800) {
      log.vw = breite; log.vh = hoehe;
      await send('Emulation.setDeviceMetricsOverride', { width: breite, height: hoehe, deviceScaleFactor: 2, mobile: false });
      await schlaf(600);
      await maus('mouseMoved');
      log.zeiger.push({ t: 0, x, y, unten, aus });
      await foto();
    },
    async stopp() { log.dauer = tv; writeFileSync(`${out}/log.json`, JSON.stringify(log)); },
    zeit: () => tv,
    foto,
    setze(px, py) { x = px; y = py; },
    // Pfeil aus, solange das Programm sein eigenes Fadenkreuz zeigt (Zeichnen, Setzen)
    pfeil(an) { aus = !an; log.zeiger.push({ t: tv, x, y, unten, aus }); },
    // Zeiger gleitet auf einer leicht gebogenen Bahn zum Ziel; ein Bild je Schritt
    async fahre(zx, zy, dauer = 0.7) {
      const sx = x, sy = y, dx = zx - sx, dy = zy - sy;
      const len = Math.hypot(dx, dy) || 1;
      const bogen = Math.min(60, len * 0.12) * (dx > 0 ? -1 : 1);
      const schritte = Math.max(1, Math.round(dauer * fps));
      for (let i = 1; i <= schritte; i++) {
        const f = glatt(i / schritte), b = Math.sin(Math.PI * f) * bogen;
        x = sx + dx * f + (-dy / len) * b; y = sy + dy * f + (dx / len) * b;
        await maus('mouseMoved');
        tv += 1 / fps;
        log.zeiger.push({ t: tv, x, y, unten, aus });
        await foto();
      }
      x = zx; y = zy;
    },
    // mod: 2 = Strg (Strg+Klick folgt einem Verweis)
    async klick(mod = 0) {
      unten = true; await maus('mousePressed', { button: 'left', clickCount: 1, modifiers: mod });
      log.klicks.push({ t: tv, x, y }); log.zeiger.push({ t: tv, x, y, unten, aus });
      tv += 0.09; await foto();
      unten = false; await maus('mouseReleased', { button: 'left', clickCount: 1, modifiers: mod });
      log.zeiger.push({ t: tv, x, y, unten, aus });
      await schlaf(120); tv += 0.06; await foto();
    },
    // Klick nur im Bild (Zeiger drückt, Klick-Welle), ohne Ereignis ans Programm: für Schritte, die ein Skript erledigt
    async klickNurBild() {
      unten = true; log.klicks.push({ t: tv, x, y }); log.zeiger.push({ t: tv, x, y, unten, aus });
      tv += 0.09; await foto();
      unten = false; log.zeiger.push({ t: tv, x, y, unten, aus }); tv += 0.06; await foto();
    },
    async doppel() {
      for (const c of [1, 2]) { await send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: c }); await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: c }); }
      log.klicks.push({ t: tv, x, y }); await schlaf(150); tv += 0.15; await foto();
    },
    async ziehe(zx, zy, dauer = 0.8) {
      unten = true; await maus('mousePressed', { button: 'left', clickCount: 1 }); log.klicks.push({ t: tv, x, y, zug: true });
      await r.fahre(zx, zy, dauer);
      unten = false; await maus('mouseReleased', { button: 'left', clickCount: 1 }); log.zeiger.push({ t: tv, x, y, unten, aus });
      await schlaf(120); tv += 0.06; await foto();
    },
    async tippe(text, cps = 14) {
      for (const ch of text) {
        await send('Input.insertText', { text: ch });
        tv += (1 / cps) * (ch === ' ' ? 0.6 : 0.8 + Math.random() * 0.5);
        await foto();
      }
    },
    async taste(key, code = key, vk = 0, mod = 0) {
      await send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key, code, windowsVirtualKeyCode: vk, modifiers: mod });
      await send('Input.dispatchKeyEvent', { type: 'keyUp', key, code, windowsVirtualKeyCode: vk, modifiers: mod });
      await schlaf(150); tv += 0.1; await foto();
    },
    // warten in Video-Sekunden; echt gewartet wird höchstens 1,2 s (die Oberfläche braucht nur kurz)
    async warte(ms) { await schlaf(Math.min(ms, 1200)); tv += ms / 1000; await foto(); },
    // lange echte Vorgänge (KI): Bilder im Abstand `schritt`, Videozeit = echte Zeit (im Compositor raffen)
    async warteBis(bedingung, maxMs = 180000, schritt = 400) {
      const a = performance.now(); let last = a;
      while (performance.now() - a < maxMs) {
        await schlaf(schritt);
        const now = performance.now(); tv += (now - last) / 1000; last = now;
        await foto();
        if (await ev(bedingung)) return true;
      }
      return false;
    },
    kamera(cx, cy, z = 1, dauer = 1.0) { log.kamera.push({ t: tv, cx, cy, z, dauer }); },
    raffer(von, bis, faktor) { log.marken.push({ art: 'raffer', von, bis, faktor }); },
    // kleinstes sichtbares Element, dessen Text mit `text` beginnt (Mitte und Grösse in CSS-Pixeln)
    async finde(text, sel = '*') {
      return ev(`(() => { const t = ${JSON.stringify(text)}; let best = null, ba = 1e12;
        for (const e of document.querySelectorAll(${JSON.stringify(sel)})) { if (!e.offsetParent) continue; const s = (e.innerText || e.placeholder || e.getAttribute('aria-label') || '').trim(); if (!s.startsWith(t)) continue;
          const b = e.getBoundingClientRect(); const a = b.width * b.height; if (a > 0 && a < ba) { ba = a; best = [b.x + b.width / 2, b.y + b.height / 2, b.width, b.height]; } }
        return best; })()`);
    },
    async mitte(sel) {
      return ev(`(() => { const e = [...document.querySelectorAll(${JSON.stringify(sel)})].find((q) => q.offsetParent); if (!e) return null; const b = e.getBoundingClientRect(); return [b.x + b.width / 2, b.y + b.height / 2, b.width, b.height]; })()`);
    },
  };
  return r;
}
