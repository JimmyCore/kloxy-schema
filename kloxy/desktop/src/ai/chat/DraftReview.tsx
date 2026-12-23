import { EvidenceValue } from "./EvidenceValue";
import { useState } from "react";
import { core } from "../../ipc";

interface Preview {
  sources: {
    code: string;
    plant: string;
    impact: { message: string; object: string }[];
    planning: { facts: Record<string, { name: string; origin: { document: string; location: string } }> } | null;
  }[];
  intent: { clauses: { reference: string; requirement: unknown }[] };
  protected: { reference: string }[];
  blockers: string[];
  token: string;
  approved?: boolean;
}

export function DraftReview({ session, disabled }: { session: number; disabled: boolean }) {
  const [fields, setFields] = useState({ plant: "", source: "", page: "", tag: "", symbol: "", pin: "", target: "", end: "", key: "", address: "", keepPage: "", keepTag: "" });
  const [preview, setPreview] = useState<Preview>();
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);
  const names = { plant: "Anlage", source: "Quelle", page: "Blatt", tag: "Gerät", symbol: "Symbol", pin: "Anschluss", target: "Zielgerät", end: "Zielanschluss", key: "Datenpunktschlüssel", address: "Kanal oder Busadresse", keepPage: "Blatt der Handänderung", keepTag: "Gerät an Position belassen" };
  async function review(approval?: string) {
    setPending(true);
    setError("");
    const { plant, source, tag, symbol, pin, target, end } = fields;
    const page = Number(fields.page);
    const device = { source, page, tag, symbol };
    const requirement = pin || target || end
      ? { circuit: { ...device, links: { [pin]: [{ page, tag: target, pin: end }] } } }
      : { placement: device };
    const clauses = fields.page ? [{ origin: "request", reference: source, requirement }] : [];
    const binding = fields.key || fields.address ? { source: clauses.length ? source + " · I/O" : source, key: fields.key, address: fields.address } : undefined;
    const keep = fields.keepPage || fields.keepTag ? [{ page: Number(fields.keepPage), tag: fields.keepTag }] : [];
    const brief = JSON.stringify({ plants: [plant], clauses, binding, keep });
    try {
      setPreview(JSON.parse(await core.aiDraftReview(session, brief, approval)));
    } catch (e) {
      setPreview(undefined);
      setError(String(e));
    } finally {
      setPending(false);
    }
  }
  return (
    <details id="drawing-review" aria-busy={pending}>
      <summary>Zeichenauftrag prüfen</summary>
      <fieldset style={{ maxHeight: "42vh", overflow: "auto", minWidth: 0 }} disabled={disabled || pending}>
        <p>Für eine reine Punktzuordnung die Blattangaben leer lassen. Für eine Platzierung genügt das Gerät ohne Anschlüsse.</p>
        {(Object.keys(fields) as (keyof typeof fields)[]).map(key => (
          <label key={key} style={{ display: "grid", gap: 3, marginBottom: 6 }}>{names[key]}
            <input value={fields[key]} type={key === "page" || key === "keepPage" ? "number" : "text"} onChange={event => {
              setPreview(undefined);
              setError("");
              setFields({ ...fields, [key]: event.target.value });
            }} />
          </label>
        ))}
        <button type="button" className="sg-btn" disabled={(!fields.page && !fields.key) || !fields.plant || !fields.source} onClick={() => void review()}>Auswirkungen prüfen</button>
        {error && <p role="alert">{error}</p>}
        {preview && <>
          <div style={{ maxHeight: 180, overflow: "auto" }}>
            <strong>Quellen und Auswirkungen</strong>
            {preview.sources.map(s => (
              <div key={s.plant}>
                <p>{s.code} · {s.plant}</p>
                {Object.entries(s.planning?.facts ?? {}).map(([id, fact]) => (
                  <p key={id}>{fact.name} · {fact.origin.document} · {fact.origin.location}</p>
                ))}
                {s.impact.map((issue, i) => <p key={i}>{issue.object} · {issue.message}</p>)}
              </div>
            ))}
            {preview.intent.clauses.map((c, i) => (
              <details key={i}><summary>{c.reference}</summary><EvidenceValue value={c.requirement} /></details>
            ))}
            {preview.protected.map(p => <p key={p.reference}>Geschützt · {p.reference}</p>)}
            {preview.blockers.map((reason, i) => <p key={i}>{reason}</p>)}
          </div>
          {preview.approved ? <p>Auftrag freigegeben</p> :
            <button type="button" className="sg-btn" disabled={!!preview.blockers.length} onClick={() => void review(preview.token)}>Für diesen Auftrag freigeben</button>}
        </>}
      </fieldset>
    </details>
  );
}
