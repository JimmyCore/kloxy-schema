import type { ReactNode } from "react";
import type { SymFinding, SymOverview } from "../ipcLibrary";
import { Btn } from "../../project/projectUi";
import { SymbolCanvas, type SymbolDocModel } from "../SymbolCanvas";
import { devicesLabel, type DrawFor } from "../symbolEditLogic";
import { GRAPHIC } from "../symbolKinds";
import { Findings } from "./Findings";
import { KindPick, TypPick } from "./Pickers";
import { SH } from "./types";

/** Tab "Zeichnen": the drawing surface with kind, article group and the update of devices placed in the project. */
export function DrawTab({ ov, model, drawFor, setDrawFor, findings, uses, busy, dirtyDraw, replaceInProject, conns }: {
  ov: SymOverview;
  model: SymbolDocModel;
  drawFor: DrawFor;
  setDrawFor: (d: DrawFor) => void;
  findings: SymFinding[];
  uses: { id: string; n: number } | null;
  busy: boolean;
  dirtyDraw: boolean;
  replaceInProject: (old: string, neu: string, lib: string) => void;
  /** connections of the device type whose part symbol is drawn */
  conns?: ReactNode;
}) {
  return (
    <SymbolCanvas
      model={model}
      height={`calc(min(${SH}px, 100vh - 220px) - 58px)`}
      fieldKinds={ov.field_kinds}
      aside={
        <>
          <KindPick ov={ov} value={drawFor.kind} onChange={(k) => setDrawFor({ ...drawFor, kind: k ?? GRAPHIC })} />
          <TypPick ov={ov} value={drawFor.typ} onChange={(t) => setDrawFor({ ...drawFor, typ: t })} />
          {conns}
          <Findings list={findings} />
          {!!drawFor.id && uses?.id === drawFor.id && uses.n > 0 && (
            <Btn disabled={busy || dirtyDraw} onClick={() => void replaceInProject(drawFor.id, drawFor.id, drawFor.lib)} title={dirtyDraw ? "Erst speichern" : "Die gesetzten Geräte zeigen danach die gespeicherte Zeichnung; ein Rückgängig-Schritt"}>
              {devicesLabel(uses.n)} im Projekt aktualisieren
            </Btn>
          )}
        </>
      }
    />
  );
}
