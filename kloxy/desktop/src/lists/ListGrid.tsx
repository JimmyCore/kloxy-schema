// A list as a grid in its own tab: frozen header, sort and filter per column (only the view), find, cells and ranges to
// copy into Excel, and a double click that jumps to the device of the row on the sheet. Bound cells are edited like a
// spreadsheet (type, paste from Excel, fill down, replace, delete); each action is one step in the core, checked by
// the rules, and cells it cannot write are marked with the reason. The grid reads the list again after every change of
// the schematic and keeps the chosen cells on the same devices; rows the open AI proposal changed show in the AI colour.

import { ArrowsClockwise, CaretDown, CaretUp, Copy, MagnifyingGlass, PencilSimple, Plus, Table, Trash, X } from "@phosphor-icons/react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { ListData } from "../cabinet/ipc";
import { proj, type PointFunction } from "../project/ipc";
import { afterChange } from "../project/projectUi";
import { changeHooks } from "../project/sync";
import { ICONS } from "../shell/icons";
import { openPanel } from "../shell/panels/index";
import { editorTarget } from "./listKinds";
import { store, useUi } from "../state";
import { cellKind, colWidths, copyText, findCells, inRange, keepRange, moveCursor, nextSort, objectsText, PROJECT_ROW_LISTS, rangeRefs, stepHit, touchText, visibleRows, wholeView, windowRows, type Range, type RowRef, type Sort } from "./gridLogic";
import { blockMarks, cellKey, clear, devicesTouched, fillDown, grouped, paste, replace, toCells, typeIn, without, type Block, type Plan } from "./gridEdit";
import { ObjectDialog } from "./ObjectDialog";
import { oneObject } from "./objectForm";
import "./lists.css";
import "./grid.css";

const ROW_H = 22;

Object.assign(ICONS, { "list.open": Table });

/** Shows the device of a row on the sheet (the grid's tab gives way to a sheet tab). */
export type ShowRow = (page: number, sym: number) => void;

/** A question before a step: what it touches or which cells block it, and what goes on. */
interface Ask {
  text: string;
  go: string;
  run: () => void;
}

/** The AKS functions of a data point, as offered when adding one. */
const POINT_FUNCTIONS: [PointFunction, string][] = [
  ["A", "Alarm / Störung"],
  ["B", "Betriebsmeldung"],
  ["R", "Rückmeldung"],
  ["S", "Schaltbefehl"],
  ["X", "Messwert"],
  ["Y", "Stellbefehl"],
];

