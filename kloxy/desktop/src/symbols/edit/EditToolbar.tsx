import type { SymOverview } from "../ipcLibrary";
import { Seg, Toolbar, cell } from "../../shell/form";
import { drawTitle, type DrawFor } from "../symbolEditLogic";
import type { EditTab } from "./types";

/** Top line of the editor: library, new symbol by kind, search or tab info, and the tab switch. */
export function EditToolbar({ ov, tab, goTab, q, setQ, drawFor, dirtyDraw, onLibrary, onNewFromKind }: {
  ov: SymOverview | null;
  tab: EditTab;
  goTab: (t: EditTab) => void;
  q: string;
  setQ: (q: string) => void;
  drawFor: DrawFor | null;
  dirtyDraw: boolean;
  /** another library chosen (the caller drops the selection) */
  onLibrary: (path: string) => void;
  onNewFromKind: (key: string) => void;
}) {
  const s = ov?.selection;
  return (
    <Toolbar>
      <select className="sg-input" style={{ width: 230, flex: "none" }} value={ov?.library ?? ""} aria-label="Bibliothek" onChange={(e) => onLibrary(e.target.value)}>
        {(ov?.libraries ?? []).map((l) => <option key={l.path} value={l.path}>{l.name}{l.editable ? " (Firma)" : ""}, {l.symbols}</option>)}
      </select>
      {ov && ov.kinds.length > 0 && (
        <select className="sg-input" style={{ width: 120, flex: "none" }} value="" aria-label="Neues Symbol nach Art" title="Neues Symbol aus der Vorlage einer Art: Anschlüsse, Pflichtfelder und Kontaktspiegel sind schon da" onChange={(e) => e.target.value && void onNewFromKind(e.target.value)}>
          <option value="">Neu …</option>
          {ov.kinds.map((k) => <option key={k.key} value={k.key}>{k.label}</option>)}
        </select>
      )}
      {tab === "bibliothek" && <input className="sg-input" style={{ flex: 1 }} autoFocus value={q} placeholder="Suchen: Kennung, Name, Gruppe" aria-label="Symbol suchen" onChange={(e) => setQ(e.target.value)} />}
      {tab === "auswahl" && <span className="sg-muted" style={{ flex: 1, ...cell }} title={s?.text}>{s?.text}</span>}
      {tab === "zeichnen" && <span className="sg-muted" style={{ flex: 1, ...cell }}>{drawTitle(drawFor, dirtyDraw, ov?.kinds ?? [])}</span>}
      {tab === "geraetetyp" && <span style={{ flex: 1 }} />}
      <Seg value={tab} onChange={goTab} items={[["bibliothek", `Bibliothek ${ov?.total ?? 0}`], ["auswahl", "Auswahl speichern"], ["zeichnen", "Zeichnen"], ["geraetetyp", "Gerätetyp"]]} />
    </Toolbar>
  );
}
