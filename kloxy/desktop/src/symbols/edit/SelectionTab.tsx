import type { SymOverview } from "../../catalog/ipc";
import { Row } from "../../project/PageDialogs";
import { Btn, Section } from "../../project/projectUi";
import { Check, cell } from "../../shell/form";
import { sourceText, type SaveState } from "../symbolEditLogic";
import { GroupPick, KindPick } from "./Pickers";
import { PinEditor } from "./PinEditor";

/** Tab "Auswahl speichern": the selection in the sheet (or a copied symbol) becomes a new symbol of the company library. */
export function SelectionTab({ ov, sv, setSv }: { ov: SymOverview; sv: SaveState; setSv: (s: SaveState) => void }) {
  const s = ov.selection;
  const fromSource = !!sv.source;
  return (
    <>
      {fromSource ? (
        <Row label="Vorlage"><div style={{ display: "flex", gap: 8, alignItems: "center" }}><span className="sg-mono">{sv.source}</span><Btn onClick={() => setSv({ ...sv, source: "" })} title="Statt der Vorlage die Auswahl im Blatt nehmen">Vorlage lösen</Btn></div></Row>
      ) : (
        <Row label="Quelle"><span className="sg-muted" style={cell}>{sourceText(s)}</span></Row>
      )}
      <Row label="Name"><input className="sg-input" autoFocus value={sv.name} aria-label="Name des Symbols" onChange={(e) => setSv({ ...sv, name: e.target.value })} /></Row>
      <Row label="Gruppe"><GroupPick ov={ov} group={sv.group} groupName={sv.groupName} onChange={(g, n) => setSv({ ...sv, group: g, groupName: n })} /></Row>
      <Row label="Art"><KindPick ov={ov} auto value={sv.kind} onChange={(k) => setSv({ ...sv, kind: k })} /></Row>
      {!fromSource && s?.kind === "formen" && (
        <Row label="Einfügepunkt">
          <div style={{ display: "flex", gap: 16, alignItems: "center" }}>
            <select className="sg-input" style={{ width: 160, flex: "none" }} value={sv.anchor} aria-label="Einfügepunkt" onChange={(e) => setSv({ ...sv, anchor: e.target.value as "oben" | "mitte" })}>
              <option value="oben">oben in der Mitte</option>
              <option value="mitte">Mitte</option>
            </select>
            <Check label="Textfelder anfügen" value={sv.fields} onChange={(v) => setSv({ ...sv, fields: v })} title="Kennzeichen, Text 1, Bezeichnung und Typ links neben das Symbol" />
          </div>
        </Row>
      )}
      <Section>Anschlüsse {fromSource || s?.kind === "geraet" ? "(leer: die der Vorlage)" : ""}</Section>
      <PinEditor pins={sv.pins} onChange={(pins) => setSv({ ...sv, pins })} />
    </>
  );
}
