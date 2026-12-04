// Getrennte Programm-Instanz für Aufnahmen: frische Kopie des Demoprojekts, eigene Profile (APPDATA, WebView2), DevTools-Port 9233.
// Nie die Instanz des Nutzers anfassen.
import { spawn } from 'node:child_process';
import { cpSync, rmSync, mkdirSync, readFileSync, writeFileSync, existsSync } from 'node:fs';
import { execSync } from 'node:child_process';

const S = 'C:/Users/ANDRIN~1.WIT/AppData/Local/Temp/claude/f593cf91cd78d559/100b2bcc-1bc2-4ea9-9a37-ff8baabc0c0b/scratchpad';
export const EXE = 'C:/Users/ANDRIN~1.WIT/AppData/Local/Temp/claude/f593cf91cd78d559/100b2bcc-1bc2-4ea9-9a37-ff8baabc0c0b/scratchpad/app/bin/msdesk.exe';
export const DEMO = 'C:/Users/andrin.witschi/Desktop/ki-eplanung/macschema-rs/testdata/Lueftung_Buero.ewf';

/** Nur die zuletzt gestartete Testinstanz beenden (PID in app/pid-rec.txt), nie eine andere. */
export function beende() {
  const f = `${S}/app/pid-rec.txt`;
  if (!existsSync(f)) return;
  const pid = readFileSync(f, 'utf8').trim();
  try { execSync(`taskkill /PID ${pid} /F`, { stdio: 'ignore' }); } catch {}
  rmSync(f, { force: true });
}

export async function starte(page = 100, frisch = true, quelle = DEMO) {
  beende();
  await new Promise((r) => setTimeout(r, 700));
  const take = `${S}/rec/take/${quelle.split(/[\/]/).pop()}`;
  // frisch: ganzer Ordner neu (auch die Begleitdatei mit den Anlagendaten und alte Sicherungen)
  // Browser-Speicher der Testinstanz leeren: Standard-Layout (keine gelösten Reiter), Standard-Ansicht
  if (frisch) rmSync(`${S}/app/wv2/EBWebView/Default/Local Storage`, { recursive: true, force: true });
  // alte KI-Aufträge der Testinstanz weg (sonst «1 wartet» in der Titelleiste)
  if (frisch) rmSync(`${S}/app/appdata/SchemaGPT/auftraege`, { recursive: true, force: true });
  if (frisch) { rmSync(`${S}/rec/take`, { recursive: true, force: true }); mkdirSync(`${S}/rec/take`, { recursive: true }); cpSync(quelle, take, { recursive: true }); const neben = quelle.replace(/.ewf$/, '.schemagpt.json'); if (neben !== quelle && existsSync(neben)) cpSync(neben, take.replace(/.ewf$/, '.schemagpt.json')); const ordner = quelle.replace(/.ewf$/, '.schemagpt'); if (ordner !== quelle && existsSync(ordner)) cpSync(ordner, take.replace(/.ewf$/, '.schemagpt'), { recursive: true }); }
  const env = { ...process.env, APPDATA: `${S}/app/appdata`, WEBVIEW2_USER_DATA_FOLDER: `${S}/app/wv2`, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: '--remote-debugging-port=9233' };
  const p = spawn(EXE, [take.replace(/\//g, '\\'), '--page', String(page)], { env, detached: true, stdio: 'ignore' });
  p.unref();
  writeFileSync(`${S}/app/pid-rec.txt`, String(p.pid));
  for (let i = 0; i < 60; i++) {
    try { const l = await (await fetch('http://127.0.0.1:9233/json')).json(); if (l.find((t) => t.type === 'page')) break; } catch {}
    await new Promise((r) => setTimeout(r, 250));
  }
  return p.pid;
}
