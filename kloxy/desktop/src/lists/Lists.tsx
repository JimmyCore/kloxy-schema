// Reiter „Listen“: Stückliste, Geräte, Klemmen, Kabel, E/A, Bauteile als
// Tabellen, dazu die Auswertungen ohne Listenblatt (Adern, Verbindungen, Datenpunkte, Anlagen; früher ein eigenes Fenster)
// und die Listenblätter. Eine Liste ist eine Sicht auf das Projekt: was hier geändert wird, ändert der Kern
// wie im Blatt (`list_set_cells`), die Listenblätter folgen. Klick wählt (Strg/Umschalt: mehrere), Doppelklick auf eine
// bearbeitbare Zelle ändert sie für alle gewählten Zeilen, sonst springt er zum Gerät.

import { CaretDown, CaretUp } from "@phosphor-icons/react";
import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useRef, useState } from "react";
import { execKernel } from "../commands/registry";
import type { ListData, ListField } from "../cabinet/ipc";
import { proj, type ListOverview } from "../project/ipc";
import { store, useUi, view } from "../state";
import { showSymbol } from "../plant/DeviceTree";
import { HScroll } from "../shell/HScroll";
import { openPanel } from "../shell/panels/index";
import { afterChange } from "../project/projectUi";
import { writableRow } from "./gridLogic";
import "./lists.css";

/** Reiter der Tabelle: Listenart im Kern und, wo es Listenblätter gibt, ihre Art. */
const KINDS: { id: string; label: string; sheet?: string; table?: boolean }[] = [
  { id: "stueck", label: "Stückliste", sheet: "stueck" },
  { id: "geraete", label: "Geräte", table: true },
  { id: "klemmen", label: "Klemmen", sheet: "klemmen" },
  { id: "kabel", label: "Kabel", sheet: "kabel" },
  { id: "adern", label: "Adern" },
  { id: "verbindungen", label: "Verbindungen" },
  { id: "eingabe", label: "E/A", table: true },
  { id: "datenpunkte", label: "Datenpunkte" },
  { id: "anlagen", label: "Anlagen" },
  { id: "bauteile", label: "Bauteile", table: true },
  { id: "blaetter", label: "Blätter" },
];

/** Natürlich sortieren: X1:2 vor X1:10. */
const coll = new Intl.Collator("de-CH", { numeric: true, sensitivity: "base" });

let lastKind = "klemmen";

