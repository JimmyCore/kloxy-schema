import type { SymRow } from "../ipcLibrary";
import { cell } from "../../shell/form";
import { emptyListText, kindLabel, type EditState } from "../symbolEditLogic";
import { SymbolDetail } from "./SymbolDetail";

type DetailProps = Parameters<typeof SymbolDetail>[0];
type LibraryTabProps = Omit<DetailProps, "sel" | "ed"> & { q: string; choose: (s: SymRow) => void; sel: SymRow | null; ed: EditState | null };

/** Tab "Bibliothek": the symbol list of the chosen library and, beside it, the detail of the selected symbol. */
export function LibraryTab({ ov, q, sel, ed, choose, openDraw, ...detail }: LibraryTabProps) {
  return (
    <div style={{ display: "grid", gridTemplateColumns: sel ? "1fr 330px" : "1fr" }}>
      <table className="sg-table" style={{ tableLayout: "fixed", alignSelf: "start" }}>
        <colgroup><col style={{ width: 76 }} /><col /><col style={{ width: 130 }} /><col style={{ width: 80 }} /><col style={{ width: 50 }} /></colgroup>
        <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Kennung</th><th>Name</th><th>Gruppe</th><th>Art</th><th>Anschl.</th></tr></thead>
        <tbody>
          {ov.symbols.map((x) => (
            <tr key={x.id} className={sel?.id === x.id ? "is-selected" : undefined} style={{ cursor: "pointer" }} onClick={() => choose(x)} onDoubleClick={() => void openDraw(x)}>
              <td className="mono" style={{ paddingLeft: "var(--form-pad)" }}>{x.id}</td>
              <td style={cell} title={x.name}>{x.name}</td>
              <td className="sg-muted" style={cell} title={x.group_name}>{x.group_name}</td>
              <td className="sg-muted" style={cell} title={`${x.kind.family} ${x.kind.role}`}>{kindLabel(ov.kinds, x.kind)}</td>
              <td className="mono sg-muted">{x.pins.length}</td>
            </tr>
          ))}
          {ov.symbols.length === 0 && <tr><td colSpan={5} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>{emptyListText(ov, q)}</td></tr>}
          {ov.total > ov.symbols.length && <tr><td colSpan={5} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>… {ov.total - ov.symbols.length} weitere: Suche eingrenzen</td></tr>}
        </tbody>
      </table>
      {sel && ed && <SymbolDetail ov={ov} sel={sel} ed={ed} openDraw={openDraw} {...detail} />}
    </div>
  );
}
