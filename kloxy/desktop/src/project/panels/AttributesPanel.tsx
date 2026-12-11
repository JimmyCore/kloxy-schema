// Window «Merkmale»: the attributes the company defines on the project or on a kind of object (`Garantie bis` on
// plants), kept in the company folder for every project. Left the attributes by kind, right the chosen one; below
// the values of the open project's own attributes. Saving brings the open project up to them; others follow when
// they open. Values of plants and rooms are typed in «Gebäude und Anlagen».

import { Plus } from "@phosphor-icons/react";
import { useEffect, useMemo, useState } from "react";
import { closePanel } from "../../shell/panels/index";
import { store } from "../../state";
import { AttributeValues } from "../AttributeValues";
import { choicesText, defProblem, emptyDef, grouped, keyFrom, parseChoices, TYPE_KINDS, typeKind, withKind, type AttributeDef, type AttributesOut, type TypeKind } from "../attributes";
import { proj } from "../ipc";
import { Btn, Note, Section, useAction, Win } from "../projectUi";
import { refreshProject } from "../sync";
import "../addressBook.css";
import "../buildings.css";

interface Edit {
  /** the attribute it replaces; null for a new one */
  old: { of: string; key: string } | null;
  def: AttributeDef;
  /** the key follows the label until it is typed */
  autoKey: boolean;
  /** the choices as typed, one per line */
  choices: string;
}

const editOf = (d: AttributeDef): Edit => ({ old: { of: d.applies_to, key: d.key }, def: structuredClone(d), autoKey: false, choices: choicesText(d.value_type) });

