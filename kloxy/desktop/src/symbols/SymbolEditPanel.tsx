// The symbol editor window (sym.edit). The domain logic is in the core (`kxcore::symbol_edit`) and in
// `symbolEditLogic.ts`; here are only input and display. The window keeps its size in all tabs, so nothing jumps.

import { PencilRuler } from "@phosphor-icons/react";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import { sym, type Pin, type SymFinding, type SymOverview, type SymRow, type SymSaved } from "../catalog/ipc";
import { execKernel } from "../commands/registry";
import { Row } from "../project/PageDialogs";
import { ICONS } from "../shell/icons";
import { closePanel, openPanel } from "../shell/panels/index";
import { SymbolCanvas, useSymbolDoc } from "./SymbolCanvas";
import { symbolsIpc, type FachInfo, type SymPlace } from "./ipc";
import { Btn, Note, Section, useAction, Win } from "../project/projectUi";
import { Check, Seg, Toolbar, cell, toNum } from "../shell/form";
import { canSaveSelection, cleanLetter, concreteKind, copyState, devicesLabel, drawDirty, drawSaveAsNewInput, drawSaveInput, drawTitle, editInput, editState, emptyListText, kindFromSelect, kindLetter, kindRow, kindSelectValue, libArgOf, nextPin, patchPin, placeDirty, placeFields, placeInput, replaceArg, saveInput, sourceText, type DrawFor, type EditState, type SaveState } from "./symbolEditLogic";

Object.assign(ICONS, { "sym.edit": PencilRuler });

/** Symbol editor: larger so the drawing surface has room (the same in all tabs) */
const SW = 960;
const SH = 500;

/** Pins of a symbol: name and position relative to the insertion point. */
function PinEditor({ pins, onChange }: { pins: Pin[]; onChange: (p: Pin[]) => void }) {
  const set = (i: number, patch: Partial<Pin>) => onChange(patchPin(pins, i, patch));
  const [text, setText] = useState<Record<string, string>>({});
  const numField = (i: number, key: "x" | "y") => {
    const k = `${i}${key}`;
    return (
      <input
        className="sg-input sg-mono"
        value={text[k] ?? String(pins[i][key])}
        inputMode="decimal"
        aria-label={`Anschluss ${i + 1} ${key.toUpperCase()}`}
        onChange={(e) => {
          setText({ ...text, [k]: e.target.value });
          const n = toNum(e.target.value);
          if (n !== null) set(i, { [key]: n });
        }}
        onBlur={() => setText((t) => Object.fromEntries(Object.entries(t).filter(([kk]) => kk !== k)))}
      />
    );
  };
  return (
    <div>
      <table className="sg-table" style={{ tableLayout: "fixed" }}>
        <colgroup><col style={{ width: 28 }} /><col /><col style={{ width: 72 }} /><col style={{ width: 72 }} /><col style={{ width: 32 }} /></colgroup>
        <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>#</th><th>Name</th><th>x</th><th>y</th><th /></tr></thead>
        <tbody>
          {pins.map((p, i) => (
            <tr key={i}>
              <td className="mono sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>{i + 1}</td>
              <td><input className="sg-input" value={p.name} aria-label={`Anschluss ${i + 1} Name`} onChange={(e) => set(i, { name: e.target.value })} /></td>
              <td>{numField(i, "x")}</td>
              <td>{numField(i, "y")}</td>
              <td><button type="button" className="sg-btn sg-btn--icon" title="Anschluss entfernen" aria-label={`Anschluss ${i + 1} entfernen`} onClick={() => onChange(pins.filter((_, k) => k !== i))}>×</button></td>
            </tr>
          ))}
          {pins.length === 0 && <tr><td colSpan={5} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>Keine Anschlüsse.</td></tr>}
        </tbody>
      </table>
      <div style={{ padding: "6px var(--form-pad)" }}>
        <Btn onClick={() => onChange([...pins, nextPin(pins)])}>Anschluss hinzufügen</Btn>
      </div>
    </div>
  );
}

