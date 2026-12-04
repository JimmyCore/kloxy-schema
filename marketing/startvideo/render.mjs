// Rendert video.html Bild für Bild über Chrome (headless, DevTools-Protokoll) und kodiert mit ffmpeg.
// Keine npm-Abhängigkeiten (Node >= 22: globales WebSocket).
//
//   node render.mjs --ffmpeg <ffmpeg.exe> [--fps 30] [--out build/video.mp4]
//   node render.mjs --stills 3.2,12.5,30   -> PNG-Einzelbilder in build/stills
//   node render.mjs --serve                -> Vorschau unter http://127.0.0.1:8123/video.html
import { spawn } from 'node:child_process';
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { fileURLToPath } from 'node:url';

const DIR = path.dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const arg = (k, d) => { const i = argv.indexOf('--' + k); return i >= 0 ? (argv[i + 1] && !argv[i + 1].startsWith('--') ? argv[i + 1] : true) : d; };
const FPS = +arg('fps', 30);
const OUT = path.resolve(DIR, arg('out', 'build/video.mp4'));
const FFMPEG = arg('ffmpeg', 'ffmpeg');
const CHROME = arg('chrome', 'C:/Program Files/Google/Chrome/Application/chrome.exe');
const STILLS = arg('stills', null);
const FROM = +arg('from', 0);

