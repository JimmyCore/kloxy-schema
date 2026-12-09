// Window "Typical einfügen": a ready group of symbols, pipes and data points on a principle sheet.

import { useEffect, useState } from "react";
import { execKernel } from "../../commands/registry";
import { store } from "../../state";
import { closePanel } from "../../shell/panels/index";
import { Row } from "../../project/PageDialogs";
import { Btn, Note, Section, useAction, Win } from "../../project/projectUi";
import { settingsIpc, type TypicalList } from "../ipc";
import { typicalCanInsert, typicalError, typicalInsertArg, typicalPage, typicalPickArg, typicalPlace, typicalPlaceText, typicalSummary } from "../settingsLogic";

/** Place where the typical goes: the pointer was there (context menu), else bottom left. */
let typicalAt: { page: number; x: number; y: number } | null = null;

/** Open the "insert typical" window with the place of the right click (the middle of the typical). */
export function openTypical(at?: { page: number; x: number; y: number }) {
  typicalAt = typicalPlace(at);
  store.set({ panel: "pr.typical" });
}

export function TypicalPanel() {
  const [info, setInfo] = useState<TypicalList | null>(null);
  const [sel, setSel] = useState(0);
  const [anl, setAnl] = useState("");
  const { err, busy, run } = useAction();
  const at = typicalAt;
  useEffect(() => {
    void run(async () => {
      const l = await settingsIpc.typicalList();
      setInfo(l);
      setAnl(l.default_plant);
    });
  }, []);
  const t = info?.typicals[sel];
  const page = typicalPage(at, info);
  const ok = typicalCanInsert(t, anl, info);
  const go = () =>
    run(async () => {
      if (!t) return;
      const r = await execKernel("pr.typical", typicalInsertArg(t.id, anl, page, at));
      if (!r.ok) throw new Error(r.message);
      closePanel();
    });
  const pick = () =>
    run(async () => {
      if (!t) return;
      const r = await execKernel("tool.typical", typicalPickArg(t.id, anl));
      if (!r.ok) throw new Error(r.message);
      closePanel();
    });
  return (
    <Win
      title="Typical einfügen"
      width={580}
      hint="Fertige Gruppe mit Symbolen, Rohren und Datenpunkten; ein Rückgängig-Schritt."
      error={err || typicalError(info, !!at)}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Abbrechen</Btn>
          {!at && <Btn disabled={busy || !ok} onClick={() => void pick()}>Mit Maus setzen</Btn>}
          <Btn primary disabled={busy || !ok} onClick={() => void go()}>Einfügen</Btn>
        </>
      }
    >
      {!info ? (
        <Note>Wird geladen …</Note>
      ) : (
        <>
          <Section>Typical</Section>
          <div style={{ display: "grid", gap: 2, padding: "0 var(--form-pad)" }}>
            {info.typicals.map((x, i) => (
              <div key={x.id} role="button" tabIndex={0} className={`sg-mi${i === sel ? " is-hover" : ""}`} style={{ gridTemplateColumns: "1fr", fontWeight: i === sel ? 600 : 400, borderRadius: 2 }} onClick={() => setSel(i)} onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && setSel(i)}>
                {x.name}
              </div>
            ))}
          </div>
          {t && (
            <>
              <Note>{t.description}</Note>
              <Note>{typicalSummary(t)}</Note>
            </>
          )}
          <Section>Ziel</Section>
          <Row label="Anlage">
            <div style={{ display: "flex", gap: 6 }}>
              <input className="sg-input sg-mono" value={anl} placeholder="z. B. H12" onChange={(e) => setAnl(e.target.value)} aria-label="Anlage" />
              {info.plants.length > 0 && (
                <select className="sg-input" style={{ width: 140 }} value="" aria-label="Anlage aus dem Projekt" onChange={(e) => e.target.value && setAnl(e.target.value)}>
                  <option value="">aus Projekt …</option>
                  {info.plants.map((p) => <option key={p} value={p}>{p}</option>)}
                </select>
              )}
            </div>
          </Row>
          <Note under>{typicalPlaceText(page, at)}</Note>
        </>
      )}
    </Win>
  );
}
