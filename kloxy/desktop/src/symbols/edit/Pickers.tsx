// Small pickers shared by the editor tabs: group, kind and article group of a symbol.

import type { SymOverview } from "../ipcLibrary";
import { cleanLetter, concreteKind, kindFromSelect, kindLetter, kindRow, kindSelectValue, RAW_KIND } from "../symbolEditLogic";
import { kindText, type SymKindOf } from "../symbolKinds";

/** Group of the company library: an existing one or a new one (code and name). */
export function GroupPick({ ov, group, groupName, onChange }: { ov: SymOverview; group: string; groupName: string; onChange: (code: string, name: string) => void }) {
  const known = ov.groups.some((g) => g.code === group);
  return (
    <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
      <select className="sg-input" value={known ? group : "__neu"} aria-label="Gruppe" onChange={(e) => onChange(e.target.value === "__neu" ? "" : e.target.value, "")}>
        {ov.groups.map((g) => <option key={g.code} value={g.code}>{g.code} {g.name}</option>)}
        <option value="__neu">Neue Gruppe …</option>
      </select>
      {!known && (
        <>
          <input className="sg-input sg-mono" style={{ width: 70, flex: "none" }} value={group} maxLength={3} placeholder="Code" aria-label="Code der neuen Gruppe" onChange={(e) => onChange(e.target.value.toUpperCase(), groupName)} />
          <input className="sg-input" value={groupName} placeholder="Name der Gruppe" aria-label="Name der neuen Gruppe" onChange={(e) => onChange(group, e.target.value)} />
        </>
      )}
    </div>
  );
}

const AUTO = "__auto";

/** Kind from the kinds table; for kinds with a designation letter (device M, B …) the letter beside it. */
export function KindPick({ ov, value, auto, onChange }: { ov: SymOverview; value: SymKindOf | null; auto?: boolean; onChange: (k: SymKindOf | null) => void }) {
  const row = value === null ? undefined : kindRow(ov.kinds, value);
  const letter = kindLetter(row, value);
  return (
    <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
      <select
        className="sg-input"
        value={kindSelectValue(value, row, AUTO)}
        aria-label="Art"
        onChange={(e) => onChange(kindFromSelect(ov.kinds, e.target.value, AUTO, value))}
      >
        {auto && <option value={AUTO}>automatisch (Gerät, wenn Anschlüsse da sind)</option>}
        {!row && value !== null && <option value={RAW_KIND}>{kindText(value)}</option>}
        {ov.kinds.map((k) => <option key={k.key} value={k.key}>{k.label}</option>)}
      </select>
      {row?.letter_free && (
        <input className="sg-input sg-mono" style={{ width: 44, flex: "none" }} value={letter} maxLength={2} aria-label="Kennbuchstabe" title="Kennbuchstabe (IEC 81346: M Motor, B Fühler, K Schütz …)" onChange={(e) => onChange(concreteKind(row, cleanLetter(e.target.value)))} />
      )}
    </div>
  );
}

/** Article group: free text, with suggestions from article data and libraries. */
export function TypPick({ ov, value, onChange }: { ov: SymOverview; value: string; onChange: (t: string) => void }) {
  return (
    <>
      <input className="sg-input sg-mono" list="sym-article-groups" value={value} placeholder="keine" aria-label="Artikelgruppe" title="Artikelgruppe: setzt das Gerät nur Artikel dieser Gruppe" onChange={(e) => onChange(e.target.value)} />
      <datalist id="sym-article-groups">{ov.article_groups.map((g) => <option key={g} value={g} />)}</datalist>
    </>
  );
}
