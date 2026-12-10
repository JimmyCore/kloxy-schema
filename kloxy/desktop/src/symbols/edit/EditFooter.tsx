import type { SymOverview } from "../ipcLibrary";
import { Btn } from "../../project/projectUi";
import { closePanel } from "../../shell/panels/index";
import { cell } from "../../shell/form";
import type { DrawFor } from "../symbolEditLogic";
import type { EditTab } from "./types";

/** Buttons at the bottom of the editor; they depend on the tab. */
export function EditFooter({ ov, tab, busy, drawFor, dirtyDraw, copyName, setCopyName, canSave, fromSource, onRefresh, onImportDrawing, onSaveDrawAsNew, onSaveDraw, onSaveSelection, typeDirty, onSaveType }: {
  ov: SymOverview | null;
  tab: EditTab;
  busy: boolean;
  drawFor: DrawFor | null;
  dirtyDraw: boolean;
  copyName: string;
  setCopyName: (n: string) => void;
  canSave: boolean;
  fromSource: boolean;
  onRefresh: () => void;
  onImportDrawing: () => void;
  onSaveDrawAsNew: () => void;
  onSaveDraw: () => void;
  onSaveSelection: () => void;
  /** the open device type has unsaved changes */
  typeDirty: boolean;
  onSaveType: () => void;
}) {
  return (
    <>
      <span className="sg-muted sg-mono" style={{ marginRight: "auto", ...cell, minWidth: 0, flex: 1 }} title={ov?.library}>{ov?.library}</span>
      {tab !== "zeichnen" && <Btn onClick={onRefresh}>Aktualisieren</Btn>}
      {tab === "zeichnen" && (
        <>
          <Btn disabled={busy || !drawFor} onClick={() => void onImportDrawing()} title="DXF- oder SVG-Zeichnung als Formen dazunehmen (grosse Pläne werden auf Symbolgrösse verkleinert)">Zeichnung einlesen …</Btn>
          <input className="sg-input" style={{ width: 220, flex: "none" }} value={copyName} placeholder="Name für ein neues Symbol" aria-label="Name des neuen Symbols" onChange={(e) => setCopyName(e.target.value)} />
          <Btn disabled={busy || !copyName.trim() || !drawFor} onClick={() => void onSaveDrawAsNew()} title={drawFor?.id ? "Das Symbol bleibt unverändert; die Zeichnung wird als neues Symbol der Firmenbibliothek gespeichert" : "Als neues Symbol der Firmenbibliothek speichern"}>Als neues Symbol speichern</Btn>
          {!!drawFor?.id && drawFor.own && <Btn primary disabled={busy || !dirtyDraw} onClick={() => void onSaveDraw()} title="Zeichnung und Anschlüsse im Symbol speichern; gesetzte Geräte bekommen die Änderung über „Symbol tauschen“">Speichern</Btn>}
        </>
      )}
      {tab === "auswahl" && <Btn primary disabled={busy || !canSave} onClick={() => void onSaveSelection()} title={!ov?.editable ? "Diese Bibliothek ist nur lesbar: die Firmenbibliothek wählen" : undefined}>{fromSource ? "Kopie speichern" : "Auswahl als Symbol speichern"}</Btn>}
      {tab === "geraetetyp" && <Btn primary disabled={busy || !typeDirty} onClick={() => void onSaveType()} title="Im Katalog der Firma speichern">Gerätetyp speichern</Btn>}
      <Btn onClick={closePanel}>Schliessen</Btn>
    </>
  );
}