export function ListGrid({ list, active, show }: { list: string; active: boolean; show: ShowRow }) {
  const [data, setData] = useState<ListData | null>(null);
  const [err, setErr] = useState("");
  const [filters, setFilters] = useState<string[]>([]);
  const [sort, setSort] = useState<Sort | null>(null);
  const [find, setFind] = useState("");
  const [hit, setHit] = useState(-1);
  const [range, setRange] = useState<Range | null>(null);
  const [scroll, setScroll] = useState({ top: 0, height: 400 });
  // the cell being typed in, cells that blocked the last step, a question before a step, the replace bar
  const [typing, setTyping] = useState<{ at: number; col: number; value: string } | null>(null);
  const [marks, setMarks] = useState<Map<string, string>>(new Map());
  const [ask, setAsk] = useState<Ask | null>(null);
  const [swap, setSwap] = useState<{ find: string; by: string } | null>(null);
  const [rename, setRename] = useState<{ row: RowRef; tag: string } | null>(null);
  /** the project article or data point whose properties are open */
  const [props, setProps] = useState<string | null>(null);
  /** a new row of the project file being typed: an article number, or aggregate and function of a data point */
  const [fresh, setFresh] = useState<{ text: string; function: PointFunction } | null>(null);
  const projectRows = PROJECT_ROW_LISTS.includes(list);
  const [busy, setBusy] = useState(false);
  // devices the open AI proposal changed
  const [ai, setAi] = useState<Set<number>>(new Set());
  // the cell being typed in as of now: leaving it by key and by blur must write it once
  const typingNow = useRef(typing);
  typingNow.current = typing;
  const body = useRef<HTMLDivElement>(null);
  const findBox = useRef<HTMLInputElement>(null);
  const docPath = useUi((s) => s.docPath);
  // what was shown when the list was read last: to keep the chosen cells on their rows
  const last = useRef<{ data: ListData; shown: number[] } | null>(null);

  const shown = useMemo(() => (data ? visibleRows(data.rows, filters, sort) : []), [data, filters, sort]);
  const hits = useMemo(() => (data ? findCells(data.rows, shown, find) : []), [data, shown, find]);

  // the view as it is now, for reading again from a hook made earlier
  const now = useRef({ filters, sort });
  now.current = { filters, sort };
  const load = async () => {
    try {
      const [d, aiSyms] = await Promise.all([proj.listTable(list), proj.listAiSyms().catch(() => [] as number[])]);
      setAi(new Set(aiSyms));
      const prev = last.current;
      const nowShown = visibleRows(d.rows, now.current.filters, now.current.sort);
      setErr("");
      setRange((r) => (prev ? keepRange(prev.data, prev.shown, r, d, nowShown) : r));
      setData(d);
    } catch (e) {
      setErr(String(e));
    }
  };
  // read when shown and after every change; a hidden grid reads when it is shown again
  useEffect(() => {
    if (active) void load();
    const hook = () => {
      if (active) void load();
    };
    changeHooks.push(hook);
    return () => {
      const i = changeHooks.indexOf(hook);
      if (i >= 0) changeHooks.splice(i, 1);
    };
  }, [list, active, docPath]);
  useEffect(() => {
    if (data) last.current = { data, shown };
  }, [data, shown]);
  useEffect(() => {
    setFilters([]);
    setSort(null);
    setRange(null);
    setTyping(null);
    setAsk(null);
    last.current = null;
  }, [list, docPath]);
  // marks and questions belong to the rows as they were shown
  useEffect(() => {
    setMarks(new Map());
    setAsk(null);
  }, [filters, sort]);
  useEffect(() => {
    const el = body.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setScroll({ top: el.scrollTop, height: el.clientHeight }));
    ro.observe(el);
    return () => ro.disconnect();
  }, [data !== null]);

  const widths = data ? colWidths(data.widths, data.headers.length) : [];
  const template = widths.map((w) => `${w}px`).join(" ");
  const total = widths.reduce((a, w) => a + w, 0);
  const win = windowRows(scroll.top, scroll.height, ROW_H, shown.length);
  const hitCell = hit >= 0 ? hits[hit] : undefined;

  /** Scrolls so that row `at` of the view shows. */
  const reveal = (at: number) => {
    const el = body.current;
    if (!el) return;
    const head = 2 * ROW_H;
    const y = at * ROW_H;
    if (y < el.scrollTop) el.scrollTop = y;
    else if (y + ROW_H > el.scrollTop + el.clientHeight - head) el.scrollTop = y + ROW_H - el.clientHeight + head;
  };

  const copy = (headers: boolean) => {
    if (!data || !shown.length) return;
    const r = range ?? wholeView(data, shown);
    const text = copyText(data, shown, r, headers || !range);
    void navigator.clipboard.writeText(text).then(
      () => store.set({ message: `${text.split("\r\n").length - (headers || !range ? 1 : 0)} Zeilen kopiert: in Excel einfügen mit Strg+V` }),
      (e) => setErr(String(e)),
    );
  };

  const jump = (at: number) => {
    if (!data) return;
    const ref = data.refs[shown[at]];
    if (ref?.page && ref.syms.length) show(ref.page, ref.syms[0]);
    else store.set({ message: "Diese Zeile zeigt auf kein Gerät im Schema." });
  };

  const stepFind = (back: boolean) => {
    const n = stepHit(hits.length, hit, back);
    setHit(n);
    if (n >= 0) {
      const c = hits[n];
      setRange({ anchor: c, cursor: c });
      reveal(c.row);
    }
  };

  /** Sends the writes of `plan` as one step. Cells the core refuses are marked; with `validOnly` the others are set. */
  const send = async (plan: Plan, validOnly: boolean) => {
    if (!plan.writes.length) return;
    setBusy(true);
    setAsk(null);
    try {
      const r = await proj.listSetCells(toCells(plan), validOnly);
      const refused: Block[] = r.refused.map((x) => ({ at: plan.writes[x.index].at, col: plan.writes[x.index].col, reason: x.reason }));
      setMarks(blockMarks(refused));
      await afterChange(r);
      if (r.set === 0 && refused.length && refused.length < plan.writes.length) {
        const skip = new Set(r.refused.map((x) => x.index));
        setAsk({ text: r.message, go: "Nur gültige übernehmen", run: () => void send(without(plan, skip), true) });
      }
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  /** An action of the grid: blocked cells are marked, a step on grouped rows or with blocked cells asks first. */
  const run = (plan: Plan) => {
    setMarks(blockMarks(plan.blocked));
    setAsk(null);
    if (!plan.writes.length) {
      if (plan.blocked.length) store.set({ message: plan.blocked[0].reason });
      return;
    }
    const n = devicesTouched(plan);
    if (plan.blocked.length) {
      const cells = plan.blocked.length === 1 ? "1 Zelle lässt" : `${plan.blocked.length} Zellen lassen`;
      setAsk({ text: `${cells} sich nicht ändern: ${plan.blocked[0].reason}`, go: "Nur gültige übernehmen", run: () => void send(plan, true) });
    } else if (grouped(plan)) {
      setAsk({ text: `Betrifft ${n} Geräte.`, go: "Übernehmen", run: () => void send(plan, false) });
    } else void send(plan, false);
  };

  /** A cable not drawn yet, in plant and place of the sheet shown; a project article or data point of the project file. */
  const addRow = async () => {
    const page = store.get().page;
    const row = !fresh
      ? { page }
      : list === "datenpunkte"
        ? { page, aggregate: fresh.text.trim(), function: fresh.function }
        : { page, article: fresh.text.trim() };
    setBusy(true);
    try {
      const r = await proj.listRowAdd(list, row);
      setFresh(null);
      await afterChange(r);
      await load();
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  /** Deleting the chosen rows asks first, naming the symbols and cores that go along. */
  const deleteRows = async () => {
    if (!data || !range) return;
    const refs = rangeRefs(data, shown, range);
    if (!refs.length) return;
    try {
      const touch = await proj.listRowsTouch(list, refs);
      setAsk({
        text: projectRows ? objectsText(touch) : touchText(touch),
        go: "Löschen",
        run: () => {
          setAsk(null);
          setBusy(true);
          proj
            .listRowsDelete(list, refs)
            .then(async (r) => {
              setRange(null);
              await afterChange(r);
              await load();
            })
            .catch((e) => setErr(String(e)))
            .finally(() => setBusy(false));
        },
      });
    } catch (e) {
      setErr(String(e));
    }
  };

  /** Renaming asks for the new tag of the cable in the cursor row. */
  const startRename = async () => {
    if (!data || !range) return;
    const row = data.refs[shown[range.cursor.row]];
    if (!row?.tag) return;
    try {
      const [t] = await proj.listRowsTouch(list, [row]);
      setRename({ row, tag: t?.tag ?? "" });
    } catch (e) {
      setErr(String(e));
    }
  };

  const doRename = () => {
    if (!rename) return;
    setBusy(true);
    proj
      .listRowRename(list, rename.row, rename.tag)
      .then(async (r) => {
        setRename(null);
        await afterChange(r);
        await load();
      })
      .catch((e) => setErr(String(e)))
      .finally(() => setBusy(false));
  };

  /** Typing starts in the cursor cell, with the key typed or the value it has. */
  const startTyping = (value?: string) => {
    if (!data || !range) return;
    const { row: at, col } = range.cursor;
    const r = shown[at];
    if (cellKind(data, col) !== "bound") {
      store.set({ message: `«${data.headers[col]}» kommt aus dem Schema; Doppelklick zeigt die Quelle.` });
      return;
    }
    setTyping({ at, col, value: value ?? data.rows[r][col] ?? "" });
  };

  /** Ends typing: writes the value and moves on like a spreadsheet (Enter down, Tab right). */
  const endTyping = (keep: boolean, move?: "down" | "right" | "left" | "up") => {
    const t = typingNow.current;
    if (!t || !data) return;
    typingNow.current = null;
    setTyping(null);
    body.current?.focus();
    if (keep) run(typeIn(data, shown, t.at, t.col, t.value));
    if (move && range) {
      const key = { down: "ArrowDown", up: "ArrowUp", right: "ArrowRight", left: "ArrowLeft" }[move];
      const next = moveCursor({ anchor: range.cursor, cursor: range.cursor }, key, shown.length, data.headers.length, 1, { shift: false, ctrl: false });
      setRange({ anchor: next.cursor, cursor: next.cursor });
      reveal(next.cursor.row);
    }
  };

  const doReplace = () => {
    if (!data || !swap?.find) return;
    const r = range && (range.anchor.row !== range.cursor.row || range.anchor.col !== range.cursor.col) ? range : null;
    const plan = replace(data, shown, swap.find, swap.by, r);
    if (!plan.writes.length) store.set({ message: `«${swap.find}» kommt in keiner änderbaren Zelle${r ? " der Auswahl" : ""} vor.` });
    else run(plan);
  };

  const onPaste = (e: React.ClipboardEvent) => {
    if (!data || !range || typing) return;
    const text = e.clipboardData.getData("text/plain");
    if (!text) return;
    e.preventDefault();
    run(paste(data, shown, range, text));
  };

  const key = (e: React.KeyboardEvent) => {
    if (!data || typing) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (ctrl && k === "c") copy(e.shiftKey);
    else if (ctrl && k === "a") setRange(wholeView(data, shown));
    else if (ctrl && k === "f") findBox.current?.focus();
    else if (ctrl && k === "v") {
      // the paste event brings the text; the sheet must not paste too
      e.stopPropagation();
      return;
    } else if (ctrl && k === "x" && range) {
      copy(false);
      run(clear(data, shown, range));
    } else if (ctrl && k === "h") setSwap((s) => s ?? { find: find, by: "" });
    else if (ctrl && k === "d" && range) run(fillDown(data, shown, range));
    else if ((e.key === "Delete" || e.key === "Backspace") && range && !ctrl) run(clear(data, shown, range));
    else if (e.key === "F2" && range) startTyping();
    else if (e.key.length === 1 && !ctrl && !e.altKey && range && e.key !== " ") startTyping(e.key);
    else if (e.key === "Enter" && range) jump(range.cursor.row);
    else if (e.key === "Escape") {
      setRange(null);
      setAsk(null);
      setMarks(new Map());
    }
    else if (range) {
      const page = Math.max(1, Math.floor((body.current?.clientHeight ?? 200) / ROW_H) - 3);
      const next = moveCursor(range, e.key, shown.length, data.headers.length, page, { shift: e.shiftKey, ctrl });
      if (next === range) return;
      setRange(next);
      reveal(next.cursor.row);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };

  const down = (e: React.MouseEvent, row: number, col: number) => {
    if (e.button !== 0) return;
    const cell = { row, col };
    setRange(e.shiftKey && range ? { anchor: range.anchor, cursor: cell } : { anchor: cell, cursor: cell });
    body.current?.focus();
    if (e.shiftKey) return;
    // drag to choose a range
    const move = (m: MouseEvent) => {
      const el = document.elementFromPoint(m.clientX, m.clientY)?.closest<HTMLElement>("[data-cell]");
      if (!el) return;
      const [r, c] = el.dataset.cell!.split(":").map(Number);
      setRange({ anchor: cell, cursor: { row: r, col: c } });
    };
    const up = () => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  const barKey = (e: React.KeyboardEvent) => {
    e.stopPropagation();
    if (e.key === "Enter") doReplace();
    if (e.key === "Escape") setSwap(null);
  };

  const filtered = filters.some((f) => f.trim());
  /** the one project article or data point the chosen rows show */
  const chosenObject = data && range && projectRows ? oneObject(rangeRefs(data, shown, range)) : null;
  return (
    <div className="lg" role="tabpanel" aria-label={data?.title ?? "Liste"} style={active ? undefined : { display: "none" }}>
      <div className="lg-bar">
        <span className="lg-title">{data?.title ?? "…"}</span>
        <span className="sg-muted lg-count">{data ? (filtered ? `${shown.length} von ${data.rows.length} Zeilen` : `${data.rows.length} Zeilen`) : ""}</span>
        <span className="lg-err" title={err}>{err}</span>
        <span className="lg-find">
          <MagnifyingGlass size={13} />
          <input
            ref={findBox}
            className="sg-input"
            value={find}
            placeholder="Suchen"
            aria-label="In der Liste suchen"
            onChange={(e) => {
              setFind(e.target.value);
              setHit(-1);
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter") stepFind(e.shiftKey);
              if (e.key === "Escape") setFind("");
              e.stopPropagation();
            }}
          />
          <span className="sg-muted lg-hits">{find.trim() ? `${hit >= 0 ? hit + 1 : 0}/${hits.length}` : ""}</span>
          <button type="button" className="sg-btn sg-btn--icon" disabled={!hits.length} aria-label="Vorheriger Treffer" title="Vorheriger Treffer (Umschalt+Enter)" onClick={() => stepFind(true)}>
            <CaretUp size={12} />
          </button>
          <button type="button" className="sg-btn sg-btn--icon" disabled={!hits.length} aria-label="Nächster Treffer" title="Nächster Treffer (Enter)" onClick={() => stepFind(false)}>
            <CaretDown size={12} />
          </button>
        </span>
        <button type="button" className="sg-btn" disabled={!filtered} title="Alle Spaltenfilter leeren" onClick={() => setFilters([])}>
          <X size={12} /> Filter
        </button>
        <button type="button" className="sg-btn" disabled={!shown.length} title="Gewählte Zellen kopieren, ohne Auswahl die ganze Ansicht mit Spaltentiteln (Strg+C, mit Titeln Strg+Umschalt+C)" onClick={() => copy(true)}>
          <Copy size={13} /> Kopieren
        </button>
        <button type="button" className={`sg-btn${swap ? " is-on" : ""}`} disabled={!data?.edit.some(Boolean)} title="Suchen und ersetzen in den änderbaren Zellen (Strg+H)" onClick={() => setSwap((s) => (s ? null : { find, by: "" }))}>
          <ArrowsClockwise size={13} /> Ersetzen
        </button>
        {projectRows && (
          <>
            <button
              type="button"
              className={`sg-btn${fresh ? " is-on" : ""}`}
              disabled={busy}
              title={list === "datenpunkte" ? "Einen Datenpunkt im Projekt anlegen (Anlage des gezeigten Blatts)" : "Einen Projektartikel anlegen: Ersatzteil, Verschraubung oder Kleinmaterial (Anlage und Schrank des gezeigten Blatts)"}
              onClick={() => setFresh((f) => (f ? null : { text: "", function: "S" }))}
            >
              <Plus size={13} /> {list === "datenpunkte" ? "Datenpunkt" : "Artikel"}
            </button>
            <button type="button" className="sg-btn" disabled={busy || !range} title="Die gewählten Zeilen aus dem Projekt löschen" onClick={() => void deleteRows()}>
              <Trash size={13} /> Löschen
            </button>
            <button
              type="button"
              className="sg-btn"
              disabled={busy || !chosenObject}
              title="Alle Angaben der gewählten Zeile: Anlage, Schrank, Schlüssel des Datenpunkts, Signal, BACnet"
              onClick={() => setProps(chosenObject)}
            >
              <PencilSimple size={13} /> Eigenschaften
            </button>
          </>
        )}
        {list === "kabel" && (
          <>
            <button type="button" className="sg-btn" disabled={busy} title="Ein Kabel anlegen, das noch kein Symbol hat (Anlage und Ort des gezeigten Blatts)" onClick={() => void addRow()}>
              <Plus size={13} /> Kabel
            </button>
            <button type="button" className="sg-btn" disabled={busy || !range} title="Die gewählten Kabel löschen, mit Kabelsymbol und Adern auf den Blättern" onClick={() => void deleteRows()}>
              <Trash size={13} /> Löschen
            </button>
            <button type="button" className="sg-btn" disabled={busy || !range} title="Das Kabel der Zeile umbenennen; Kabelsymbol und Adern auf den Blättern folgen" onClick={() => void startRename()}>
              <PencilSimple size={13} /> Umbenennen
            </button>
          </>
        )}
        <button
          type="button"
          className="sg-btn"
          title="Spalten, Filter und Reihenfolge dieser Liste im Listen-Editor ändern (für die Firma oder das Projekt)"
          onClick={() => {
            editorTarget.id = list;
            openPanel("lists.editor");
          }}
        >
          <PencilSimple size={13} /> Spalten
        </button>
      </div>
      {swap && (
        <div className="lg-bar lg-swap">
          <input className="sg-input" value={swap.find} placeholder="Suchen" aria-label="Suchen nach" autoFocus onChange={(e) => setSwap({ ...swap, find: e.target.value })} onKeyDown={(e) => barKey(e)} />
          <input className="sg-input" value={swap.by} placeholder="Ersetzen durch" aria-label="Ersetzen durch" onChange={(e) => setSwap({ ...swap, by: e.target.value })} onKeyDown={(e) => barKey(e)} />
          <button type="button" className="sg-btn" disabled={!swap.find || busy} title="In der Auswahl, ohne Auswahl in allen gezeigten Zeilen" onClick={doReplace}>
            Alle ersetzen
          </button>
          <button type="button" className="sg-btn sg-btn--icon" aria-label="Ersetzen schliessen" onClick={() => setSwap(null)}>
            <X size={12} />
          </button>
        </div>
      )}
      {fresh && (
        <div className="lg-bar lg-swap">
          <input
            className="sg-input"
            value={fresh.text}
            placeholder={list === "datenpunkte" ? "Aggregat, z. B. PU001" : "Artikelnummer"}
            aria-label={list === "datenpunkte" ? "Aggregat" : "Artikelnummer"}
            autoFocus
            onChange={(e) => setFresh({ ...fresh, text: e.target.value })}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key === "Enter" && fresh.text.trim()) void addRow();
              if (e.key === "Escape") setFresh(null);
            }}
          />
          {list === "datenpunkte" && (
            <select className="sg-input" value={fresh.function} aria-label="Funktion" onChange={(e) => setFresh({ ...fresh, function: e.target.value as PointFunction })}>
              {POINT_FUNCTIONS.map(([code, label]) => (
                <option key={code} value={code}>
                  {code} {label}
                </option>
              ))}
            </select>
          )}
          <button type="button" className="sg-btn" disabled={!fresh.text.trim() || busy} onClick={() => void addRow()}>
            Anlegen
          </button>
          <button type="button" className="sg-btn sg-btn--icon" aria-label="Anlegen schliessen" onClick={() => setFresh(null)}>
            <X size={12} />
          </button>
        </div>
      )}
      {props && <ObjectDialog object={props} onClose={() => setProps(null)} onChanged={load} />}
      {rename && (
        <div className="lg-bar lg-swap">
          <input
            className="sg-input"
            value={rename.tag}
            placeholder="Kennzeichen, z. B. W12"
            aria-label="Neues Kennzeichen"
            autoFocus
            onChange={(e) => setRename({ ...rename, tag: e.target.value })}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key === "Enter") doRename();
              if (e.key === "Escape") setRename(null);
            }}
          />
          <button type="button" className="sg-btn" disabled={!rename.tag.trim() || busy} onClick={doRename}>
            Umbenennen
          </button>
          <button type="button" className="sg-btn sg-btn--icon" aria-label="Umbenennen schliessen" onClick={() => setRename(null)}>
            <X size={12} />
          </button>
        </div>
      )}
      {ask && (
        <div className="lg-bar lg-ask" role="alert">
          <span className="lg-ask-text" title={ask.text}>{ask.text}</span>
          <button type="button" className="sg-btn sg-btn--primary" disabled={busy} onClick={ask.run}>
            {ask.go}
          </button>
          <button type="button" className="sg-btn" onClick={() => setAsk(null)}>
            Abbrechen
          </button>
        </div>
      )}
      {!data ? (
        <div className="sg-muted lt-empty">{err ? "–" : "…"}</div>
      ) : (
        <div
          ref={body}
          className="lg-body"
          tabIndex={0}
          role="grid"
          aria-rowcount={shown.length + 2}
          aria-colcount={data.headers.length}
          aria-multiselectable="true"
          onKeyDown={key}
          onPaste={onPaste}
          aria-busy={busy}
          onScroll={(e) => setScroll({ top: e.currentTarget.scrollTop, height: e.currentTarget.clientHeight })}
        >
          <div className="lg-sheet" style={{ width: total, height: (shown.length + 2) * ROW_H }}>
            <div className="lg-head" role="row" style={{ gridTemplateColumns: template }}>
              {data.headers.map((h, c) => (
                <div
                  key={c}
                  role="columnheader"
                  className={`lg-th is-${cellKind(data, c)}`}
                  aria-sort={sort?.col === c ? (sort.up ? "ascending" : "descending") : undefined}
                  title={cellKind(data, c) === "bound" ? `${h}: Wert des Geräts` : `${h}: aus dem Schema abgeleitet, Doppelklick zeigt die Quelle`}
                  onClick={() => setSort(nextSort(sort, c))}
                >
                  <span>{h}</span>
                  {sort?.col === c && (sort.up ? <CaretUp size={10} weight="bold" /> : <CaretDown size={10} weight="bold" />)}
                </div>
              ))}
            </div>
            <div className="lg-filters" role="row" style={{ gridTemplateColumns: template }}>
              {data.headers.map((h, c) => (
                <input
                  key={c}
                  className="lg-filter"
                  value={filters[c] ?? ""}
                  placeholder="Filter"
                  aria-label={`Filter ${h}`}
                  onChange={(e) => {
                    const f = data.headers.map((_, i) => filters[i] ?? "");
                    f[c] = e.target.value;
                    setFilters(f);
                    setRange(null);
                  }}
                  onKeyDown={(e) => e.stopPropagation()}
                />
              ))}
            </div>
            {shown.slice(win.from, win.to).map((r, k) => {
              const at = win.from + k;
              return (
                <div key={r} className={`lg-row${data.refs[r]?.syms.some((x) => ai.has(x)) ? " is-ai" : ""}`} role="row" aria-rowindex={at + 3} style={{ top: (at + 2) * ROW_H, gridTemplateColumns: template }}>
                  {data.rows[r].map((v, c) => {
                    const on = inRange(range, at, c);
                    const cur = range?.cursor.row === at && range.cursor.col === c;
                    const found = hitCell?.row === at && hitCell.col === c;
                    const mark = marks.get(cellKey(at, c));
                    const kind = cellKind(data, c);
                    if (typing && typing.at === at && typing.col === c) {
                      return (
                        <input
                          key={c}
                          className="lg-td lg-typing"
                          aria-label={data.headers[c]}
                          autoFocus
                          value={typing.value}
                          onChange={(e) => setTyping({ ...typing, value: e.target.value })}
                          onBlur={() => endTyping(true)}
                          onKeyDown={(e) => {
                            e.stopPropagation();
                            if (e.key === "Enter") endTyping(true, e.shiftKey ? "up" : "down");
                            else if (e.key === "Tab") {
                              e.preventDefault();
                              endTyping(true, e.shiftKey ? "left" : "right");
                            } else if (e.key === "Escape") endTyping(false);
                          }}
                        />
                      );
                    }
                    return (
                      <div
                        key={c}
                        role="gridcell"
                        data-cell={`${at}:${c}`}
                        aria-selected={on}
                        aria-readonly={kind !== "bound"}
                        aria-invalid={mark ? true : undefined}
                        className={`lg-td is-${kind}${on ? " is-on" : ""}${cur ? " is-cursor" : ""}${found ? " is-hit" : ""}${mark ? " is-blocked" : ""}`}
                        title={mark ?? v}
                        onMouseDown={(e) => down(e, at, c)}
                        onDoubleClick={() => {
                          if (kind === "bound") {
                            setRange({ anchor: { row: at, col: c }, cursor: { row: at, col: c } });
                            setTyping({ at, col: c, value: v });
                          } else jump(at);
                        }}
                      >
                        {v}
                      </div>
                    );
                  })}
                </div>
              );
            })}
            {shown.length === 0 && <div className="lg-none sg-muted" style={{ top: 2 * ROW_H }}>{data.rows.length ? "Nichts passt zu den Filtern" : "Leer"}</div>}
          </div>
        </div>
      )}
    </div>
  );
}
