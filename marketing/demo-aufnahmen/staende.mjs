// Zwischenstände des Beispielprojekts «Mehrzweckhalle Nord»: jede Szene startet aus ihrem Stand (stand/0 … stand/3).
// 0 leer (Kennzeichen nach Pfad), 1 + Lüftungsgerät im Prinzip, 2 + drei Motorabgänge auf 102, 3 + zwei Temperaturfühler auf 104.
import { vorbereiten } from './vorbereiten.mjs';
import { beende } from './instanz.mjs';
import { schlaf } from './lib.mjs';
import { cpSync, rmSync, mkdirSync, existsSync } from 'node:fs';
const S = 'C:/Users/ANDRIN~1.WIT/AppData/Local/Temp/claude/f593cf91cd78d559/100b2bcc-1bc2-4ea9-9a37-ff8baabc0c0b/scratchpad';
const NAME = 'Mehrzweckhalle_Nord';
export const STAND = (n) => `${S}/rec/stand/${n}/${NAME}.ewf`;
export const POS = {
  typical: [840, 600],                       // Mitte des Prinzipblatts (pt von oben)
  kits: [380, 780, 1180],                    // Pfade 2, 4, 6 auf 102
  chain: [['L01.TF02', 380], ['L01.TF01', 780]],     // Pfade 2 und 4 auf 104
  fuehler: 'Fühler PT100',
  klemmen: 760,                               // Klemmenlinie auf 104 (pt von unten)
};
if (process.argv[1].endsWith('staende.mjs')) {
  const c = await vorbereiten(100, null, { links: true, rechts: false }, `${S}/rec/proj/${NAME}.ewf`);
  const K = (id, arg) => c.ev(`window.__sg.execKernel(${JSON.stringify(id)}, ${JSON.stringify(arg ?? '')}).then(r => (r.ok ? '' : 'FEHLER ') + r.message, e => 'ERR ' + e)`);
  const sichere = async (n) => {
    console.log('save', n, await K('file.save'));
    await schlaf(500);
    rmSync(`${S}/rec/stand/${n}`, { recursive: true, force: true }); mkdirSync(`${S}/rec/stand/${n}`, { recursive: true });
    cpSync(`${S}/rec/take/${NAME}.ewf`, STAND(n), { recursive: true });
    cpSync(`${S}/rec/take/${NAME}.schemagpt.json`, `${S}/rec/stand/${n}/${NAME}.schemagpt.json`);
    if (existsSync(`${S}/rec/take/${NAME}.schemagpt`)) cpSync(`${S}/rec/take/${NAME}.schemagpt`, `${S}/rec/stand/${n}/${NAME}.schemagpt`, { recursive: true });
  };
  // Versionen: jeder Schritt wird festgehalten (Revisionsbaum im Reiter «Versionen»), mit einem Zweig
  const V = (text) => K('ver.save', text).then((m) => console.log('version', text, m));
  const versionen = () => c.ev(`window.__TAURI_INTERNALS__.invoke('versions')`);
  console.log('pfad', await K('proj.tagrule', 'pfad'));
  await V('Formular, Einspeisung und SPS-Station');
  await sichere(0);
  console.log('typ', await K('pr.typical', `typ=lueftungsgeraet-wrg;blatt=100;anlage=L01;mitte=${POS.typical}`));
  await V('Lüftungsgerät mit WRG');
  await sichere(1);
  await c.ev(`window.__sg.view.sheet.scrollToPage(102, false), 1`); await schlaf(600);
  await c.ev(`window.__sg.store.set({}), 1`);
  for (const x of POS.kits) console.log('kit', await K('insert.kit', `Motorabgang 3~@${x}`));
  await K('tool.select');
  await V('Motorabgänge Ventilatoren');
  const basis = (await versionen()).head;
  // Variante: Elektro-Nachheizung, dann doch nicht (zurück auf die Motorabgänge, der Zweig bleibt im Baum)
  console.log('variante', await K('insert.kit', 'Heizung 3~@1500'));
  await K('tool.select');
  await V('Variante Elektro-Nachheizung');
  await schlaf(1200);
  console.log('zurück', await c.ev(`window.__TAURI_INTERNALS__.invoke('ver_restore', { id: ${JSON.stringify(basis)} }).then((r) => r.message, (e) => 'ERR ' + e)`));
  await schlaf(800);
  await sichere(2);
  for (const [aks, x] of POS.chain) console.log('chain', await K('pr.chain', `aks=${aks};geraet=${POS.fuehler};blatt=104;x=${x};y=${POS.klemmen}`));
  await V('Temperaturfühler Zuluft und Aussenluft');
  await sichere(3);
  console.log('baum', JSON.stringify((await versionen()).rows.map((r) => [r.lane, r.message, r.head])));
  c.schliessen(); beende(); process.exit(0);
}