/** Group of the company library: an existing one or a new one (code and name). */
function GroupPick({ ov, group, groupName, onChange }: { ov: SymOverview; group: string; groupName: string; onChange: (code: string, name: string) => void }) {
  const known = ov.groups.some((g) => g.code === group);
  return (
    <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
      <select className="sg-input" value={known ? group : "__neu"} aria-label="Gruppe" onChange={(e) => onChange(e.target.value === "__neu" ? "" : e.target.value, "")}>
        {ov.groups.map((g) => <option key={g.code} value={g.code}>{g.code} {g.name}</option>)}
        <option value="__neu">Neue Gruppe …</option>
      </select>
      {!known && (
        <>
          <input className="sg-input sg-mono" style={{ width: 70, flex: "none" }} value={group} maxLength={3} placeholder="Code" aria-label="Code der neuen Gruppe" onChange={(e) => onChange(e.target.value.toUpperCase(), groupName)} />
          <input className="sg-input" value={groupName} placeholder="Name der Gruppe" aria-label="Name der neuen Gruppe" onChange={(e) => onChange(group, e.target.value)} />
        </>
      )}
    </div>
  );
}

const AUTO = "__auto";

/** Kind from the kinds table; for kinds with a designation letter (device M, B …) the letter beside it. */
function KindPick({ ov, value, auto, onChange }: { ov: SymOverview; value: string | null; auto?: boolean; onChange: (k: string | null) => void }) {
  const row = value === null ? undefined : kindRow(ov.kinds, value);
  const letter = kindLetter(row, value);
  return (
    <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
      <select
        className="sg-input"
        value={kindSelectValue(value, row, AUTO)}
        aria-label="Art"
        onChange={(e) => onChange(kindFromSelect(ov.kinds, e.target.value, AUTO))}
      >
        {auto && <option value={AUTO}>automatisch (Gerät, wenn Anschlüsse da sind)</option>}
        {!row && value !== null && <option value={value}>{value || "Grafik"}</option>}
        {ov.kinds.map((k) => <option key={k.key} value={k.key}>{k.label}</option>)}
      </select>
      {row?.letter_free && (
        <input className="sg-input sg-mono" style={{ width: 44, flex: "none" }} value={letter} maxLength={2} aria-label="Kennbuchstabe" title="Kennbuchstabe (IEC 81346: M Motor, B Fühler, K Schütz …)" onChange={(e) => onChange(concreteKind(row, cleanLetter(e.target.value)))} />
      )}
    </div>
  );
}

/** Article group: free text, with suggestions from article data and libraries. */
function TypPick({ ov, value, onChange }: { ov: SymOverview; value: string; onChange: (t: string) => void }) {
  return (
    <>
      <input className="sg-input sg-mono" list="sym-article-groups" value={value} placeholder="keine" aria-label="Artikelgruppe" title="Artikelgruppe: setzt das Gerät nur Artikel dieser Gruppe" onChange={(e) => onChange(e.target.value)} />
      <datalist id="sym-article-groups">{ov.article_groups.map((g) => <option key={g} value={g} />)}</datalist>
    </>
  );
}

/** Result of the check on saving: errors red, hints grey. */
function Findings({ list }: { list: SymFinding[] }) {
  if (!list.length) return null;
  return (
    <div style={{ display: "grid", gap: 4 }} role="status" aria-label="Prüfung">
      {list.map((f, i) => (
        <div key={i} style={{ color: f.error ? "var(--danger)" : "var(--ink-muted)", lineHeight: "16px" }}>{f.text}</div>
      ))}
    </div>
  );
}

/** Classification of a symbol: subject group in the explorer and own search words (sidecar `Symbole/einordnung.json` in
 * the company folder). Applies to every symbol, also from foreign libraries whose folder stays untouched. */
