// A list as a grid in its own tab, read-only: frozen header, sort and filter per column (only the view), find, cells and
// ranges to copy into Excel, and a double click that jumps to the device of the row on the sheet. The grid reads the
// list again after every change of the schematic and keeps the chosen cells on the same devices.

import { CaretDown, CaretUp, Copy, MagnifyingGlass, Table, X } from "@phosphor-icons/react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { ListData } from "../cabinet/ipc";
import { proj } from "../project/ipc";
import { changeHooks } from "../project/sync";
import { ICONS } from "../shell/icons";
import { store, useUi } from "../state";
import { cellKind, colWidths, copyText, findCells, inRange, keepRange, moveCursor, nextSort, stepHit, visibleRows, wholeView, windowRows, type Range, type Sort } from "./gridLogic";
import "./lists.css";
import "./grid.css";

const ROW_H = 22;

Object.assign(ICONS, { "list.open": Table });

/** Shows the device of a row on the sheet (the grid's tab gives way to a sheet tab). */
export type ShowRow = (page: number, sym: number) => void;

export function ListGrid({ list, active, show }: { list: string; active: boolean; show: ShowRow }) {
  const [data, setData] = useState<ListData | null>(null);
  const [err, setErr] = useState("");
  const [filters, setFilters] = useState<string[]>([]);
  const [sort, setSort] = useState<Sort | null>(null);
  const [find, setFind] = useState("");
  const [hit, setHit] = useState(-1);
  const [range, setRange] = useState<Range | null>(null);
  const [scroll, setScroll] = useState({ top: 0, height: 400 });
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
      const d = await proj.listTable(list);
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
    last.current = null;
  }, [list, docPath]);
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

  const key = (e: React.KeyboardEvent) => {
    if (!data) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const k = e.key.length === 1 ? e.key.toLowerCase() : e.key;
    if (ctrl && k === "c") copy(e.shiftKey);
    else if (ctrl && k === "a") setRange(wholeView(data, shown));
    else if (ctrl && k === "f") findBox.current?.focus();
    else if (e.key === "Enter" && range) jump(range.cursor.row);
    else if (e.key === "Escape") setRange(null);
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

  const filtered = filters.some((f) => f.trim());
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
      </div>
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
                <div key={r} className="lg-row" role="row" aria-rowindex={at + 3} style={{ top: (at + 2) * ROW_H, gridTemplateColumns: template }}>
                  {data.rows[r].map((v, c) => {
                    const on = inRange(range, at, c);
                    const cur = range?.cursor.row === at && range.cursor.col === c;
                    const found = hitCell?.row === at && hitCell.col === c;
                    return (
                      <div
                        key={c}
                        role="gridcell"
                        data-cell={`${at}:${c}`}
                        aria-selected={on}
                        className={`lg-td is-${cellKind(data, c)}${on ? " is-on" : ""}${cur ? " is-cursor" : ""}${found ? " is-hit" : ""}`}
                        title={v}
                        onMouseDown={(e) => down(e, at, c)}
                        onDoubleClick={() => jump(at)}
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
