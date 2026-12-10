// Window "Aggregat umbenennen": number and name of an aggregate, with a preview of what changes.

import { useEffect, useState } from "react";
import { execKernel } from "../../commands/registry";
import { closePanel } from "../../shell/panels/index";
import { Row } from "../../project/PageDialogs";
import { Btn, Note, Section, useAction, Win } from "../../project/projectUi";
import { settingsIpc, type RenameInfo, type RenamePreview } from "../ipc";
import { aggregateLabel, previewEdits, previewIsHint, renameArg, renameError, renameFields } from "../settingsLogic";

export function RenamePanel() {
  const [info, setInfo] = useState<RenameInfo | null>(null);
  const [id, setId] = useState<number | null>(null);
  const [num, setNum] = useState("");
  const [name, setName] = useState("");
  const [prev, setPrev] = useState<RenamePreview | null>(null);
  const { err, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      const i = await settingsIpc.renameInfo();
      setInfo(i);
      pick(i, i.selected);
    });
  }, []);
  const pick = (i: RenameInfo, to: number | null) => {
    const f = renameFields(i, to);
    setId(to);
    setNum(f.num);
    setName(f.name);
  };
  // preview after every input (the core changes nothing)
  useEffect(() => {
    if (id === null) return;
    let alive = true;
    const t = setTimeout(() => void settingsIpc.renamePreview(id, num.trim() || null, name).then((p) => alive && setPrev(p)).catch(() => undefined), 120);
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, [id, num, name]);
  const a = info?.rows.find((r) => r.id === id);
  const go = () =>
    run(async () => {
      if (id === null) return;
      const r = await execKernel("pr.rename", renameArg(id, num, name));
      if (!r.ok) throw new Error(r.message);
      closePanel();
    });
  return (
    <Win
      title="Aggregat umbenennen"
      width={560}
      hint="Ändert Anlagenmodell und Spaltentitel; Kennzeichen und freie Texte bleiben."
      error={err || renameError(info)}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Abbrechen</Btn>
          <Btn primary disabled={busy || !prev?.ok} onClick={() => void go()}>Umbenennen</Btn>
        </>
      }
    >
      {!info ? (
        <Note>Wird geladen …</Note>
      ) : (
        <>
          <Row label="Aggregat">
            <select className="sg-input" value={id ?? ""} aria-label="Aggregat" onChange={(e) => pick(info, parseInt(e.target.value, 10))}>
              {info.rows.map((r) => <option key={r.id} value={r.id}>{aggregateLabel(r)}</option>)}
            </select>
          </Row>
          <Row label="Nummer">
            <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
              <span className="sg-mono" style={{ color: "var(--ink-muted)" }}>{a?.code}</span>
              <input className="sg-input sg-mono" style={{ width: 96 }} value={num} placeholder="z. B. 5" onChange={(e) => setNum(e.target.value)} aria-label="Nummer" />
            </div>
          </Row>
          <Row label="Bezeichnung"><input className="sg-input" value={name} placeholder="z. B. Umwälzpumpe" onChange={(e) => setName(e.target.value)} aria-label="Bezeichnung" /></Row>
          <Section>Was sich ändert</Section>
          <div style={{ minHeight: 120, display: "grid", gap: 2, alignContent: "start", padding: "0 var(--form-pad)" }}>
            {!prev ? null : prev.ok ? (
              <>
                <div className="sg-mono">{prev.old_tag} {prev.old_name}  →  {prev.new_tag} {prev.new_name}</div>
                {prev.edits.length === 0 && <div className="sg-muted">Im Schema steht das Aggregat nirgends, nur das Modell ändert sich.</div>}
                {previewEdits(prev).shown.map((e, i) => (
                  <div key={i} className="sg-muted" style={{ fontSize: 11 }}>Blatt {e.page}: {e.old} → {e.new}</div>
                ))}
                {previewEdits(prev).more > 0 && <div className="sg-muted" style={{ fontSize: 11 }}>… und {previewEdits(prev).more} weitere</div>}
              </>
            ) : (
              <div style={{ color: previewIsHint(prev) ? "var(--ink-muted)" : "var(--danger)" }}>{prev.message}</div>
            )}
          </div>
        </>
      )}
    </Win>
  );
}
