// The symbol editor window (sym.edit). The domain logic is in the core (`kxcore::symbol_edit`) and in
// `symbolEditLogic.ts`; here are only input and display. The window keeps its size in all tabs, so nothing jumps.
// The tabs, toolbar and footer are in `edit/`; this file holds the state and the actions they call.

import { PencilRuler } from "@phosphor-icons/react";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import { sym, type SymFinding, type SymOverview, type SymRow, type SymSaved } from "./ipcLibrary";
import { execKernel } from "../commands/registry";
import { ICONS } from "../shell/icons";
import { closePanel } from "../shell/panels/index";
import { useSymbolDoc } from "./SymbolCanvas";
import { Win, useAction } from "../project/projectUi";
import { DevTypeTab } from "./edit/DevTypeTab";
import { DrawConns } from "./edit/DrawConns";
import { DrawTab } from "./edit/DrawTab";
import { EditFooter } from "./edit/EditFooter";
import { EditToolbar } from "./edit/EditToolbar";
import { LibraryTab } from "./edit/LibraryTab";
import { SelectionTab } from "./edit/SelectionTab";
import { takeEditWanted } from "./edit/request";
import { useDevType } from "./edit/useDevType";
import { SH, SW, type EditTab } from "./edit/types";
import { GRAPHIC } from "./symbolKinds";
import { canSaveSelection, copyState, drawDirty, drawSaveAsNewInput, drawSaveInput, editInput, editState, libArgOf, replaceArg, saveInput, type DrawFor, type EditState, type SaveState } from "./symbolEditLogic";

export { editSymbolInEditor, saveSelectionAsSymbol } from "./edit/request";

Object.assign(ICONS, { "sym.edit": PencilRuler });

export function SymbolEditPanel() {
  const [ov, setOv] = useState<SymOverview | null>(null);
  const [lib, setLib] = useState("");
  const [q, setQ] = useState("");
  const [tab, setTab] = useState<EditTab>("bibliothek");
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
  const dt = useDevType(ov?.library ?? null, run, setErr);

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
      const w = takeEditWanted();
      if (!w) return;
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

  /**
   * Opens the drawing surface with symbol `x` (null: an empty new symbol). Unsaved changes are discarded only on the
   * second click. `part`: the part of the open device type that symbol shows.
   */
  const openDraw = (x: Pick<SymRow, "id" | "name"> | null, part: number | null = null) =>
    run(async () => {
      const p = part === null ? undefined : dt.t?.parts?.[part];
      dt.setDrawPart(p && part !== null ? { part, base: p, assigned: [] } : null);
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
        setDrawFor({ id: "", name: "", own: false, lib: "", template: "", kind: GRAPHIC, typ: "", kind0: GRAPHIC, typ0: "" });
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
  const goTab = (t: EditTab) => {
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

  /** Opens a part symbol of the open device type on the drawing surface. */
  const drawPartOf = (part: number) => {
    const p = dt.t?.parts?.[part];
    if (p) void openDraw({ id: p.symbol, name: dt.view?.parts[part]?.name || p.symbol }, part);
  };
  // the part being drawn follows the pins on the drawing surface
  const drawsPart = !!dt.drawPart && !!drawFor?.id && drawFor.id === dt.t?.parts?.[dt.drawPart.part]?.symbol;
  useEffect(() => {
    if (drawsPart) dt.followDrawing(model.doc.pins);
  }, [model.doc.pins]);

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
        <EditFooter
          ov={ov}
          tab={tab}
          busy={busy}
          drawFor={drawFor}
          dirtyDraw={dirtyDraw}
          copyName={copyName}
          setCopyName={setCopyName}
          canSave={canSave}
          fromSource={fromSource}
          onRefresh={() => void load()}
          onImportDrawing={importDrawing}
          onSaveDrawAsNew={saveDrawAsNew}
          onSaveDraw={saveDraw}
          onSaveSelection={saveSelection}
          typeDirty={dt.dirty}
          onSaveType={dt.save}
        />
      }
    >
      <EditToolbar
        ov={ov}
        tab={tab}
        goTab={goTab}
        q={q}
        setQ={setQ}
        drawFor={drawFor}
        dirtyDraw={dirtyDraw}
        onLibrary={(path) => {
          setLib(path);
          setSel(null);
          setEd(null);
        }}
        onNewFromKind={newFromKind}
      />

      {tab === "bibliothek" && ov && (
        <LibraryTab
          ov={ov}
          q={q}
          sel={sel}
          ed={ed}
          setEd={setEd}
          busy={busy}
          confirm={confirm}
          setConfirm={setConfirm}
          findings={findings}
          uses={uses}
          replaceBy={replaceBy}
          setReplaceBy={setReplaceBy}
          choose={choose}
          saveEdit={saveEdit}
          removeSym={removeSym}
          copyOf={copyOf}
          openDraw={openDraw}
          replaceInProject={replaceInProject}
        />
      )}

      {tab === "zeichnen" && ov && drawFor && (
        <DrawTab ov={ov} model={model} drawFor={drawFor} setDrawFor={setDrawFor} findings={findings} uses={uses} busy={busy} dirtyDraw={dirtyDraw} replaceInProject={replaceInProject} conns={drawsPart && <DrawConns dt={dt} model={model} />} />
      )}

      {tab === "auswahl" && ov && <SelectionTab ov={ov} sv={sv} setSv={setSv} />}

      {tab === "geraetetyp" && <DevTypeTab dt={dt} busy={busy} symbol={sel?.id ?? ""} onDraw={drawPartOf} />}
    </Win>
  );
}

export const SYMBOL_PANELS = { "sym.edit": SymbolEditPanel };
