// Window «Listen-Editor»: own lists of the company or the project. Left the lists the project sees and presets to start
// from; right the definition (title, subject, columns with computed values, filter, grouping, order) and below it the
// list as it comes out of the open project, read again after every change. A field the catalog does not know is
// flagged, never dropped; saving a list with the id of a shipped one replaces it for the company or the project.

import { ArrowDown, ArrowUp, Plus, Trash } from "@phosphor-icons/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { proj } from "../project/ipc";
import { Btn, Note, Section, useAction, Win } from "../project/projectUi";
import { closePanel } from "../shell/panels/index";
import { openListSheetTab } from "../shell/sheetTabs";
import { store } from "../state";
import {
  condOp,
  condValues,
  copyAs,
  fieldLabel,
  makeCond,
  move,
  ORIGIN_LABEL,
  parseTable,
  pickerFields,
  saveProblem,
  tableText,
  toKind,
  VALUE_KINDS,
  valueKind,
  valuePaths,
  withPath,
  type ColumnDef,
  type Cond,
  type CondOp,
  type DefEntry,
  type ListDef,
  type ListLibrary,
  type Origin,
  type Preview,
  type Value,
} from "./listDefs";
import { editorTarget } from "./listKinds";
import { applyOwnLists } from "./ownLists";
import "./listEditor.css";

/** The definition being edited, where it will be saved and the entry it came from (none: new). */
interface Draft {
  def: ListDef;
  to: Origin;
  from: DefEntry | null;
}

const PREVIEW_ROWS = 200;

const draftOf = (e: DefEntry, hasProject: boolean): Draft => ({ def: structuredClone(e.def), to: e.origin === "shipped" ? "company" : e.origin === "project" && !hasProject ? "company" : e.origin, from: e });

