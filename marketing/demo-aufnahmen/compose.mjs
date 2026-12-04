// Compositor: aus einer Aufnahme (frames/*.jpg + log.json) ein Produktvideo.
// Das Programmfenster steht auf einer ruhigen dunklen Bühne (runde Ecken, weicher Schatten); die Kamera fährt in das Fenster
// hinein und wieder heraus (sanfte Kurve, Zoom logarithmisch). Zeiger als Cursor mit leichter Klick-Welle; wo das Programm
// sein eigenes Fadenkreuz zeigt, ist der Pfeil aus. Zeitraffer für Wartezeiten.
// Rendert in Chrome headless (Subpixel-Bewegung) → ffmpeg, 1920 × 1200, 60 fps, H.264 (BT.709).
// node compose.mjs <aufnahme-ordner> <ausgabe.mp4> [von s] [bis s]
import { spawn } from 'node:child_process';
import { readFileSync, existsSync } from 'node:fs';
import http from 'node:http';
import { join } from 'node:path';

const [dir, out, vonArg, bisArg] = process.argv.slice(2);
const PORT = 9560 + Math.floor(Math.random() * 30);
const S_ABS = join(process.cwd(), dir).split('\\').join('/');
const log = JSON.parse(readFileSync(join(dir, 'log.json'), 'utf8'));
const FFMPEG = 'C:/Users/andrin.witschi/AppData/Roaming/Python/Python311/site-packages/imageio_ffmpeg/binaries/ffmpeg-win-x86_64-v9.0.2.exe';
const W = 1920, H = 1200, FPS = 60;
const VW = log.vw || 1600, VH = log.vh || 1000;                // Aufnahme in CSS-Pixeln (Bild in doppelter Auflösung)
// Fenster auf der Bühne: 1 = das Programm füllt das Bild (Rahmen, Schatten und Ecken macht die Webseite), < 1 = Fenster auf dunkler Bühne
const FEN = +(process.env.FEN ?? 1);
const FW = W * FEN, FH = (W * FEN * VH) / VW, FX = (W - FW) / 2, FY = (H - FH) / 2, K = FW / VW;
const von = vonArg ? +vonArg : 0, bis = bisArg ? +bisArg : log.dauer;

/* ---------- Zeit: Ausgabezeit → Aufnahmezeit (Zeitraffer mit weicher Rampe) ---------- */
const raffer = log.marken.filter((m) => m.art === 'raffer').sort((a, b) => a.von - b.von);
const quellZeiten = [];
for (let ts = von; ts < bis;) {
  quellZeiten.push(ts);
  const r = raffer.find((m) => ts >= m.von && ts < m.bis);
  let g = 1;
  if (r) { const k = Math.min(1, (ts - r.von) / 0.5, (r.bis - ts) / 0.5); g = 1 + (r.faktor - 1) * (k * k * (3 - 2 * k)); }
  ts += g / FPS;
}

/* ---------- Kamera (in Programm-Koordinaten; z = 1 zeigt die ganze Bühne) ---------- */
const kurve = (x) => (x <= 0 ? 0 : x >= 1 ? 1 : x < 0.5 ? 16 * x ** 5 : 1 - Math.pow(-2 * x + 2, 5) / 2);
// BREIT: Anteil der Kamera-Vergrösserung, der bleibt (1 = wie aufgenommen, 0.4 = deutlich weiter)
const BREIT = +(process.env.BREIT ?? 1);
const kam = [{ t: -1, cx: VW / 2, cy: VH / 2, z: 1, dauer: 0 }, ...log.kamera.map((k) => ({ ...k, z: 1 + (k.z - 1) * BREIT }))].sort((a, b) => a.t - b.t);
const kamera = (ts) => {
  let s = { cx: VW / 2, cy: VH / 2, z: 1 };
  for (const m of kam) {
    if (m.t > ts) break;
    const f = m.dauer > 0 ? kurve((ts - m.t) / m.dauer) : 1;
    s = { cx: s.cx + (m.cx - s.cx) * f, cy: s.cy + (m.cy - s.cy) * f, z: Math.exp(Math.log(s.z) + (Math.log(m.z) - Math.log(s.z)) * f) };
  }
  // in Bühnen-Koordinaten; bei z > 1 nicht über die Bühne hinaus
  let bx = FX + s.cx * K, by = FY + s.cy * K;
  const hw = W / 2 / s.z, hh = H / 2 / s.z;
  bx = Math.min(W - hw, Math.max(hw, bx)); by = Math.min(H - hh, Math.max(hh, by));
  return { bx, by, z: s.z };
};