export function ListsTab() {
  const [kind, setKind] = useState(lastKind);
  const [data, setData] = useState<ListData | null>(null);
  const [ov, setOv] = useState<ListOverview | null>(null);
  const [sorted, setSorted] = useState(true);
  const [q, setQ] = useState("");
  const [strip, setStrip] = useState("");
  const [sort, setSort] = useState<{ col: number; up: boolean } | null>(null);
  const [sel, setSel] = useState<Set<number>>(new Set());
  const [anchor, setAnchor] = useState<number | null>(null);
  const [edit, setEdit] = useState<{ row: number; col: number; value: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  // neu lesen, wenn sich am Projekt etwas tut
  const nav = useUi((s) => s.nav);
  const pages = useUi((s) => s.pages);
  const dirty = useUi((s) => s.dirty);
  const undo = useUi((s) => s.canUndo);

  useEffect(() => {
    lastKind = kind;
    let alive = true;
    setErr("");
    const table = kind === "blaetter" ? Promise.resolve(null) : proj.listTable(kind);
    Promise.all([table, proj.listOverview(), proj.listTerminalsSorted()])
      .then(([d, o, s]) => {
        if (!alive) return;
        setData(d);
        setOv(o);
        setSorted(s);
      })
      .catch((e) => alive && (setData(null), setErr(String(e))));
    return () => {
      alive = false;
    };
  }, [kind, nav, pages, dirty, undo]);

  // Auswahl und Bearbeiten gelten für eine Liste
  useEffect(() => {
    setSel(new Set());
    setAnchor(null);
    setEdit(null);
    setSort(null);
    setStrip("");
  }, [kind]);

  const strips = useMemo(() => {
    if (kind !== "klemmen" || !data) return [];
    return [...new Set(data.rows.map((r) => r[0]).filter(Boolean))].sort(coll.compare);
  }, [kind, data]);

  // sichtbare Zeilen (Index in `data.rows`): Leiste, Suche, Sortierung
  const shown = useMemo(() => {
    if (!data) return [];
    const needle = q.trim().toLowerCase();
    let idx = data.rows.map((_, i) => i);
    if (strip) idx = idx.filter((i) => data.rows[i][0] === strip);
    if (needle) idx = idx.filter((i) => data.rows[i].some((c) => c.toLowerCase().includes(needle)));
    if (sort) idx.sort((a, b) => (sort.up ? 1 : -1) * coll.compare(data.rows[a][sort.col] ?? "", data.rows[b][sort.col] ?? ""));
    return idx;
  }, [data, q, strip, sort]);

  const act = async <T extends { message?: string; changed: number[]; gen: number; flags: import("../ipc").Flags }>(f: () => Promise<T>) => {
    setBusy(true);
    setErr("");
    try {
      await afterChange(await f());
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  const click = (i: number, e: React.MouseEvent) => {
    const next = new Set(e.ctrlKey || e.metaKey ? sel : []);
    if (e.shiftKey && anchor !== null) {
      const a = shown.indexOf(anchor);
      const b = shown.indexOf(i);
      for (let k = Math.min(a, b); k <= Math.max(a, b); k++) next.add(shown[k]);
    } else if ((e.ctrlKey || e.metaKey) && next.has(i)) {
      next.delete(i);
    } else {
      next.add(i);
      setAnchor(i);
    }
    setSel(next);
  };

  const dbl = (i: number, col: number) => {
    if (!data) return;
    const field = data.edit[col];
    if (field && writableRow(data.refs[i])) {
      if (!sel.has(i)) setSel(new Set([i]));
      setEdit({ row: i, col, value: data.rows[i][col] ?? "" });
      return;
    }
    const r = data.refs[i];
    if (r?.page && r.syms.length) void showSymbol(r.page, r.syms[0]);
  };

  const commit = () => {
    if (!data || !edit) return;
    const field = data.edit[edit.col] as ListField;
    const rows = (sel.has(edit.row) ? [...sel] : [edit.row]).filter((i) => writableRow(data.refs[i]));
    const value = edit.value;
    setEdit(null);
    if (value === data.rows[edit.row][edit.col] && rows.length === 1) return;
    const cells = rows.map((i) => ({ field, syms: data.refs[i].syms, tag: data.refs[i].tag, wires: data.refs[i].wires, objects: data.refs[i].objects, page: data.refs[i].page, value }));
    void act(async () => {
      const r = await proj.listSetCells(cells, false);
      if (r.refused.length) throw new Error(r.refused[0].reason);
      return r;
    });
  };

  const exportAs = async (ext: "csv" | "xlsx") => {
    const k = KINDS.find((x) => x.id === kind);
    const name = data?.title ?? k?.label ?? "Liste";
    const path = await save({ title: `${name} speichern`, defaultPath: `${name}.${ext}`, filters: [ext === "csv" ? { name: "CSV (Excel)", extensions: ["csv"] } : { name: "Excel", extensions: ["xlsx"] }] });
    if (!path) return;
    try {
      const n = ext === "csv" ? await proj.listExportCsv(kind, path) : await proj.listExportXlsx([kind], path);
      setErr("");
      store.set({ message: `${name}: ${n} Zeilen → ${path}` });
    } catch (e) {
      setErr(String(e));
    }
  };

  const info = KINDS.find((k) => k.id === kind);
  const stat = info?.sheet ? ov?.stats.find((s) => s.kind === info.sheet) : undefined;
  const sheets = info?.sheet ? (ov?.sheets ?? []).filter((s) => s.kind === info.sheet) : info?.table ? (ov?.sheets ?? []).filter((s) => s.kind === kind) : [];
  const missing = stat && !stat.fits ? stat.needed - stat.capacity : 0;

  return (
    <div className="ls lt">
      <div className="ls-bar">
        <HScroll className="lt-kinds-box" trackClassName="lt-kinds" role="tablist" label="Liste" cur=".lt-kind.is-on" watch={kind}>
          {KINDS.map((k) => (
            <button key={k.id} type="button" role="tab" aria-selected={kind === k.id} className={`lt-kind${kind === k.id ? " is-on" : ""}`} onClick={() => setKind(k.id)}>
              {k.label}
            </button>
          ))}
        </HScroll>
        {(kind === "eingabe" || kind === "datenpunkte") && (
          <button type="button" className="sg-btn" title="Steuergeräte (DDC, SPS) festlegen, deren Kanäle die Datenpunkte bilden" onClick={() => openPanel("io.module")}>
            Steuergeräte …
          </button>
        )}
        {kind === "klemmen" && (
          <>
            <span className="ls-sep" />
            <select className="sg-input lt-strip" value={strip} aria-label="Leiste" onChange={(e) => setStrip(e.target.value)}>
              <option value="">alle Leisten</option>
              {strips.map((s) => <option key={s} value={s}>{s}</option>)}
            </select>
            <button type="button" className="sg-btn" disabled={busy || !strip} title="Klemmen der Leiste neu durchnummerieren" onClick={() => void execKernel("term.number", `leiste=${strip.replace(/^=[^-]*/, "")}`)}>
              Nummerieren
            </button>
            <button type="button" className={`sg-btn lt-toggle${sorted ? " is-on" : ""}`} aria-pressed={sorted} disabled={busy} title={sorted ? "Klemmenplan nach Leiste und Nummer (Klick: wie eingefügt)" : "Klemmenplan wie eingefügt (Klick: nach Leiste und Nummer)"} onClick={() => void act(() => proj.listTerminalOrder(sorted))}>
              nach Leiste
            </button>
          </>
        )}
        <span className="ls-err" title={err}>{err}</span>
        {kind !== "blaetter" && (
          <>
            <input className="sg-input ls-search" value={q} placeholder="Suchen" aria-label="In der Liste suchen" onChange={(e) => setQ(e.target.value)} />
            <button type="button" className="sg-btn" disabled={!data?.rows.length} onClick={() => void exportAs("csv")}>CSV</button>
            <button type="button" className="sg-btn" disabled={!data?.rows.length} onClick={() => void exportAs("xlsx")}>Excel</button>
          </>
        )}
      </div>
      <div className="ls-body">
        {kind === "blaetter" ? (
          <SheetsTable ov={ov} busy={busy} rebuild={() => void act(() => proj.listRebuild())} />
        ) : !data ? (
          <div className="sg-muted lt-empty">{err ? "–" : "…"}</div>
        ) : (
          <table className="sg-table ls-table lt-table" aria-label={data.title} aria-multiselectable="true">
            <thead>
              <tr>
                {data.headers.map((h, c) => (
                  <th key={c} className={data.edit[c] ? "is-edit" : undefined} onClick={() => setSort((s) => (s?.col === c ? (s.up ? { col: c, up: false } : null) : { col: c, up: true }))} aria-sort={sort?.col === c ? (sort.up ? "ascending" : "descending") : undefined}>
                    {h}
                    {sort?.col === c && (sort.up ? <CaretUp size={10} weight="bold" /> : <CaretDown size={10} weight="bold" />)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {shown.map((i) => (
                <tr key={i} className={sel.has(i) ? "is-selected" : undefined} aria-selected={sel.has(i)} onClick={(e) => click(i, e)}>
                  {data.rows[i].map((v, c) =>
                    edit && edit.row === i && edit.col === c ? (
                      <td key={c} className="lt-editing">
                        <CellInput value={edit.value} onChange={(value) => setEdit({ ...edit, value })} onCommit={commit} onCancel={() => setEdit(null)} />
                      </td>
                    ) : (
                      <td key={c} className={data.edit[c] && writableRow(data.refs[i]) ? "is-edit" : undefined} title={v} onDoubleClick={() => dbl(i, c)}>
                        {v}
                      </td>
                    ),
                  )}
                </tr>
              ))}
              {shown.length === 0 && (
                <tr>
                  <td colSpan={data.headers.length} className="sg-muted">{data.rows.length ? "Nichts gefunden" : "Leer"}</td>
                </tr>
              )}
            </tbody>
          </table>
        )}
      </div>
      {kind !== "blaetter" && (info?.sheet || info?.table) && (
        <div className="lt-foot">
          <span className="lt-sheets">
            {sheets.length === 0 ? (
              <span className="sg-muted">kein Listenblatt</span>
            ) : (
              sheets.map((s) => (
                <button key={s.page} type="button" className="lt-page" onClick={() => view.sheet?.scrollToPage(s.page)} title={s.title}>
                  {s.page}
                </button>
              ))
            )}
            {stat && <span className={`mono lt-cap${missing ? " is-short" : ""}`}>{stat.needed}/{stat.capacity}</span>}
          </span>
          {sel.size > 1 && <span className="sg-muted">{sel.size} gewählt</span>}
          {missing > 0 && (
            <button type="button" className="sg-btn" disabled={busy} title={`Es fehlen ${missing} Zeilen`} onClick={() => void act(() => proj.listFill(info?.sheet))}>
              Blätter ergänzen
            </button>
          )}
          {info?.sheet && (
            <button type="button" className="sg-btn" disabled={busy} onClick={() => void act(async () => { const r = await proj.listAddSheet(info.sheet!); return { ...r, changed: r.changed.length ? r.changed : [r.page] }; })}>
              Blatt anlegen
            </button>
          )}
          {info?.table && (
            <button type="button" className="sg-btn" disabled={busy || !data?.rows.length} title="Als Tabellenblatt ins Schema; erneut schreiben ersetzt es" onClick={() => void act(() => proj.listWrite(kind))}>
              {sheets.length ? "Blatt erneuern" : "Blatt anlegen"}
            </button>
          )}
        </div>
      )}
    </div>
  );
}

export function CellInput({ value, onChange, onCommit, onCancel }: { value: string; onChange: (v: string) => void; onCommit: () => void; onCancel: () => void }) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    ref.current?.focus();
    ref.current?.select();
  }, []);
  return (
    <input
      ref={ref}
      className="sg-input lt-cell"
      value={value}
      aria-label="Wert"
      onChange={(e) => onChange(e.target.value)}
      onClick={(e) => e.stopPropagation()}
      onBlur={onCommit}
      onKeyDown={(e) => {
        if (e.key === "Enter") onCommit();
        if (e.key === "Escape") onCancel();
      }}
    />
  );
}

/** Alle Listenblätter des Projekts; Klick zeigt das Blatt. */
function SheetsTable({ ov, busy, rebuild }: { ov: ListOverview | null; busy: boolean; rebuild: () => void }) {
  if (!ov) return <div className="sg-muted lt-empty">…</div>;
  return (
    <table className="sg-table ls-table lt-table" aria-label="Listenblätter">
      <thead>
        <tr>
          <th style={{ width: 70 }}>Blatt</th>
          <th>Titel</th>
          <th style={{ width: 180 }}>Liste</th>
          <th style={{ width: 120 }}>
            Zeilen
            <button type="button" className="sg-btn lt-th-btn" disabled={busy} title="Zeilen aller Listenblätter dem Schema folgen lassen" onClick={rebuild}>Aufbauen</button>
          </th>
        </tr>
      </thead>
      <tbody>
        {ov.sheets.map((s) => {
          const rows = s.lists.reduce((a, l) => a + l.rows, 0);
          const filled = s.lists.reduce((a, l) => a + l.filled, 0);
          return (
            <tr key={s.page} className="lt-link" onClick={() => view.sheet?.scrollToPage(s.page)}>
              <td className="mono">{s.page}</td>
              <td>{s.title}</td>
              <td>{s.kind_title}</td>
              <td className="mono">{s.how === "objekt" ? `${filled}/${rows}` : "Tabelle"}</td>
            </tr>
          );
        })}
        {ov.sheets.length === 0 && (
          <tr>
            <td colSpan={4} className="sg-muted">Keine Listenblätter</td>
          </tr>
        )}
      </tbody>
    </table>
  );
}