export function ListEditorPanel() {
  const [lib, setLib] = useState<ListLibrary | null>(null);
  const [cur, setCur] = useState<Draft | null>(null);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [previewErr, setPreviewErr] = useState("");
  const [note, setNote] = useState("");
  const { err, setErr, busy, run } = useAction();

  useEffect(() => {
    void run(async () => {
      const l = await proj.listLibrary();
      setLib(l);
      const want = l.entries.find((e) => e.def.id === editorTarget.id) ?? l.entries.find((e) => e.origin !== "shipped") ?? l.entries[0];
      if (want) setCur(draftOf(want, l.has_project));
    });
  }, []);

  // the preview follows the definition, a moment after the last change
  const seq = useRef(0);
  const defText = cur ? JSON.stringify(cur.def) : "";
  useEffect(() => {
    if (!cur) return;
    const n = ++seq.current;
    const t = setTimeout(() => {
      proj
        .listPreview(cur.def)
        .then((p) => {
          if (n !== seq.current) return;
          setPreview(p);
          setPreviewErr("");
        })
        .catch((e) => n === seq.current && setPreviewErr(String(e)));
    }, 250);
    return () => clearTimeout(t);
  }, [defText]);

  const subject = lib?.subjects.find((s) => s.key === cur?.def.subject);
  const filled = useMemo(() => new Map(preview?.filled ?? []), [preview]);
  const fields = useMemo(() => (subject ? pickerFields(subject.fields, filled) : []), [subject, filled]);
  const taken = lib?.entries.map((e) => e.def.id) ?? [];
  const dirty = !!cur && (!cur.from || JSON.stringify(cur.from.def) !== defText || cur.to !== cur.from.origin);
  const problem = cur ? saveProblem(cur.def) : "";

  const pick = (d: Draft) => {
    if (dirty && !window.confirm("Die Änderungen an der Liste verwerfen?")) return;
    setCur(d);
    setPreview(null);
    setNote("");
    setErr("");
  };
  const setDef = (patch: Partial<ListDef>) => cur && setCur({ ...cur, def: { ...cur.def, ...patch } });
  const setCol = (i: number, patch: Partial<ColumnDef>) => cur && setDef({ columns: cur.def.columns.map((c, j) => (j === i ? { ...c, ...patch } : c)) });

  const done = (entries: DefEntry[], keep: string, message: string) => {
    if (!lib) return;
    const l = { ...lib, entries };
    setLib(l);
    const e = entries.find((x) => x.def.id === keep);
    setCur(e ? draftOf(e, l.has_project) : null);
    setNote(message);
    store.set({ message });
    applyOwnLists(entries);
  };
  const save = () =>
    run(async () => {
      if (!cur) return;
      const entries = await proj.listDefSave(cur.def, cur.to);
      const replaced = cur.from?.origin === "shipped" && cur.from.def.id === cur.def.id;
      done(entries, cur.def.id, `«${cur.def.title}» gespeichert (${ORIGIN_LABEL[cur.to]})${replaced ? ": ersetzt die Liste von kloxy" : ""}.`);
    });
  const remove = () =>
    run(async () => {
      const from = cur?.from;
      if (!from || from.origin === "shipped") return;
      if (!window.confirm(`«${from.def.title}» der ${ORIGIN_LABEL[from.origin]} entfernen?${from.replaces ? ` Die Liste von «${ORIGIN_LABEL[from.replaces]}» gilt dann wieder.` : ""}`)) return;
      const entries = await proj.listDefRemove(from.def.id, from.origin);
      done(entries, from.def.id, `«${from.def.title}» entfernt.`);
    });
  const startFrom = (def: ListDef, title: string) => lib && pick({ def: copyAs(def, title, taken), to: "company", from: null });

  const datalist = "lf-fields";
  const fieldInput = (value: string, on: (p: string) => void, label: string) => (
    <input className={`sg-input sg-mono${value && subject && !subject.fields.some((f) => f.path === value) ? " is-unknown" : ""}`} list={datalist} value={value} aria-label={label} title={value ? fieldLabel(subject?.fields ?? [], filled, value) : "Feld wählen"} placeholder="Feld" onChange={(e) => on(e.target.value.trim())} />
  );
  const condEditor = (c: Cond, on: (c: Cond) => void, label: string) => (
    <>
      {fieldInput(c.path, (p) => on({ ...c, path: p }), `${label}: Feld`)}
      <select className="sg-input" value={condOp(c)} aria-label={`${label}: Bedingung`} onChange={(e) => on(makeCond(c.path, e.target.value as CondOp, condValues(c)))}>
        <option value="in">ist eines von</option>
        <option value="not_in">ist keines von</option>
        <option value="set">hat einen Wert</option>
        <option value="unset">ist leer</option>
      </select>
      {(condOp(c) === "in" || condOp(c) === "not_in") && <input className="sg-input" value={condValues(c)} placeholder="Werte, mit Komma" aria-label={`${label}: Werte`} onChange={(e) => on(makeCond(c.path, condOp(c), e.target.value))} />}
    </>
  );
  // then and else of «Wenn, dann»: a fixed text or a field
  const branch = (v: Value | undefined, on: (v: Value) => void, label: string) => {
    const isField = typeof v === "object" && "field" in v;
    return (
      <>
        <select className="sg-input" value={isField ? "field" : "text"} aria-label={`${label}: Art`} onChange={(e) => on(e.target.value === "field" ? { field: "" } : { text: "" })}>
          <option value="text">Text</option>
          <option value="field">Feld</option>
        </select>
        {isField ? fieldInput(v.field, (p) => on({ field: p }), label) : <input className="sg-input" value={typeof v === "object" && "text" in v ? v.text : ""} aria-label={label} placeholder={label} onChange={(e) => on({ text: e.target.value })} />}
      </>
    );
  };
  const valueEditor = (v: Value, on: (v: Value) => void, label: string) => {
    if (typeof v === "string") return null;
    if ("field" in v || "sum" in v || "join" in v) return fieldInput(valuePaths(v)[0], (p) => on(withPath(v, p)), label);
    if ("first" in v || "fields" in v) {
      const paths = valuePaths(v);
      const set = (ps: string[]) => on("first" in v ? { first: ps } : { fields: ps });
      return (
        <>
          {paths.map((p, i) => (
            <span key={i}>{fieldInput(p, (q) => set(paths.map((x, j) => (j === i ? q : x))), `${label}: Feld ${i + 1}`)}</span>
          ))}
          <button type="button" className="sg-btn sg-btn--icon" aria-label="Feld dazu" title="Feld dazu" onClick={() => set([...paths, ""])}>
            <Plus size={12} />
          </button>
        </>
      );
    }
    if ("text" in v) return <input className="sg-input" value={v.text} aria-label={`${label}: Text`} onChange={(e) => on({ text: e.target.value })} />;
    if ("count_if" in v) return condEditor(v.count_if, (c) => on({ count_if: c }), label);
    if ("lookup" in v)
      return (
        <>
          {fieldInput(v.lookup.path, (p) => on({ lookup: { ...v.lookup, path: p } }), label)}
          <textarea className="sg-input sg-mono le-table" rows={2} defaultValue={tableText(v.lookup.table)} placeholder={"Wert = Text\nBK = schwarz"} aria-label={`${label}: Tabelle`} onBlur={(e) => on({ lookup: { ...v.lookup, table: parseTable(e.target.value) } })} />
        </>
      );
    if ("if" in v)
      return (
        <>
          {condEditor(v.if.when, (c) => on({ if: { ...v.if, when: c } }), `${label}: wenn`)}
          <span className="sg-muted">dann</span>
          {branch(v.if.then, (t) => on({ if: { ...v.if, then: t } }), "dann")}
          <span className="sg-muted">sonst</span>
          {branch(v.if.else, (t) => on({ if: { ...v.if, else: t } }), "sonst")}
        </>
      );
    return null;
  };

  const groups = (origin: Origin) => lib?.entries.filter((e) => e.origin === origin) ?? [];
  const entryRow = (e: DefEntry) => (
    <div
      key={`${e.origin}-${e.def.id}`}
      role="option"
      aria-selected={cur?.from === e}
      className={`le-entry${cur?.from === e ? " is-on" : ""}`}
      title={e.problems.join("\n") || e.def.id}
      onClick={() => lib && pick(draftOf(e, lib.has_project))}
    >
      <span>{e.def.title}</span>
      {e.problems.length > 0 && <span className="le-flag">{e.problems.length}</span>}
      {e.replaces && <span className="sg-muted">ersetzt</span>}
    </div>
  );

  const d = cur?.def;
  const shownRows = preview?.data.rows.slice(0, PREVIEW_ROWS) ?? [];
  const problems = [...(preview?.problems ?? []), ...(previewErr ? [previewErr] : [])];
  return (
    <Win
      title="Listen-Editor"
      width={1240}
      height={720}
      bare
      hint={note || undefined}
      error={err || (dirty ? problem : "")}
      onClose={closePanel}
      footer={
        <>
          {cur?.from && cur.from.origin !== "shipped" && (
            <Btn danger disabled={busy} onClick={() => void remove()}>
              Entfernen
            </Btn>
          )}
          {cur && (
            <Btn disabled={busy} title="Eine Kopie dieser Liste unter neuem Namen anlegen" onClick={() => startFrom(cur.def, `${cur.def.title} (Kopie)`)}>
              Kopie
            </Btn>
          )}
          {cur?.from && cur.from.origin !== "shipped" && !dirty && (
            <Btn
              onClick={() => {
                openListSheetTab(cur.def.id);
                closePanel();
              }}
            >
              Als Tab öffnen
            </Btn>
          )}
          <span style={{ flex: 1 }} />
          {cur && (
            <select className="sg-input le-to" value={cur.to} aria-label="Speichern für" title="Firmenlisten gelten in allen Projekten, Projektlisten nur hier (Ordner des Schemas)" onChange={(e) => setCur({ ...cur, to: e.target.value as Origin })}>
              <option value="company">für die Firma</option>
              <option value="project" disabled={!lib?.has_project}>
                für dieses Projekt
              </option>
            </select>
          )}
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || !cur || !dirty || !!problem} onClick={() => void save()}>
            Speichern
          </Btn>
        </>
      }
    >
      <datalist id={datalist}>
        {fields.map((f) => (
          <option key={f.path} value={f.path} label={fieldLabel(fields, filled, f.path)} />
        ))}
      </datalist>
      <div className="le">
        <div className="le-side" role="listbox" aria-label="Listen">
          <div className="le-new">
            <select
              className="sg-input"
              value=""
              aria-label="Neue Liste"
              onChange={(e) => {
                const v = e.target.value;
                if (v === "\u0000leer") startFrom({ id: "", title: "", subject: "device", columns: [{ header: "Kennzeichen", value: { field: "tag" } }] }, "Neue Liste");
                const p = lib?.presets.find((x) => x.id === v);
                if (p) startFrom(p, p.title);
              }}
            >
              <option value="">Neue Liste …</option>
              <option value={"\u0000leer"}>Leer</option>
              {lib?.presets.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.title}
                </option>
              ))}
            </select>
          </div>
          {(["project", "company", "shipped"] as Origin[]).map((o) =>
            groups(o).length ? (
              <div key={o}>
                <div className="le-group">{o === "shipped" ? "Listen von kloxy" : `${ORIGIN_LABEL[o]}`}</div>
                {groups(o).map(entryRow)}
              </div>
            ) : null,
          )}
        </div>
        {!cur || !d ? (
          <div className="le-main">
            <Note>{lib ? "Links eine Liste wählen oder eine neue anlegen." : "Listen werden geladen …"}</Note>
          </div>
        ) : (
          <div className="le-main">
            <div className="le-form">
              <div className="le-head">
                <input className="sg-input le-title" value={d.title} placeholder="Titel" aria-label="Titel" onChange={(e) => setDef({ title: e.target.value })} />
                <input className="sg-input sg-mono" value={d.id} aria-label="Kennung" title="Kennung (Dateiname); dieselbe Kennung wie eine Liste von kloxy ersetzt diese" disabled={!!cur.from && cur.from.origin !== "shipped"} onChange={(e) => setDef({ id: e.target.value.trim() })} />
                <select className="sg-input" value={d.subject} aria-label="Eine Zeile je" onChange={(e) => setDef({ subject: e.target.value })}>
                  {lib?.subjects.map((s) => (
                    <option key={s.key} value={s.key}>
                      je {s.label}
                    </option>
                  ))}
                  {!subject && <option value={d.subject}>{d.subject || "(kein Gegenstand)"}</option>}
                </select>
              </div>

              <Section>Spalten</Section>
              {d.columns.map((c, i) => (
                <div key={i} className="le-col">
                  <input className="sg-input" value={c.header} placeholder="Titel" aria-label={`Spalte ${i + 1}: Titel`} onChange={(e) => setCol(i, { header: e.target.value })} />
                  <select className="sg-input" value={valueKind(c.value)} aria-label={`Spalte ${i + 1}: Wert`} onChange={(e) => setCol(i, { value: toKind(c.value, e.target.value as (typeof VALUE_KINDS)[number]["kind"]) })}>
                    {VALUE_KINDS.map((k) => (
                      <option key={k.kind} value={k.kind}>
                        {k.label}
                      </option>
                    ))}
                  </select>
                  <span className="le-value">{valueEditor(c.value, (v) => setCol(i, { value: v }), `Spalte ${i + 1}`)}</span>
                  <input className="sg-input le-small" value={c.format?.prefix ?? ""} placeholder="Vorsatz" title="Vor jeden Wert (- für Kennzeichen, + für Orte)" aria-label={`Spalte ${i + 1}: Vorsatz`} onChange={(e) => setCol(i, { format: { ...c.format, prefix: e.target.value || undefined } })} />
                  <input className="sg-input le-small" value={c.format?.empty ?? ""} placeholder="Wenn leer" title="Steht in der Zelle, wenn der Wert leer ist" aria-label={`Spalte ${i + 1}: wenn leer`} onChange={(e) => setCol(i, { format: { ...c.format, empty: e.target.value || undefined } })} />
                  <span className="le-acts">
                    <button type="button" className="sg-btn sg-btn--icon" aria-label="Nach links" title="Nach links" disabled={i === 0} onClick={() => setDef({ columns: move(d.columns, i, -1) })}>
                      <ArrowUp size={12} />
                    </button>
                    <button type="button" className="sg-btn sg-btn--icon" aria-label="Nach rechts" title="Nach rechts" disabled={i === d.columns.length - 1} onClick={() => setDef({ columns: move(d.columns, i, 1) })}>
                      <ArrowDown size={12} />
                    </button>
                    <button type="button" className="sg-btn sg-btn--icon" aria-label={`Spalte ${c.header} entfernen`} title="Spalte entfernen" onClick={() => setDef({ columns: d.columns.filter((_, j) => j !== i) })}>
                      <Trash size={12} />
                    </button>
                  </span>
                </div>
              ))}
              <div>
                <Btn onClick={() => setDef({ columns: [...d.columns, { header: "", value: { field: "" } }] })}>Spalte dazu</Btn>
              </div>

              <Section>Nur Zeilen, die …</Section>
              {(d.filter ?? []).map((c, i) => (
                <div key={i} className="le-cond">
                  {condEditor(c, (n) => setDef({ filter: (d.filter ?? []).map((x, j) => (j === i ? n : x)) }), `Bedingung ${i + 1}`)}
                  <button type="button" className="sg-btn sg-btn--icon" aria-label={`Bedingung ${i + 1} entfernen`} onClick={() => setDef({ filter: (d.filter ?? []).filter((_, j) => j !== i) })}>
                    <Trash size={12} />
                  </button>
                </div>
              ))}
              <div>
                <Btn onClick={() => setDef({ filter: [...(d.filter ?? []), { path: "", set: true }] })}>Bedingung dazu</Btn>
              </div>

              <Section>Zusammenfassen und ordnen</Section>
              <div className="le-cond">
                <span className="sg-muted le-lab">Eine Zeile je</span>
                {(d.group ?? []).map((g, i) =>
                  typeof g === "object" && "field" in g ? (
                    <span key={i} className="le-chip">
                      {fieldInput(g.field, (p) => setDef({ group: (d.group ?? []).map((x, j) => (j === i ? { field: p } : x)) }), `Zusammenfassen ${i + 1}`)}
                      <button type="button" className="sg-btn sg-btn--icon" aria-label={`Zusammenfassen ${i + 1} entfernen`} onClick={() => setDef({ group: (d.group ?? []).filter((_, j) => j !== i) })}>
                        <Trash size={12} />
                      </button>
                    </span>
                  ) : (
                    <span key={i} className="le-chip sg-muted" title={JSON.stringify(g)}>
                      {VALUE_KINDS.find((k) => k.kind === valueKind(g))?.label}: {valuePaths(g).join(", ")}
                    </span>
                  ),
                )}
                <button type="button" className="sg-btn sg-btn--icon" aria-label="Zusammenfassen nach einem Feld" title="Gleiche Werte in einer Zeile (Anzahl, Summe, alle Werte)" onClick={() => setDef({ group: [...(d.group ?? []), { field: "" }] })}>
                  <Plus size={12} />
                </button>
                {!(d.group ?? []).length && <span className="sg-muted">{subject?.label ?? "Eintrag"}</span>}
              </div>
              <div className="le-cond">
                <span className="sg-muted le-lab">Sortiert nach</span>
                {(d.sort ?? []).map((k, i) => (
                  <span key={i} className="le-chip">
                    {typeof k.value === "object" && "field" in k.value ? fieldInput(k.value.field, (p) => setDef({ sort: (d.sort ?? []).map((x, j) => (j === i ? { ...x, value: { field: p } } : x)) }), `Sortieren ${i + 1}`) : <span className="sg-muted">{valuePaths(k.value).join(", ")}</span>}
                    <label className="sg-cb" title="Zahlen im Text nach ihrem Wert (X1:2 vor X1:10)">
                      <input type="checkbox" checked={!!k.natural} onChange={(e) => setDef({ sort: (d.sort ?? []).map((x, j) => (j === i ? { ...x, natural: e.target.checked || undefined } : x)) })} />
                      1, 2, 10
                    </label>
                    <button type="button" className="sg-btn sg-btn--icon" aria-label={`Sortieren ${i + 1} entfernen`} onClick={() => setDef({ sort: (d.sort ?? []).filter((_, j) => j !== i) })}>
                      <Trash size={12} />
                    </button>
                  </span>
                ))}
                <button type="button" className="sg-btn sg-btn--icon" aria-label="Sortieren nach einem Feld" title="Sortieren nach einem Feld" onClick={() => setDef({ sort: [...(d.sort ?? []), { value: { field: "" }, natural: true }] })}>
                  <Plus size={12} />
                </button>
                {!(d.sort ?? []).length && <span className="sg-muted">Reihenfolge im Projekt</span>}
              </div>
            </div>

            <div className="le-preview">
              <div className="le-preview-bar">
                <b>Vorschau</b>
                <span className="sg-muted">{preview ? `${preview.data.rows.length} Zeilen aus ${preview.records} Einträgen${preview.data.rows.length > PREVIEW_ROWS ? `, die ersten ${PREVIEW_ROWS}` : ""}` : "…"}</span>
                {problems.length > 0 && (
                  <span className="le-problems" title={problems.join("\n")}>
                    {problems[0]}
                    {problems.length > 1 ? ` (+${problems.length - 1})` : ""}
                  </span>
                )}
              </div>
              <div className="le-preview-table">
                <table>
                  <thead>
                    <tr>
                      {d.columns.map((c, i) => (
                        <th key={i}>{c.header}</th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {shownRows.map((r, i) => (
                      <tr key={i}>
                        {r.map((cell, j) => (
                          <td key={j}>{cell}</td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          </div>
        )}
      </div>
    </Win>
  );
}

export const LIST_EDITOR_PANELS = { "lists.editor": ListEditorPanel };