const MIME = { '.mp4': 'video/mp4', '.woff2': 'font/woff2', '.html': 'text/html; charset=utf-8', '.ttf': 'font/ttf', '.js': 'text/javascript', '.mjs': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.svg': 'image/svg+xml' };
function serve(port = 0) {
  return new Promise(res => {
    const srv = http.createServer((req, rsp) => {
      const p = path.normalize(path.join(DIR, decodeURIComponent(new URL(req.url, 'http://x').pathname)));
      if (!p.startsWith(DIR) || !fs.existsSync(p) || fs.statSync(p).isDirectory()) { rsp.writeHead(404); rsp.end(); return; }
      const type = MIME[path.extname(p)] || 'application/octet-stream';
      const size = fs.statSync(p).size;
      // Teilabfragen (Range): ohne sie kann Chrome in Videos nicht suchen
      const m = /bytes=(\d*)-(\d*)/.exec(req.headers.range || '');
      if (m) {
        const a = m[1] ? +m[1] : size - +m[2], b = m[1] && m[2] ? +m[2] : size - 1;
        rsp.writeHead(206, { 'content-type': type, 'accept-ranges': 'bytes', 'content-range': `bytes ${a}-${b}/${size}`, 'content-length': b - a + 1 });
        fs.createReadStream(p, { start: a, end: b }).pipe(rsp);
        return;
      }
      rsp.writeHead(200, { 'content-type': type, 'accept-ranges': 'bytes', 'content-length': size });
      fs.createReadStream(p).pipe(rsp);
    });
    srv.listen(port, '127.0.0.1', () => res(srv));
  });
}

class CDP {
  constructor(url) {
    this.ws = new WebSocket(url); this.id = 0; this.pending = new Map(); this.listeners = [];
    this.ws.onmessage = ev => {
      const m = JSON.parse(ev.data);
      if (m.id && this.pending.has(m.id)) { const { res, rej } = this.pending.get(m.id); this.pending.delete(m.id); m.error ? rej(new Error(m.error.message)) : res(m.result); }
      else this.listeners.forEach(f => f(m));
    };
  }
  open() { return new Promise((r, j) => { this.ws.onopen = r; this.ws.onerror = j; }); }
  send(method, params = {}, sessionId) {
    const id = ++this.id; const msg = { id, method, params }; if (sessionId) msg.sessionId = sessionId;
    this.ws.send(JSON.stringify(msg)); return new Promise((res, rej) => this.pending.set(id, { res, rej }));
  }
  waitFor(method) { return new Promise(r => { const f = m => { if (m.method === method) { this.listeners = this.listeners.filter(x => x !== f); r(m.params); } }; this.listeners.push(f); }); }
}

async function main() {
  const srv = await serve(arg('serve') ? 8123 : 0);
  const port = srv.address().port;
  if (arg('serve')) { console.log(`Vorschau: http://127.0.0.1:${port}/video.html`); return; }

  const prof = fs.mkdtempSync(path.join(os.tmpdir(), 'kloxy-start-'));
  const chrome = spawn(CHROME, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${prof}`, '--no-first-run', '--no-default-browser-check',
    '--hide-scrollbars', '--mute-audio', '--force-device-scale-factor=1', '--window-size=1920,1080', '--font-render-hinting=none', 'about:blank'], { stdio: 'ignore' });
  let portFile = path.join(prof, 'DevToolsActivePort');
  for (let i = 0; i < 200 && !fs.existsSync(portFile); i++) await new Promise(r => setTimeout(r, 50));
  const [dport, wpath] = fs.readFileSync(portFile, 'utf8').trim().split('\n');
  const c = new CDP(`ws://127.0.0.1:${dport}${wpath}`); await c.open();
  const { targetId } = await c.send('Target.createTarget', { url: 'about:blank' });
  const { sessionId } = await c.send('Target.attachToTarget', { targetId, flatten: true });
  const S = (m, p) => c.send(m, p, sessionId);
  await S('Page.enable');
  await S('Emulation.setDeviceMetricsOverride', { width: 1920, height: 1080, deviceScaleFactor: 1, mobile: false });
  const loaded = c.waitFor('Page.loadEventFired');
  await S('Page.navigate', { url: `http://127.0.0.1:${port}/video.html?render` });
  await loaded;
  await S('Runtime.evaluate', { expression: 'window.__ready', awaitPromise: true });
  const dur = (await S('Runtime.evaluate', { expression: 'window.__duration', returnByValue: true })).result.value;
  const cues = (await S('Runtime.evaluate', { expression: 'JSON.stringify(window.__cues)', returnByValue: true })).result.value;
  fs.mkdirSync(path.join(DIR, 'build'), { recursive: true });
  fs.writeFileSync(path.join(DIR, 'build', 'cues.json'), cues);

  const shoot = async (t, format = 'jpeg') => {
    const r = await S('Runtime.evaluate', { expression: `Promise.resolve(window.__render(${t})).then(() => 0)`, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) throw new Error(`t=${t}: ${r.exceptionDetails.exception?.description || r.exceptionDetails.text}`);
    const { data } = await S('Page.captureScreenshot', format === 'png' ? { format: 'png' } : { format: 'jpeg', quality: 94, optimizeForSpeed: true });
    return Buffer.from(data, 'base64');
  };

  if (STILLS) {
    const dir = path.join(DIR, 'build', 'stills'); fs.mkdirSync(dir, { recursive: true });
    // sequentially warm up (some layout caches depend on earlier frames)
    const times = String(STILLS).split(',').map(Number);
    for (const t of times) {
      for (let w = Math.max(0, t - 1.5); w < t; w += .25) await S('Runtime.evaluate', { expression: `window.__render(${w});0` });
      fs.writeFileSync(path.join(dir, `t${t.toFixed(2).padStart(6, '0')}.png`), await shoot(t, 'png'));
      console.log('still', t);
    }
  } else {
    fs.mkdirSync(path.dirname(OUT), { recursive: true });
    const ff = spawn(FFMPEG, ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(FPS), '-c:v', 'mjpeg', '-i', '-',
      // JPEG = BT.601 full range -> Standard-Video BT.709 TV range (sonst verschieben Player/Plattformen die Kontraste)
      '-vf', 'scale=in_range=full:out_range=tv:in_color_matrix=bt601:out_color_matrix=bt709,format=yuv420p',
      '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv',
      '-c:v', 'libx264', '-preset', 'slow', '-crf', '16', '-r', String(FPS), '-movflags', '+faststart', OUT], { stdio: ['pipe', 'inherit', 'inherit'] });
    const n = Math.round(dur * FPS); const t0 = Date.now();
    for (let i = Math.round(FROM * FPS); i < n; i++) {
      const buf = await shoot(i / FPS);
      if (!ff.stdin.write(buf)) await new Promise(r => ff.stdin.once('drain', r));
      if (i % FPS === 0) process.stdout.write(`\r${(i / FPS).toFixed(0)}/${dur}s  ${((Date.now() - t0) / 1000).toFixed(0)}s   `);
    }
    ff.stdin.end();
    await new Promise(r => ff.on('close', r));
    console.log(`\nfertig: ${OUT}`);
  }
  await c.send('Browser.close').catch(() => {});
  chrome.kill(); srv.close();
  setTimeout(() => { try { fs.rmSync(prof, { recursive: true, force: true }); } catch { } process.exit(0); }, 500);
}
main().catch(e => { console.error(e); process.exit(1); });
