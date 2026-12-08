// Einstellungen › Bibliotheken (Plan S8.4): alle Symbolbibliotheken in ihrer Reihenfolge mit Name, ein/aus und Zahl.
// Die Reihenfolge gilt in Suche, Explorer und KI; eine ausgeschaltete wird nirgends angeboten, ihre Symbole bleiben
// gesetzt. Fremde Symbole mit eigener Fassung (gleiche Art, Anschlüsse und Name) blendet der Kern aus. Die Logik liegt im
// Kern (`mscore::symlibs`); hier stehen Liste und Knöpfe. Das Fachgebiet (Elektro, Prinzip) gilt statt des Namens: so
// landet auch eine Kundenbibliothek «Lüftung» im Prinzipschema.

import { open } from "@tauri-apps/plugin-dialog";
import { ArrowDown, ArrowUp, Export, X } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { symbolsIpc, type LibField, type LibList, type LibPref, type LibRow } from "../../ipc_symbols";
import { Check } from "./controls";
import { Btn, Note, Section } from "./projectUi";
import { exportSymbols, openSymbolImport } from "./SymbolIoPanels";

const prefsOf = (libs: LibRow[]): LibPref[] => libs.map((l) => ({ key: l.key, name: l.name === l.default_name ? "" : l.name, off: l.off, field: l.field }));

const FIELDS: [LibField, string][] = [
  ["auto", "Automatisch"],
  ["elektro", "Elektro"],
  ["prinzip", "Prinzip"],
];

/** Was «Automatisch» ergibt, und wie viele Prinzip-Symbole die Bibliothek hat. */
const fieldTip = (l: LibRow) => `Fachgebiet${l.field === "auto" ? " (am Namen der Gruppe erkannt)" : ""}: ${l.principle} von ${l.count} Symbolen im Prinzipschema`;

/** Name einer Bibliothek: gilt beim Verlassen des Felds oder mit Enter, leer = Ordnername. */
function NameField({ row, onName }: { row: LibRow; onName: (name: string) => void }) {
  const [v, setV] = useState(row.name);
  useEffect(() => setV(row.name), [row.name]);
  const commit = () => v.trim() !== row.name && onName(v.trim());
  return (
    <input
      className="sg-input"
      value={v}
      placeholder={row.default_name}
      aria-label={`Name der Bibliothek ${row.default_name}`}
      title={row.path}
      onChange={(e) => setV(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") commit();
        if (e.key === "Escape") setV(row.name);
      }}
      style={{ minWidth: 0, opacity: row.off ? 0.55 : 1 }}
    />
  );
}

export function LibrariesPane() {
  const [list, setList] = useState<LibList | null>(null);
  const [err, setErr] = useState("");
  const run = (p: Promise<LibList>) => {
    setErr("");
    p.then(setList).catch((e) => setErr(String(e instanceof Error ? e.message : e)));
  };
  useEffect(() => run(symbolsIpc.libraries()), []);
  if (!list) return <Note>{err || "Lädt …"}</Note>;
  const libs = list.libs;
  const save = (next: LibRow[], show = list.show_duplicates) => run(symbolsIpc.librariesSet(prefsOf(next), show));
  const patch = (i: number, p: Partial<LibRow>) => save(libs.map((l, k) => (k === i ? { ...l, ...p, name: p.name === "" ? l.default_name : (p.name ?? l.name) } : l)));
  const move = (i: number, d: -1 | 1) => {
    const next = [...libs];
    [next[i], next[i + d]] = [next[i + d], next[i]];
    save(next);
  };
  const add = () =>
    void open({ directory: true, multiple: false, title: "Symbolbibliothek (Ordner .ewl)" }).then((d) => {
      if (d && !Array.isArray(d)) run(symbolsIpc.libraryAdd(d));
    });
  const shadowed = libs.reduce((n, l) => n + l.shadowed, 0);
  return (
    <>
      <Section>Bibliotheken</Section>
      <div role="list" aria-label="Symbolbibliotheken" style={{ display: "grid", gap: 4, padding: "0 var(--form-pad)" }}>
        {libs.map((l, i) => (
          <div key={l.path} role="listitem" style={{ display: "grid", gridTemplateColumns: "auto minmax(0, 1fr) 104px 92px auto auto auto auto", gap: 6, alignItems: "center", minHeight: 28 }}>
            <input type="checkbox" checked={!l.off} aria-label={`${l.name} anbieten`} title={l.off ? "Aus: nirgends angeboten, gesetzte Symbole bleiben" : "An"} onChange={(e) => patch(i, { off: !e.target.checked })} />
            <NameField row={l} onName={(name) => patch(i, { name })} />
            <select className="sg-input" value={l.field} aria-label={`Fachgebiet von ${l.name}`} title={fieldTip(l)} onChange={(e) => patch(i, { field: e.target.value as LibField })} style={{ minWidth: 0, opacity: l.off ? 0.55 : 1 }}>
              {FIELDS.map(([v, t]) => (
                <option key={v} value={v}>
                  {t}
                </option>
              ))}
            </select>
            <span className="sg-muted sg-mono" style={{ fontSize: 11, textAlign: "right", whiteSpace: "nowrap" }} title={l.shadowed ? `${l.shadowed} mit eigener Fassung ausgeblendet` : l.own ? "eigene Bibliothek" : ""}>
              {l.shadowed && !list.show_duplicates ? `${l.count - l.shadowed}/${l.count}` : l.count}
            </span>
            <button type="button" className="sg-btn sg-btn--icon" disabled={i === 0} aria-label={`${l.name} nach oben`} title="Nach oben" onClick={() => move(i, -1)}>
              <ArrowUp size={14} />
            </button>
            <button type="button" className="sg-btn sg-btn--icon" disabled={i === libs.length - 1} aria-label={`${l.name} nach unten`} title="Nach unten" onClick={() => move(i, 1)}>
              <ArrowDown size={14} />
            </button>
            <button type="button" className="sg-btn sg-btn--icon" aria-label={`${l.name} als Paket ausgeben`} title="Als Paket ausgeben …" onClick={() => void exportSymbols({ library: l.path, sector: null, group: null }, l.name, false)}>
              <Export size={14} />
            </button>
            <button type="button" className="sg-btn sg-btn--icon" disabled={!l.added} aria-label={`${l.name} entfernen`} title={l.added ? "Entfernen (der Ordner bleibt)" : "Nur hinzugefügte lassen sich entfernen, die übrigen ausschalten"} onClick={() => run(symbolsIpc.libraryRemove(l.path))}>
              <X size={14} />
            </button>
          </div>
        ))}
      </div>
      <div className="sg-note is-under" style={{ display: "flex", gap: 6 }}>
        <Btn onClick={add}>Hinzufügen …</Btn>
        <Btn onClick={() => openSymbolImport()}>Symbole einlesen …</Btn>
      </div>
      <Section>Doppelte</Section>
      <Check checked={list.show_duplicates} onChange={(v) => save(libs, v)} hint={`Fremde Symbole mit gleicher Art, gleichen Anschlüssen und gleichem Namen wie ein eigenes${shadowed && !list.show_duplicates ? ` (${shadowed} ausgeblendet)` : ""}`}>
        Auch fremde Symbole mit eigener Fassung zeigen
      </Check>
      {err && <Note>{err}</Note>}
    </>
  );
}
