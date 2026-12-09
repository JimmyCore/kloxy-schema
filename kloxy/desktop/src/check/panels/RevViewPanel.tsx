import { useEffect, useState } from "react";
import { exportRevPdf, refreshMarks, toggleRevMarks } from "../../commands/check";
import { type RevMark } from "../ipc";
import { proj, type RevInfo, type RevRow } from "../../project/ipc";
import { checkUi, REV_COLORS, useCheckUi } from "../../sheet";
import { centre, frozenRevs, isPageInput, lastFrozenId, markTarget, parsePage, revLabel } from "../checkLogic";
import { useUi, view } from "../../state";
import { Row } from "../../project/PageDialogs";
import { closePanel, openPanel } from "../../shell/panels/index";
import { Btn, Note, Section, useAction, Win } from "../../project/projectUi";
import { Check } from "./Check";

export function RevViewPanel() {
  const marksOn = useCheckUi((s) => s.revMarksOn);
  const marksId = useCheckUi((s) => s.revMarksId);
  const marks = useCheckUi((s) => s.marks);
  const page = useUi((s) => s.page);
  const [info, setInfo] = useState<RevInfo | null>(null);
  const [oldId, setOldId] = useState("");
  const [cmpPage, setCmpPage] = useState(String(page || ""));
  const { err, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      const i = await proj.revisions();
      setInfo(i);
      setOldId(lastFrozenId(i.revisions));
      if (checkUi.get().revMarksOn) await refreshMarks();
    });
  }, []);
  const frozen = frozenRevs(info?.revisions ?? []);
  const pick = (id: string) => {
    checkUi.set({ revMarksId: id });
    void refreshMarks();
  };
  const jump = (m: RevMark) => {
    const t = markTarget(m);
    if (!t.box) return view.sheet?.scrollToPage(t.page);
    view.sheet?.focusOn(t.page, centre(t.box), t.box);
  };
  const compare = () => {
    const n = parsePage(cmpPage);
    if (!oldId || n === null) return;
    checkUi.set({ compare: { id: oldId, page: n } });
    openPanel("rev.compare");
  };
  return (
    <Win
      title="Revisionen im Blatt"
      width={680}
      height={460}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn disabled={!info?.tracking} onClick={() => void exportRevPdf(marksId || undefined)} title="Änderungsliste und die geänderten Blätter mit Wolken als PDF">Revisions-PDF …</Btn>
          <Btn onClick={() => openPanel("proj.revisions")}>Revisionen …</Btn>
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Schliessen</Btn>
        </>
      }
    >
      {info && !info.tracking && <Note>Revisionsverwaltung nicht gestartet (Fenster «Revisionen»).</Note>}
      {info?.tracking && (
        <>
          <Section>Änderungen im Blatt markieren</Section>
          <Check label="Wolken in den Blättern zeigen (neu grün, geändert orange, verschoben blau, entfallen rot)" checked={marksOn} onChange={(v) => void toggleRevMarks(v)} />
          <Row label="Revision">
            <select className="sg-input" value={marksId} aria-label="Revision" onChange={(e) => pick(e.target.value)}>
              <option value="">{info.open ? `Offene Revision (Index ${info.next_index}): aktuelle Änderungen` : "Letzte Revision"}</option>
              {frozen.map((r: RevRow) => (
                <option key={r.id} value={r.id}>{revLabel(r)}</option>
              ))}
            </select>
          </Row>
          {marksOn && marks && marks.message && <Note>{marks.message}</Note>}
          {marksOn && marks && marks.marks.length > 0 && (
            <div style={{ maxHeight: 190, overflow: "auto", borderTop: "1px solid var(--line)", borderBottom: "1px solid var(--line)" }}>
              <table className="sg-table">
                <thead><tr><th style={{ width: 52 }}>Blatt</th><th style={{ width: 96 }}>Art</th><th>Änderung</th></tr></thead>
                <tbody>
                  {marks.marks.map((m, i) => (
                    <tr key={i} style={{ cursor: m.page > 0 ? "pointer" : "default" }} onClick={() => m.page > 0 && jump(m)}>
                      <td className="mono sg-muted">{m.page > 0 ? m.page : "–"}</td>
                      <td style={{ color: REV_COLORS[m.kind] }}>{m.kind}</td>
                      <td style={{ whiteSpace: "normal", userSelect: "text" }}>{m.what}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          <Section>Vergleich mit einem früheren Index</Section>
          {frozen.length === 0 ? (
            <Note>Noch kein freigegebener Stand zum Vergleichen.</Note>
          ) : (
            <>
              <Row label="Früherer Stand">
                <select className="sg-input" value={oldId} aria-label="Früherer Stand" onChange={(e) => setOldId(e.target.value)}>
                  {frozen.map((r) => (
                    <option key={r.id} value={r.id}>{revLabel(r)}</option>
                  ))}
                </select>
              </Row>
              <Row label="Blatt"><input className="sg-input sg-mono" style={{ width: 84 }} value={cmpPage} aria-label="Blatt" onChange={(e) => isPageInput(e.target.value) && setCmpPage(e.target.value)} /></Row>
              <div style={{ padding: "0 var(--form-pad)" }}><Btn disabled={busy || !cmpPage} onClick={compare} title="Das Blatt im alten Stand und heute nebeneinander, Änderungen farbig">Seite an Seite …</Btn></div>
            </>
          )}
        </>
      )}
    </Win>
  );
}
