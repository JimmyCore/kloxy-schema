// Window «Dokumente und Planversand»: a document per sheet with number, revision and release, documents without a
// sheet (reports, function descriptions) held the same way, and what each party holds of them. Documents are chosen with the boxes and issued to a party; a revision that is newer than the issued
// one shows as outdated. Every change is one undo step.

import { useEffect, useState } from "react";
import type { CommandOut } from "../../ipc";
import { closePanel, openPanel } from "../../shell/panels/index";
import { onFocus, takeFocus } from "../focus";
import { documentIn, heldBy, holders, issueProblem, outdatedFor, type DocumentIn, type DocumentsOut, type Purpose } from "../documents";
import { proj } from "../ipc";
import { afterChange, Btn, Note, Section, useAction, Win } from "../projectUi";
import "../addressBook.css";
import "../buildings.css";
import "../documents.css";

export function DocumentsPanel() {
  const [data, setData] = useState<DocumentsOut | null>(null);
  const [cur, setCur] = useState<string | null>(null);
  const [draft, setDraft] = useState<DocumentIn | null>(null);
  const [chosen, setChosen] = useState<string[]>([]);
  const [to, setTo] = useState("");
  const [purpose, setPurpose] = useState<Purpose>("execution");
  const [note, setNote] = useState("");
  const { err, setErr, busy, run } = useAction();

  const load = async (keep: string | null, last = false) => {
    const d = await proj.documents();
    setData(d);
    if (!to && d.parties[0]) setTo(d.parties[0][0]);
    const pick = last ? (d.documents[d.documents.length - 1]?.id ?? null) : keep && d.documents.some((x) => x.id === keep) ? keep : (d.documents[0]?.id ?? null);
    setCur(pick);
    const row = d.documents.find((x) => x.id === pick);
    setDraft(row ? documentIn(row) : null);
    setChosen((c) => c.filter((id) => d.documents.some((x) => x.id === id)));
  };
  useEffect(() => {
    void run(() => load(takeFocus(["document", "issue"])));
    return onFocus(["document", "issue"], (id) => void run(() => load(id)));
  }, []);

  const change = (f: () => Promise<CommandOut>, keep: string | null = cur, last = false) =>
    run(async () => {
      const r = await f();
      await afterChange(r);
      setNote(r.ok ? r.message : "");
      if (!r.ok) setErr(r.message);
      await load(keep, last && r.ok);
    });
  const blank: DocumentIn = { number: "", title: "Neues Dokument", kind: "report", dcc: "", revision: "", release: "draft" };

  const docs = data?.documents ?? [];
  const row = docs.find((d) => d.id === cur);
  const dirty = !!row && !!draft && JSON.stringify(documentIn(row)) !== JSON.stringify(draft);
  const picked = docs.filter((d) => chosen.includes(d.id));
  const problem = issueProblem(picked, purpose);
  const held = data ? holders(data) : [];
  const cols = `24px 70px minmax(160px, 1fr) 80px 50px 100px${held.map(() => " minmax(90px, 140px)").join("")}`;
  const select = (id: string) => {
    if (dirty && !window.confirm("Die Änderungen am Dokument verwerfen?")) return;
    setCur(id);
    const r = docs.find((d) => d.id === id);
    setDraft(r ? documentIn(r) : null);
  };
  const set = (patch: Partial<DocumentIn>) => draft && setDraft({ ...draft, ...patch });
  const toggle = (id: string) => setChosen((c) => (c.includes(id) ? c.filter((x) => x !== id) : [...c, id]));
  const field = (label: string, value: string, on: (v: string) => void, enabled = true) => (
    <label className="sg-bld-row">
      <span>{label}</span>
      <input className="sg-input" value={value} aria-label={label} disabled={!enabled} onChange={(e) => on(e.target.value)} />
    </label>
  );

  return (
    <Win
      title="Dokumente und Planversand"
      width={1120}
      height={720}
      bare
      hint={note || undefined}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn disabled={busy || dirty} onClick={() => { closePanel(); openPanel("proj.functions"); }}>Funktionsbeschreibung</Btn>
          <Btn disabled={busy || dirty} onClick={() => { closePanel(); openPanel("proj.ga"); }}>GA / Inbetriebnahme</Btn>
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || !dirty || !row} onClick={() => row && draft && void change(() => proj.documentSet(row.id, draft))}>
            Speichern
          </Btn>
        </>
      }
    >
      <div className="sg-docs">
        {data && !data.has_project && <Note>Das Schema gehört zu keinem Projekt: erst ein Projekt anlegen.</Note>}
        {data?.has_project && (
          <>
            <div className="sg-docs-bar">
              <Btn disabled={busy} title="Ein Dokument je Blatt des offenen Schemas; Titel, Anlage und Revision folgen dem Blatt" onClick={() => void change(() => proj.documentsSync())}>
                Blätter abgleichen
              </Btn>
              <Btn disabled={busy} title="Ein Dokument ohne Blatt, etwa ein Bericht oder Funktionsbeschrieb; es wird wie ein Blatt geführt und versendet" onClick={() => void change(() => proj.documentAdd(blank), cur, true)}>
                Dokument ohne Blatt
              </Btn>
              <Btn disabled={busy} onClick={() => setChosen(chosen.length === docs.length ? [] : docs.map((d) => d.id))}>
                {chosen.length === docs.length && docs.length > 0 ? "Keines wählen" : "Alle wählen"}
              </Btn>
            </div>
            <div className="sg-docs-table" role="table" style={{ ["--cols" as string]: cols }}>
              <div className="sg-docs-tr sg-docs-th" role="row">
                <span />
                <span>Nr.</span>
                <span>Titel</span>
                <span>Anlage</span>
                <span>Rev.</span>
                <span>Stand</span>
                {held.map((h) => (
                  <span key={h} title={`${h}: ${outdatedFor(data, h)} überholt`}>
                    {h}
                  </span>
                ))}
              </div>
              {docs.map((d) => (
                <div key={d.id} role="row" aria-selected={cur === d.id} className={`sg-docs-tr${cur === d.id ? " is-on" : ""}`} onClick={() => select(d.id)}>
                  <input type="checkbox" aria-label={`Dokument ${d.number} wählen`} checked={chosen.includes(d.id)} onClick={(e) => e.stopPropagation()} onChange={() => toggle(d.id)} />
                  <span className="sg-mono">{d.number}</span>
                  <span>{d.title}</span>
                  <span>{d.plant}</span>
                  <span className="sg-mono">{d.revision || "–"}</span>
                  <span>{d.release_label}</span>
                  {held.map((h) => (
                    <span key={h} className={`sg-mono${d.issued.find((i) => i.party === h)?.outdated ? " is-old" : ""}`}>
                      {heldBy(d, h)}
                    </span>
                  ))}
                </div>
              ))}
              {!docs.length && <Note>Noch keine Dokumente: «Blätter abgleichen» legt eines je Blatt an.</Note>}
            </div>

            {row && draft && (
              <>
                <Section>Dokument {row.number}</Section>
                <div className="sg-docs-head">
                  <div>
                    {field("Nummer", draft.number, (v) => set({ number: v }))}
                    {field("Titel", draft.title, (v) => set({ title: v }))}
                    {field("Dokumentart (DCC)", draft.dcc, (v) => set({ dcc: v }))}
                  </div>
                  <div>
                    {row.kind !== "sheet" && (
                      <label className="sg-bld-row">
                        <span>Art</span>
                        <select className="sg-input" value={draft.kind} aria-label="Art" onChange={(e) => set({ kind: e.target.value as DocumentIn["kind"] })}>
                          {data.kinds
                            .filter(([k]) => k !== "sheet")
                            .map(([k, l]) => (
                              <option key={k} value={k}>
                                {l}
                              </option>
                            ))}
                        </select>
                      </label>
                    )}
                    {field("Revision", draft.revision, (v) => set({ revision: v }), row.kind !== "sheet")}
                    <label className="sg-bld-row">
                      <span>Stand</span>
                      <select className="sg-input" value={draft.release} aria-label="Stand" onChange={(e) => set({ release: e.target.value as DocumentIn["release"] })}>
                        {data.releases.map(([k, l]) => (
                          <option key={k} value={k}>
                            {l}
                          </option>
                        ))}
                      </select>
                    </label>
                    {row.kind !== "sheet" && (
                      <Btn danger disabled={busy} title="Ein verschicktes Dokument bleibt im Planversand" onClick={() => window.confirm(`Dokument ${row.title} entfernen?`) && void change(() => proj.documentRemove(row.id), null)}>
                        Dokument entfernen
                      </Btn>
                    )}
                  </div>
                </div>
              </>
            )}

            <Section>Planversand</Section>
            <div className="sg-docs-send">
              <select className="sg-input" value={to} aria-label="Empfänger" onChange={(e) => setTo(e.target.value)}>
                {data.parties.map(([id, l]) => (
                  <option key={id} value={id}>
                    {l}
                  </option>
                ))}
              </select>
              <select className="sg-input" value={purpose} aria-label="Zweck" onChange={(e) => setPurpose(e.target.value as Purpose)} style={{ width: 200 }}>
                {data.purposes.map(([k, l]) => (
                  <option key={k} value={k}>
                    {l}
                  </option>
                ))}
              </select>
              <Btn primary disabled={busy || !!problem || !to || dirty} title={problem || "Die gewählten Dokumente mit ihrer jetzigen Revision versenden"} onClick={() => void change(() => proj.issueNew(to, purpose, chosen))}>
                Versenden ({picked.length})
              </Btn>
              {problem && picked.length > 0 && <span className="sg-muted">{problem}</span>}
            </div>
            <div className="sg-docs-table">
              {data.issues.map((i) => (
                <div key={i.id} role="row" className="sg-docs-tr" style={{ ["--cols" as string]: "1fr 1fr 110px 90px" }}>
                  <span>{i.name}</span>
                  <span>{i.to}</span>
                  <span>{i.documents} Dokumente</span>
                  <Btn danger disabled={busy} onClick={() => window.confirm(`${i.name} aus dem Verlauf entfernen?`) && void change(() => proj.issueRemove(i.id))}>
                    Entfernen
                  </Btn>
                </div>
              ))}
              {!data.issues.length && <Note>Noch nichts versendet.</Note>}
            </div>
          </>
        )}
      </div>
    </Win>
  );
}