/* ---------- Zeiger ---------- */
const zg = log.zeiger;
const zeiger = (ts) => {
  let i = 0; while (i < zg.length - 1 && zg[i + 1].t <= ts) i++;
  const a = zg[i], b = zg[Math.min(zg.length - 1, i + 1)];
  if (!b || b.t <= a.t || ts <= a.t) return a;
  const f = Math.min(1, (ts - a.t) / (b.t - a.t));
  return { x: a.x + (b.x - a.x) * f, y: a.y + (b.y - a.y) * f, unten: a.unten, aus: a.aus };
};
const bild = (ts) => { let d = log.bilder[0].datei; for (const b of log.bilder) { if (b.t > ts) break; d = b.datei; } return d; };

/* ---------- Seite für Chrome ---------- */
const seite = `<!doctype html><html><head><meta charset="utf-8"><style>
html,body{margin:0;width:${W}px;height:${H}px;overflow:hidden;background:#0d0f12}
#kam{position:absolute;left:0;top:0;width:${W}px;height:${H}px;transform-origin:0 0;will-change:transform;
  background:radial-gradient(120% 90% at 50% 0%,#1a1e23 0%,#111317 55%,#0b0c0f 100%)}
#fen{position:absolute;left:${FX}px;top:${FY}px;width:${FW}px;height:${FH}px;overflow:hidden;${FEN < 1 ? 'border-radius:14px;box-shadow:0 2px 0 rgba(255,255,255,.04) inset,0 0 0 1px rgba(255,255,255,.07),0 30px 80px rgba(0,0,0,.55),0 8px 24px rgba(0,0,0,.35)' : ''}}
#b{display:block;width:100%;height:100%}
#z{position:absolute;left:0;top:0;width:36px;height:36px;transform-origin:3px 2px;will-change:transform;filter:drop-shadow(0 2px 4px rgba(0,0,0,.45))}
.w{position:absolute;border-radius:50%;border:2px solid rgba(255,255,255,.85);box-sizing:border-box}
</style></head><body><div id="kam"><div id="fen"><img id="b"></div></div>
<svg id="z" viewBox="0 0 34 34"><path d="M3 2 L3 27 L9.5 21 L13.6 30.6 L18 28.7 L13.9 19.3 L22.5 19.3 Z" fill="#fff" stroke="#0b0c0f" stroke-width="1.6" stroke-linejoin="round"/></svg>
<script>
const b=document.getElementById('b'), z=document.getElementById('z'), kam=document.getElementById('kam'); const cache=new Map();
window.zeige=async(s)=>{
  if(b.dataset.d!==s.datei){ let im=cache.get(s.datei); if(!im){ im=new Image(); im.src='/frames/'+s.datei; await im.decode(); cache.set(s.datei,im); if(cache.size>6) cache.delete(cache.keys().next().value);} b.src=im.src; b.dataset.d=s.datei; await b.decode(); }
  kam.style.transform='translate('+s.tx+'px,'+s.ty+'px) scale('+s.z+')';
  z.style.display=s.zeigerAus?'none':'block';
  z.style.transform='translate('+(s.zx-3)+'px,'+(s.zy-2)+'px) scale('+s.zs+')';
  document.querySelectorAll('.w').forEach(e=>e.remove());
  for(const w of s.wellen){ const e=document.createElement('div'); e.className='w'; const r=w.r; e.style.left=(w.x-r)+'px'; e.style.top=(w.y-r)+'px'; e.style.width=e.style.height=(2*r)+'px'; e.style.opacity=w.a; document.body.appendChild(e); }
  await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
  return 1;
};
</script></body></html>`;

