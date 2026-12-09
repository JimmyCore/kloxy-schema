import { useEffect, useState } from "react";
import { Row } from "../../project/PageDialogs";
import { Btn, Note, Section } from "../../project/projectUi";
import { Check } from "../../shell/form";
import { symbolsIpc, type FachInfo, type SymPlace } from "../ipc";
import { placeDirty, placeFields, placeInput } from "../symbolEditLogic";

/** Classification of a symbol: subject group in the explorer and own search words (sidecar `Symbole/einordnung.json` in
 * the company folder). Applies to every symbol, also from foreign libraries whose folder stays untouched. */
export function PlaceEdit({ id }: { id: string }) {
  const [fach, setFach] = useState<FachInfo[]>([]);
  const [p, setP] = useState<SymPlace | null>(null);
  const [f, setF] = useState("");
  const [w, setW] = useState("");
  /** family by hand (empty: from the name), alone (no family), name of the variant */
  const [fa, setFa] = useState("");
  const [alone, setAlone] = useState(false);
  const [va, setVa] = useState("");
  const [err, setErr] = useState("");
  const [n, setN] = useState(0);
  useEffect(() => {
    void symbolsIpc.tree().then((t) => setFach(t.fach)).catch(() => undefined);
  }, []);
  useEffect(() => {
    let alive = true;
    setP(null);
    setErr("");
    void symbolsIpc
      .placeGet(id)
      .then((r) => {
        if (!alive) return;
        setP(r);
        const pf = placeFields(r);
        setF(pf.fach);
        setW(pf.words);
        setAlone(pf.alone);
        setFa(pf.family);
        setVa(pf.variant);
      })
      .catch((e) => alive && setErr(String(e)));
    return () => {
      alive = false;
    };
  }, [id, n]);
  if (!p) return err ? <Note>{err}</Note> : null;
  const form = { fach: f, words: w, family: fa, alone, variant: va };
  const dirty = placeDirty(p, form);
  const title = (k: string) => fach.find((x) => x.key === k)?.title ?? k;
  const save = () =>
    void symbolsIpc
      .placeSet(id, placeInput(form))
      .then(() => {
        // family and variants are derived again in the core: read afresh
        setN((x) => x + 1);
        setErr("");
      })
      .catch((e) => setErr(String(e)));
  const enter = (e: React.KeyboardEvent) => e.key === "Enter" && dirty && save();
  return (
    <>
      <Section>Einordnung</Section>
      <div style={{ display: "grid", gap: 8 }}>
        <Row label="Fachgruppe">
          <select className="sg-input" value={f} aria-label="Fachgruppe" title="Wo das Symbol im Explorer steht" onChange={(e) => setF(e.target.value)}>
            <option value="">{`automatisch: ${title(p.auto)}`}</option>
            {fach.map((x) => <option key={x.key} value={x.key}>{x.title}</option>)}
          </select>
        </Row>
        <Row label="Suchwörter"><input className="sg-input" value={w} placeholder="z. B. Pumpe, Ventilator" aria-label="Suchwörter" title="Weitere Wörter, unter denen die Suche das Symbol findet (mit Komma getrennt)" onChange={(e) => setW(e.target.value)} onKeyDown={enter} /></Row>
        <Row label="Familie">
          <input className="sg-input" value={fa} disabled={alone} placeholder={p.family && !p.familie ? `automatisch: ${p.family}` : "automatisch aus dem Namen"} aria-label="Familie" title="Symbole derselben Bibliothek mit diesem Familiennamen stehen als ein Eintrag da; beim Setzen wechselt Tab die Variante" onChange={(e) => setFa(e.target.value)} onKeyDown={enter} />
        </Row>
        <div style={{ padding: "0 var(--form-pad)" }}><Check label="Keine Familie" value={alone} onChange={setAlone} title="Das Symbol steht für sich, auch wenn der Name zu einer Familie passt" /></div>
        <Row label="Variante">
          <input className="sg-input" value={va} disabled={alone} placeholder={p.variant ? `automatisch: ${p.variant}` : "automatisch aus dem Namen"} aria-label="Variante" title="Name der Variante in der Familie (z. B. -11, Y∆)" onChange={(e) => setVa(e.target.value)} onKeyDown={enter} />
        </Row>
        {p.variants.length > 1 && <Row label="Varianten"><span className="sg-muted">{p.variants.map((v) => v.label).join(", ")}</span></Row>}
      </div>
      <div style={{ display: "flex", gap: 8, padding: "0 var(--form-pad)" }}><Btn disabled={!dirty} onClick={save}>Einordnung speichern</Btn></div>
      {err && <Note>{err}</Note>}
    </>
  );
}