function PlaceEdit({ id }: { id: string }) {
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

/** Symbol the editor should select when it opens (explorer > edit). */
let editWanted: { id: string; library: string } | null = null;

/** Opens the symbol editor with this symbol (library chosen, symbol selected in the list). */
export function editSymbolInEditor(id: string, library: string) {
  editWanted = { id, library };
  window.dispatchEvent(new Event("kloxy:symedit"));
  openPanel("sym.edit");
}

/** Opens the symbol editor in the "Auswahl speichern" tab (context menu in the sheet: "Als Symbol speichern …"). */
export function saveSelectionAsSymbol() {
  window.dispatchEvent(new Event("kloxy:symsave"));
  openPanel("sym.edit");
  // a window that has just opened reads the selection on its first load and switches to the tab itself
}

export function SymbolEditPanel() {
  const [ov, setOv] = useState<SymOverview | null>(null);
  const [lib, setLib] = useState("");
  const [q, setQ] = useState("");
  const [tab, setTab] = useState<"bibliothek" | "auswahl" | "zeichnen">("bibliothek");
  const [sel, setSel] = useState<SymRow | null>(null);
  const [ed, setEd] = useState<EditState | null>(null);
  const [sv, setSv] = useState<SaveState>({ name: "", group: "E", groupName: "Eigene Symbole", kind: null, pins: [], source: "", anchor: "oben", fields: true });
  const [confirm, setConfirm] = useState(false);
  const [note, setNote] = useState("");
  const { err, setErr, busy, run } = useAction();
  // drawing surface: the symbol being drawn (`id` empty: a new one)
  const model = useSymbolDoc();
  const [drawFor, setDrawFor] = useState<DrawFor | null>(null);
  const [copyName, setCopyName] = useState("");
  const [discard, setDiscard] = useState(false);
  const dirtyDraw = drawDirty({ shapes: model.shapesDirty, pins: model.pinsDirty, fields: model.fieldsDirty }, drawFor);
  // check of the last save; devices in the project with the selected / drawn symbol
  const [findings, setFindings] = useState<SymFinding[]>([]);
  const [uses, setUses] = useState<{ id: string; n: number } | null>(null);
  const [replaceBy, setReplaceBy] = useState("");
  // request from the explorer: select this symbol as soon as the list is there
  const want = useRef("");
  const [ask, setAsk] = useState(0);

  const load = (keepTab = true) =>
    sym
      .overview(lib || null, q)
      .then((o) => {
        setOv(o);
        if (!keepTab && o.selection.kind !== "nichts") setTab("auswahl");
        const w = want.current && o.symbols.find((s) => s.id.toUpperCase() === want.current);
        if (w) {
          want.current = "";
          choose(w);
        }
      })
      .catch((e) => setErr(String(e)));
  useEffect(() => {
    const t = setTimeout(() => void load(ov !== null), 120);
    return () => clearTimeout(t);
  }, [lib, q, ask]);
  useEffect(() => {
    const take = () => {
      if (!editWanted) return;
      const w = editWanted;
      editWanted = null;
      want.current = w.id.toUpperCase();
      setTab("bibliothek");
      setLib(w.library);
      setQ(w.id);
      setAsk((n) => n + 1);
    };
    take();
    const saveSel = () => {
      setSv((v) => ({ ...v, source: "" }));
      setTab("auswahl");
      setAsk((n) => n + 1);
    };
    window.addEventListener("kloxy:symedit", take);
    window.addEventListener("kloxy:symsave", saveSel);
    return () => {
      window.removeEventListener("kloxy:symedit", take);
      window.removeEventListener("kloxy:symsave", saveSel);
    };
  }, []);

  const choose = (s: SymRow) => {
    setSel(s);
    setConfirm(false);
    setErr("");
    setEd(editState(s));
    setReplaceBy("");
  };
  // how many devices in the project use the selected (or drawn) symbol
  const usesId = tab === "zeichnen" ? drawFor?.id ?? "" : sel?.id ?? "";
  const countUses = (id: string) => (id ? sym.uses(id).then((n) => setUses({ id, n })).catch(() => setUses(null)) : Promise.resolve(setUses(null)));
  useEffect(() => {
    void countUses(usesId);
  }, [usesId]);
  /** After saving: show the message and the check */
  const saved = (r: SymSaved) => {
    setNote(r.message);
    setFindings(r.findings ?? []);
  };
  /** Adds a DXF or SVG as shapes to the drawing (one undo step). */
  const importDrawing = async () => {
    const p = await open({ title: "Zeichnung einlesen", filters: [{ name: "Zeichnung", extensions: ["dxf", "svg"] }] }).catch(() => null);
    if (typeof p !== "string" || !p) return;
    await run(async () => {
      const r = await sym.importDrawing(p);
      model.commit({ ...model.doc, shapes: [...model.doc.shapes, ...r.shapes] });
      setNote(r.message);
    });
  };

  /** Switches all devices in the project from `old` to `neu` (same id: take over the changed drawing); one undo step. */
  const replaceInProject = (old: string, neu: string, lib: string) =>
    run(async () => {
      const r = await execKernel("sym.edit", replaceArg(old, neu, lib));
      if (!r.ok) throw new Error(r.message);
      setNote(r.message);
      await countUses(usesId);
    });
  const libArg = libArgOf(ov);
  const saveEdit = () =>
    run(async () => {
      if (!ed || !sel) return;
      const r = await sym.edit(editInput(ed, sel, libArg));
      saved(r);
      setSel(null);
      setEd(null);
      await load();
    });
  const removeSym = () =>
    run(async () => {
      if (!sel) return;
      setNote(await sym.remove(sel.id, libArg || null));
      setSel(null);
      setEd(null);
      setConfirm(false);
      await load();
    });
  const copyOf = (s: SymRow) => {
    setSv(copyState(s, ov));
    setTab("auswahl");
    setErr("");
  };
  const saveSelection = () =>
    run(async () => {
      const r = await sym.save(saveInput(sv, libArg));
      setNote(r.message);
      setSv({ ...sv, name: "", source: "" });
      setTab("bibliothek");
      await load();
    });

  /** Opens the drawing surface with symbol `x` (null: an empty new symbol). Unsaved changes are discarded only on the second click. */
  const openDraw = (x: SymRow | null) =>
    run(async () => {
      if (drawFor && drawFor.id === (x?.id ?? "")) {
        // the same symbol: back to the drawing, load nothing (changes stay)
        setTab("zeichnen");
        return;
      }
      if (dirtyDraw && (drawFor?.id ?? "") !== (x?.id ?? "") && !discard) {
        setDiscard(true);
        setErr("Die Zeichnung hat Änderungen, die nicht gespeichert sind. Ein anderes Symbol zu öffnen verwirft sie: nochmals öffnen oder im Reiter „Zeichnen“ erst speichern.");
        return;
      }
      setDiscard(false);
      if (!x) {
        model.load(null);
        setDrawFor({ id: "", name: "", own: false, lib: "", template: "", kind: "", typ: "", kind0: "", typ0: "" });
        setCopyName("");
      } else {
        const d = await sym.draw(x.id, ov?.library ?? null);
        model.load(d);
        setDrawFor({ id: x.id, name: x.name, own: !!ov?.editable, lib: libArg, template: "", kind: d.kind, typ: d.typ, kind0: d.kind, typ0: d.typ });
        setCopyName(`${x.name} (Kopie)`);
      }
      setNote("");
      setFindings([]);
      setTab("zeichnen");
    });
  /** New symbol from the template of a kind (device, main element with contact mirror, contact, terminal …) */
  const newFromKind = (key: string) =>
    run(async () => {
      if (dirtyDraw && !discard) {
        setDiscard(true);
        setErr("Die Zeichnung hat Änderungen, die nicht gespeichert sind. Nochmals wählen verwirft sie.");
        return;
      }
      setDiscard(false);
      const row = ov?.kinds.find((k) => k.key === key);
      const d = await sym.template(key, row?.letter ?? "");
      model.load(d);
      setDrawFor({ id: "", name: "", own: false, lib: "", template: key, kind: d.kind, typ: "", kind0: d.kind, typ0: "" });
      setCopyName(row?.label ?? "");
      setNote("");
      setFindings([]);
      setTab("zeichnen");
    });
  const goTab = (t: "bibliothek" | "auswahl" | "zeichnen") => {
    if (t === "zeichnen" && !drawFor) void openDraw(sel);
    else setTab(t);
  };
  const saveDraw = () =>
    run(async () => {
      if (!drawFor?.id) return;
      const r = await sym.edit(drawSaveInput(drawFor, model.doc, { shapes: model.shapesDirty, fields: model.fieldsDirty }));
      saved(r);
      const d = await sym.draw(r.id, drawFor.lib || ov?.company_library || null);
      model.load(d);
      setDrawFor({ ...drawFor, id: r.id, name: r.name, kind: d.kind, typ: d.typ, kind0: d.kind, typ0: d.typ });
      await load();
    });
  const saveDrawAsNew = () =>
    run(async () => {
      // fields: those of the drawing surface; an empty new drawing gets the usual ones to its left
      const r = await sym.save(drawSaveAsNewInput(drawFor, model.doc, copyName, ov, libArg));
      saved(r);
      const d = await sym.draw(r.id, r.library);
      model.load(d);
      setDrawFor({ id: r.id, name: r.name, own: true, lib: libArg, template: "", kind: d.kind, typ: d.typ, kind0: d.kind, typ0: d.typ });
      setCopyName(`${r.name} (Kopie)`);
      await load();
    });

  const s = ov?.selection;
  const canSave = canSaveSelection(sv, s?.kind, !!ov?.editable);
  const fromSource = !!sv.source;

  return (
    <Win
      title="Symbol-Editor"
      width={SW}
      height={SH}
      hint={note || "Gespeichert in die Firmenbibliothek; die Grundbibliotheken bleiben unverändert."}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <span className="sg-muted sg-mono" style={{ marginRight: "auto", ...cell, minWidth: 0, flex: 1 }} title={ov?.library}>{ov?.library}</span>
          {tab !== "zeichnen" && <Btn onClick={() => void load()}>Aktualisieren</Btn>}
          {tab === "zeichnen" && (
            <>
              <Btn disabled={busy || !drawFor} onClick={() => void importDrawing()} title="DXF- oder SVG-Zeichnung als Formen dazunehmen (grosse Pläne werden auf Symbolgrösse verkleinert)">Zeichnung einlesen …</Btn>
              <input className="sg-input" style={{ width: 220, flex: "none" }} value={copyName} placeholder="Name für ein neues Symbol" aria-label="Name des neuen Symbols" onChange={(e) => setCopyName(e.target.value)} />
              <Btn disabled={busy || !copyName.trim() || !drawFor} onClick={() => void saveDrawAsNew()} title={drawFor?.id ? "Das Symbol bleibt unverändert; die Zeichnung wird als neues Symbol der Firmenbibliothek gespeichert" : "Als neues Symbol der Firmenbibliothek speichern"}>Als neues Symbol speichern</Btn>
              {!!drawFor?.id && drawFor.own && <Btn primary disabled={busy || !dirtyDraw} onClick={() => void saveDraw()} title="Zeichnung und Anschlüsse im Symbol speichern; gesetzte Geräte bekommen die Änderung über „Symbol tauschen“">Speichern</Btn>}
            </>
          )}
          {tab === "auswahl" && <Btn primary disabled={busy || !canSave} onClick={() => void saveSelection()} title={!ov?.editable ? "Diese Bibliothek ist nur lesbar: die Firmenbibliothek wählen" : undefined}>{fromSource ? "Kopie speichern" : "Auswahl als Symbol speichern"}</Btn>}
          <Btn onClick={closePanel}>Schliessen</Btn>
        </>
      }
    >
      <Toolbar>
        <select className="sg-input" style={{ width: 230, flex: "none" }} value={ov?.library ?? ""} aria-label="Bibliothek" onChange={(e) => { setLib(e.target.value); setSel(null); setEd(null); }}>
          {(ov?.libraries ?? []).map((l) => <option key={l.path} value={l.path}>{l.name}{l.editable ? " (Firma)" : ""}, {l.symbols}</option>)}
        </select>
        {ov && ov.kinds.length > 0 && (
          <select className="sg-input" style={{ width: 120, flex: "none" }} value="" aria-label="Neues Symbol nach Art" title="Neues Symbol aus der Vorlage einer Art: Anschlüsse, Pflichtfelder und Kontaktspiegel sind schon da" onChange={(e) => e.target.value && void newFromKind(e.target.value)}>
            <option value="">Neu …</option>
            {ov.kinds.map((k) => <option key={k.key} value={k.key}>{k.label}</option>)}
          </select>
        )}
        {tab === "bibliothek" && <input className="sg-input" style={{ flex: 1 }} autoFocus value={q} placeholder="Suchen: Kennung, Name, Gruppe" aria-label="Symbol suchen" onChange={(e) => setQ(e.target.value)} />}
        {tab === "auswahl" && <span className="sg-muted" style={{ flex: 1, ...cell }} title={s?.text}>{s?.text}</span>}
        {tab === "zeichnen" && <span className="sg-muted" style={{ flex: 1, ...cell }}>{drawTitle(drawFor, dirtyDraw, ov?.kinds ?? [])}</span>}
        <Seg value={tab} onChange={goTab} items={[["bibliothek", `Bibliothek ${ov?.total ?? 0}`], ["auswahl", "Auswahl speichern"], ["zeichnen", "Zeichnen"]]} />
      </Toolbar>

      {tab === "bibliothek" && ov && (
        <div style={{ display: "grid", gridTemplateColumns: sel ? "1fr 330px" : "1fr" }}>
          <table className="sg-table" style={{ tableLayout: "fixed", alignSelf: "start" }}>
            <colgroup><col style={{ width: 76 }} /><col /><col style={{ width: 130 }} /><col style={{ width: 80 }} /><col style={{ width: 50 }} /></colgroup>
            <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Kennung</th><th>Name</th><th>Gruppe</th><th>Art</th><th>Anschl.</th></tr></thead>
            <tbody>
              {ov.symbols.map((x) => (
                <tr key={x.id} className={sel?.id === x.id ? "is-selected" : undefined} style={{ cursor: "pointer" }} onClick={() => choose(x)} onDoubleClick={() => void openDraw(x)}>
                  <td className="mono" style={{ paddingLeft: "var(--form-pad)" }}>{x.id}</td>
                  <td style={cell} title={x.name}>{x.name}</td>
                  <td className="sg-muted" style={cell} title={x.group_name}>{x.group_name}</td>
                  <td className="mono sg-muted" style={cell}>{x.kind}</td>
                  <td className="mono sg-muted">{x.pins.length}</td>
                </tr>
              ))}
              {ov.symbols.length === 0 && <tr><td colSpan={5} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>{emptyListText(ov, q)}</td></tr>}
              {ov.total > ov.symbols.length && <tr><td colSpan={5} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>… {ov.total - ov.symbols.length} weitere: Suche eingrenzen</td></tr>}
            </tbody>
          </table>
          {sel && ed && (
            <div style={{ borderLeft: "1px solid var(--line)", display: "grid", gap: 8, alignContent: "start", paddingBottom: 8 }}>
              <Section>{sel.id}{ov.editable ? "" : " (nur lesbar)"}</Section>
              {ov.editable ? (
                <>
                  <div style={{ display: "grid", gap: 8 }}>
                    <Row label="Name"><input className="sg-input" value={ed.name} aria-label="Name" onChange={(e) => setEd({ ...ed, name: e.target.value })} /></Row>
                    <Row label="Gruppe"><GroupPick ov={ov} group={ed.group} groupName={ed.groupName} onChange={(g, n) => setEd({ ...ed, group: g, groupName: n })} /></Row>
                    <Row label="Art"><KindPick ov={ov} value={ed.kind} onChange={(k) => setEd({ ...ed, kind: k ?? "" })} /></Row>
                    <Row label="Artikelgruppe"><TypPick ov={ov} value={ed.typ} onChange={(t) => setEd({ ...ed, typ: t })} /></Row>
                  </div>
                  <Section>Anschlüsse</Section>
                  <PinEditor pins={ed.pins} onChange={(pins) => setEd({ ...ed, pins })} />
                  <div style={{ display: "flex", gap: 8, padding: "0 var(--form-pad)" }}>
                    <Btn primary disabled={busy || !ed.name.trim()} onClick={() => void saveEdit()}>Speichern</Btn>
                    <Btn danger={confirm} disabled={busy} onClick={() => (confirm ? void removeSym() : setConfirm(true))} title="Geräte im Schema, die dieses Symbol benutzen, verhindern das Löschen">{confirm ? "Wirklich löschen?" : "Löschen"}</Btn>
                    <Btn onClick={() => copyOf(sel)} title="Als neues Symbol der Firmenbibliothek speichern">Kopie</Btn>
                  </div>
                  {ed.group !== sel.group && <Note>Neue Gruppe = neue Kennung; gesetzte Geräte tauschen.</Note>}
                  <div style={{ padding: "0 var(--form-pad)" }}><Btn disabled={busy} onClick={() => void openDraw(sel)} title="Zeichnung und Anschlusspunkte auf der Zeichenfläche bearbeiten (Doppelklick auf die Zeile)">Zeichnung bearbeiten …</Btn></div>
                  <div style={{ padding: "0 var(--form-pad)" }}><Findings list={findings} /></div>
                  <PlaceEdit id={sel.id} />
                </>
              ) : (
                <>
                  <Note>{sel.name}</Note>
                  <Note>Art {sel.kind || "–"}, {sel.pins.length} Anschlüsse{sel.pins.length ? ` (${sel.pins.map((p) => p.name || "·").join(", ")})` : ""}, {sel.fields} Felder</Note>
                  <div style={{ padding: "0 var(--form-pad)", display: "flex", gap: 8, flexWrap: "wrap" }}>
                    <Btn primary onClick={() => copyOf(sel)} title="Das Symbol bleibt unverändert; die Kopie lässt sich in der Firmenbibliothek ändern">Kopie in Firmenbibliothek …</Btn>
                    <Btn disabled={busy} onClick={() => void openDraw(sel)} title="Zeichnung ansehen; geändert wird als neues Symbol gespeichert">Zeichnung ansehen</Btn>
                  </div>
                  <PlaceEdit id={sel.id} />
                </>
              )}
              {uses?.id === sel.id && uses.n > 0 && (
                <>
                  <Section>Im Projekt: {devicesLabel(uses.n)}</Section>
                  <div style={{ display: "flex", gap: 8, padding: "0 var(--form-pad)" }}>
                    <input className="sg-input sg-mono" style={{ flex: 1 }} value={replaceBy} placeholder="Kennung des neuen Symbols" aria-label="Ersetzen durch" onChange={(e) => setReplaceBy(e.target.value.toUpperCase())} />
                    <Btn disabled={busy || !replaceBy.trim() || replaceBy.trim() === sel.id} onClick={() => void replaceInProject(sel.id, replaceBy.trim(), "")} title="Alle Geräte mit diesem Symbol auf das neue umstellen: Kennzeichen, Texte, Typ und Kontakte bleiben; ein Rückgängig-Schritt">Im Projekt ersetzen</Btn>
                  </div>
                </>
              )}
            </div>
          )}
        </div>
      )}

      {tab === "zeichnen" && ov && drawFor && (
        <SymbolCanvas
          model={model}
          height={`calc(min(${SH}px, 100vh - 220px) - 58px)`}
          fieldKinds={ov.field_kinds}
          aside={
            <>
              <KindPick ov={ov} value={drawFor.kind} onChange={(k) => setDrawFor({ ...drawFor, kind: k ?? "" })} />
              <TypPick ov={ov} value={drawFor.typ} onChange={(t) => setDrawFor({ ...drawFor, typ: t })} />
              <Findings list={findings} />
              {!!drawFor.id && uses?.id === drawFor.id && uses.n > 0 && (
                <Btn disabled={busy || dirtyDraw} onClick={() => void replaceInProject(drawFor.id, drawFor.id, drawFor.lib)} title={dirtyDraw ? "Erst speichern" : "Die gesetzten Geräte zeigen danach die gespeicherte Zeichnung; ein Rückgängig-Schritt"}>
                  {devicesLabel(uses.n)} im Projekt aktualisieren
                </Btn>
              )}
            </>
          }
        />
      )}

      {tab === "auswahl" && ov && (
        <>
          {fromSource ? (
            <Row label="Vorlage"><div style={{ display: "flex", gap: 8, alignItems: "center" }}><span className="sg-mono">{sv.source}</span><Btn onClick={() => setSv({ ...sv, source: "" })} title="Statt der Vorlage die Auswahl im Blatt nehmen">Vorlage lösen</Btn></div></Row>
          ) : (
            <Row label="Quelle"><span className="sg-muted" style={cell}>{sourceText(s)}</span></Row>
          )}
          <Row label="Name"><input className="sg-input" autoFocus value={sv.name} aria-label="Name des Symbols" onChange={(e) => setSv({ ...sv, name: e.target.value })} /></Row>
          <Row label="Gruppe"><GroupPick ov={ov} group={sv.group} groupName={sv.groupName} onChange={(g, n) => setSv({ ...sv, group: g, groupName: n })} /></Row>
          <Row label="Art"><KindPick ov={ov} auto value={sv.kind} onChange={(k) => setSv({ ...sv, kind: k })} /></Row>
          {!fromSource && s?.kind === "formen" && (
            <Row label="Einfügepunkt">
              <div style={{ display: "flex", gap: 16, alignItems: "center" }}>
                <select className="sg-input" style={{ width: 160, flex: "none" }} value={sv.anchor} aria-label="Einfügepunkt" onChange={(e) => setSv({ ...sv, anchor: e.target.value as "oben" | "mitte" })}>
                  <option value="oben">oben in der Mitte</option>
                  <option value="mitte">Mitte</option>
                </select>
                <Check label="Textfelder anfügen" value={sv.fields} onChange={(v) => setSv({ ...sv, fields: v })} title="Kennzeichen, Text 1, Bezeichnung und Typ links neben das Symbol" />
              </div>
            </Row>
          )}
          <Section>Anschlüsse {fromSource || s?.kind === "geraet" ? "(leer: die der Vorlage)" : ""}</Section>
          <PinEditor pins={sv.pins} onChange={(pins) => setSv({ ...sv, pins })} />
        </>
      )}
    </Win>
  );
}

export const SYMBOL_PANELS = { "sym.edit": SymbolEditPanel };