const server = http.createServer((q, r) => {
  if (q.url === '/') { r.writeHead(200, { 'content-type': 'text/html' }); return r.end(seite); }
  const f = join(dir, decodeURIComponent(q.url));
  if (!existsSync(f)) { r.writeHead(404); return r.end(); }
  r.writeHead(200, { 'content-type': 'image/jpeg', 'cache-control': 'max-age=3600' }); r.end(readFileSync(f));
}).listen(0);
const port = server.address().port;

const chrome = spawn('C:/Program Files/Google/Chrome/Application/chrome.exe', ['--headless=new', `--remote-debugging-port=${PORT}`, '--hide-scrollbars', '--no-first-run', `--user-data-dir=${S_ABS}/prof-comp`, `--window-size=${W},${H}`, 'about:blank'], { stdio: 'ignore' });
let list; for (let i = 0; i < 150; i++) { try { list = await (await fetch(`http://127.0.0.1:${PORT}/json`)).json(); if (list.find((t) => t.type === 'page')) break; } catch {} await new Promise((r) => setTimeout(r, 200)); }
const ws = new WebSocket(list.find((t) => t.type === 'page').webSocketDebuggerUrl);
let id = 0; const pend = new Map();
ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id && pend.has(d.id)) { pend.get(d.id)(d); pend.delete(d.id); } };
await new Promise((r) => (ws.onopen = r));
const send = (method, params = {}) => new Promise((r) => { const i = ++id; pend.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
await send('Page.enable'); await send('Runtime.enable');
await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false });
await send('Page.navigate', { url: `http://127.0.0.1:${port}/` });
await new Promise((r) => setTimeout(r, 800));

const ff = spawn(FFMPEG, ['-y', '-f', 'image2pipe', '-framerate', String(FPS), '-i', '-', '-c:v', 'libx264', '-preset', 'slow', '-crf', '16', '-pix_fmt', 'yuv420p',
  '-color_primaries', 'bt709', '-color_trc', 'bt709', '-colorspace', 'bt709', '-movflags', '+faststart', out], { stdio: ['pipe', 'ignore', 'inherit'] });

const a0 = performance.now();
for (let k = 0; k < quellZeiten.length; k++) {
  const ts = quellZeiten[k];
  const c = kamera(ts);
  const tx = W / 2 - c.bx * c.z, ty = H / 2 - c.by * c.z;
  const auf = (x, y) => [tx + (FX + x * K) * c.z, ty + (FY + y * K) * c.z];
  const p = zeiger(ts);
  const [zx, zy] = auf(p.x, p.y);
  const zs = (0.9 + 0.22 * (c.z - 1)) * (p.unten ? 0.88 : 1);
  const wellen = log.klicks.filter((w) => ts >= w.t && ts < w.t + 0.5).map((w) => { const f = (ts - w.t) / 0.5; const [x, y] = auf(w.x, w.y); return { x, y, r: 5 + 22 * (1 - Math.pow(1 - f, 3)), a: (1 - f) * 0.75 }; });
  await send('Runtime.evaluate', { expression: `zeige(${JSON.stringify({ datei: bild(ts), tx, ty, z: c.z, zx, zy, zs, zeigerAus: !!p.aus, wellen })})`, awaitPromise: true });
  const s = await send('Page.captureScreenshot', { format: 'jpeg', quality: 96, clip: { x: 0, y: 0, width: W, height: H, scale: 1 } });
  if (!ff.stdin.write(Buffer.from(s.result.data, 'base64'))) await new Promise((r) => ff.stdin.once('drain', r));
  if (k % 240 === 0) console.log(`${k}/${quellZeiten.length} (${((performance.now() - a0) / 1000).toFixed(0)} s)`);
}
ff.stdin.end();
await new Promise((r) => ff.on('close', r));
ws.close(); chrome.kill(); server.close();
console.log('fertig', out, quellZeiten.length, 'Bilder', (quellZeiten.length / FPS).toFixed(1), 's');
process.exit(0);
