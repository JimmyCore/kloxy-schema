// Verteilt design/feldbus.css an Webseite und Programm. Aufruf: node design/sync.mjs
// Mit --pruefen: nur vergleichen, Exit-Code 1 wenn eine Kopie veraltet ist.
import { readFileSync, writeFileSync, existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const hier = dirname(fileURLToPath(import.meta.url));
const wurzel = join(hier, '..');
const quelle = readFileSync(join(hier, 'feldbus.css'), 'utf8');
const kopf = '/* GENERIERT aus design/feldbus.css mit `node design/sync.mjs`. Nicht von Hand ändern. */\n';
const inhalt = kopf + quelle;

const ziele = ['website/src/styles/feldbus.css', 'kloxy-rs/desktop/src/design/feldbus.css'];
const pruefen = process.argv.includes('--pruefen');
let veraltet = 0;
for (const z of ziele) {
  const pfad = join(wurzel, z);
  const alt = existsSync(pfad) ? readFileSync(pfad, 'utf8') : '';
  if (alt === inhalt) { console.log('aktuell  ', z); continue; }
  if (pruefen) { console.log('VERALTET ', z); veraltet++; continue; }
  writeFileSync(pfad, inhalt);
  console.log('geschrieben', z);
}
process.exit(veraltet ? 1 : 0);