export function AttributesPanel() {
  const [data, setData] = useState<AttributesOut | null>(null);
  const [cur, setCur] = useState<Edit | null>(null);
  const [note, setNote] = useState("");
  const [hasProject, setHasProject] = useState(false);
  const { err, setErr, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      const d = await proj.attributes();
      setData(d);
      setCur(d.attributes[0] ? editOf(d.attributes[0].def) : null);
      setHasProject((await proj.structure()).has_project);
    });
  }, []);
  const rows = data?.attributes ?? [];
  const groups = useMemo(() => grouped(rows), [rows]);
  const def = cur ? { ...cur.def, value_type: typeKind(cur.def.value_type) === "choice" ? { choice: parseChoices(cur.choices) } : cur.def.value_type } : null;
  const problem = def && cur ? defProblem(def, rows, cur.old) : "";
  const saved = cur?.old ? rows.find((r) => r.def.applies_to === cur.old?.of && r.def.key === cur.old?.key) : undefined;
  const dirty = !!def && (!saved || JSON.stringify(saved.def) !== JSON.stringify(def));

  const pick = (d: AttributeDef | null) => {
    if (dirty && !window.confirm("Die Änderungen am Merkmal verwerfen?")) return;
    setCur(d ? editOf(d) : { old: null, def: emptyDef(cur?.def.applies_to ?? "plant"), autoKey: true, choices: "" });
    setNote("");
    setErr("");
  };
  const done = (o: AttributesOut, keep: { of: string; key: string } | null) => {
    setData(o);
    const r = keep && o.attributes.find((x) => x.def.applies_to === keep.of && x.def.key === keep.key);
    setCur(r ? editOf(r.def) : o.attributes[0] ? editOf(o.attributes[0].def) : null);
    setNote(o.message);
    store.set({ message: o.message });
    refreshProject();
  };
  const save = () =>
    run(async () => {
      if (!cur || !def) return;
      const o = await proj.attributeSet(cur.old ? [cur.old.of, cur.old.key] : null, def);
      done(o, { of: def.applies_to, key: def.key });
    });
  const remove = () =>
    run(async () => {
      if (!cur?.old || !window.confirm(`Merkmal «${cur.def.label}» entfernen? Projekte, die es haben, behalten es mit ihren Werten.`)) return;
      done(await proj.attributeRemove(cur.old.of, cur.old.key), null);
    });

  const set = (patch: Partial<AttributeDef>) => cur && setCur({ ...cur, def: { ...cur.def, ...patch } });
  const kind = cur ? typeKind(cur.def.value_type) : "text";
  const vt = cur?.def.value_type;

  return (
    <Win
      title="Merkmale"
      width={860}
      height={560}
      bare
      hint={note || undefined}
      error={err || (dirty ? problem : "")}
      onClose={closePanel}
      footer={
        <>
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || !cur || !dirty || !!problem} onClick={() => void save()}>
            Speichern
          </Btn>
        </>
      }
    >
      <div className="sg-book">
        <div className="sg-book-list">
          <div className="sg-book-search">
            <span className="sg-muted" style={{ flex: 1, alignSelf: "center" }}>
              Merkmale der Firma
            </span>
            <button type="button" className="sg-btn sg-btn--icon" aria-label="Neues Merkmal" title="Neues Merkmal" disabled={busy} onClick={() => pick(null)}>
              <Plus size={14} />
            </button>
          </div>
          <div className="sg-book-rows" role="listbox" aria-label="Merkmale">
            {groups.map(([label, list]) => (
              <div key={label}>
                <Section>{label}</Section>
                {list.map((r) => {
                  const on = cur?.old?.of === r.def.applies_to && cur.old.key === r.def.key;
                  return (
                    <div key={r.def.key} role="option" aria-selected={on} className={`sg-book-row${on ? " is-on" : ""}`} title={`${r.def.key}: ${r.type_label}`} onClick={() => pick(r.def)}>
                      <span>{r.def.label}</span>
                      <span className="sg-muted">{r.type_label}</span>
                    </div>
                  );
                })}
              </div>
            ))}
            {data && !rows.length && <Note>Noch keine: + für ein neues Merkmal, z. B. «Garantie bis» für Anlagen.</Note>}
          </div>
        </div>
        <div className="sg-book-form sg-bld-form">
          {!cur || !vt ? (
            <Note>{data ? "Kein Merkmal gewählt." : "Merkmale werden geladen …"}</Note>
          ) : (
            <>
              <Section>{cur.old ? cur.def.label || cur.def.key : "Neues Merkmal"}</Section>
              <label className="sg-bld-row">
                <span>Bezeichnung</span>
                <input className="sg-input" value={cur.def.label} aria-label="Bezeichnung" onChange={(e) => set(cur.autoKey ? { label: e.target.value, key: keyFrom(e.target.value) } : { label: e.target.value })} />
              </label>
              <label className="sg-bld-row" title="Name in Listen und Skripten (attr.schlüssel); nach dem Anlegen besser nicht mehr ändern">
                <span>Schlüssel</span>
                <input className="sg-input sg-mono" value={cur.def.key} aria-label="Schlüssel" onChange={(e) => setCur({ ...cur, autoKey: false, def: { ...cur.def, key: e.target.value } })} />
              </label>
              <label className="sg-bld-row">
                <span>Gilt für</span>
                <select className="sg-input" value={cur.def.applies_to} aria-label="Gilt für" onChange={(e) => set({ applies_to: e.target.value })}>
                  {data?.kinds.map(([k, l]) => (
                    <option key={k} value={k}>
                      {l}
                    </option>
                  ))}
                </select>
              </label>
              <label className="sg-bld-row">
                <span>Art des Werts</span>
                <select className="sg-input" value={kind} aria-label="Art des Werts" onChange={(e) => set({ value_type: withKind(e.target.value as TypeKind, vt) })}>
                  {TYPE_KINDS.map(([k, l]) => (
                    <option key={k} value={k}>
                      {l}
                    </option>
                  ))}
                </select>
              </label>
              {typeof vt === "object" && "number" in vt && (
                <label className="sg-bld-row">
                  <span>Einheit</span>
                  <input className="sg-input sg-mono" value={vt.number.unit} aria-label="Einheit" placeholder="kW, m², Jahre" onChange={(e) => set({ value_type: { number: { unit: e.target.value } } })} />
                </label>
              )}
              {kind === "choice" && (
                <label className="sg-bld-row" style={{ alignItems: "start" }}>
                  <span>Werte</span>
                  <textarea className="sg-input" rows={5} value={cur.choices} aria-label="Werte, einer pro Zeile" placeholder="einer pro Zeile" onChange={(e) => setCur({ ...cur, choices: e.target.value })} />
                </label>
              )}
              {typeof vt === "object" && "ref" in vt && (
                <label className="sg-bld-row">
                  <span>Verweis auf</span>
                  <select className="sg-input" value={vt.ref} aria-label="Verweis auf" onChange={(e) => set({ value_type: { ref: e.target.value } })}>
                    {data?.kinds
                      .filter(([k]) => k !== "project")
                      .map(([k, l]) => (
                        <option key={k} value={k}>
                          {l}
                        </option>
                      ))}
                  </select>
                </label>
              )}
              <label className="sg-bld-row">
                <span />
                <span className="sg-cb">
                  <input type="checkbox" checked={cur.def.required} onChange={(e) => set({ required: e.target.checked })} />
                  Muss ausgefüllt sein
                </span>
              </label>
              {saved && <Note>{saved.used ? `Im offenen Projekt ${saved.used}× gesetzt.` : "Im offenen Projekt noch ohne Wert."}</Note>}
              {cur.old && (
                <div className="sg-bld-acts">
                  <Btn danger disabled={busy} onClick={() => void remove()}>
                    Merkmal entfernen
                  </Btn>
                </div>
              )}
            </>
          )}
          {hasProject && <AttributeValues key={rows.length + note} holder="project" onMessage={(ok, m) => (ok ? setNote(m) : setErr(m))} />}
        </div>
      </div>
    </Win>
  );
}
