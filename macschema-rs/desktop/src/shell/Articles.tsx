// Reiter „Artikel“ (Plan docs/symbolbibliothek-plan.md, S6): der Artikelstamm der Firma als eine Tabelle. Der Katalog
// ist der Stamm (Aggregate und Elektroartikel), die Artikeldaten von EWF stehen mit ihrer Herkunft daneben und werden
// beim ersten Ändern in den Katalog übernommen. Doppelklick ändert eine Zelle; Einlesen (Excel, CSV, BMEcat) geht über
// denselben Assistenten wie im Katalog, Ausgeben als CSV, Excel oder BMEcat.

import { CaretDown, CaretUp } from "@phosphor-icons/react";
import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useState } from "react";
import { execKernel } from "../commands/registry";
import { art, type ArtDeleteRow, type ArtField, type ArticleItem, type ArticleTable, type ArtOrigin } from "../ipc_cabinet";
import { store, useUi } from "../state";
import { CellInput } from "./Lists";
import { ImportWizard } from "./panels/CatalogPanels";
import "./lists.css";

const coll = new Intl.Collator("de-CH", { numeric: true, sensitivity: "base" });
const money = (n: number | null) => (n === null ? "" : n.toFixed(2));
const STATUS: Record<ArticleItem["status"], string> = { draft: "Entwurf", released: "freigegeben", deprecated: "abgekündigt" };
const ORIGIN: Record<ArtOrigin, string> = { katalog: "Katalog", artikeldaten: "Artikeldaten" };
/** so viele Zeilen zeigt die Tabelle; mehr findet die Suche */
const SHOWN = 500;

type Col = { key: ArtField | "origin" | "aggregate"; label: string; text: (a: ArticleItem) => string; mono?: boolean };
const COLS: Col[] = [
  { key: "maker", label: "Hersteller", text: (a) => a.maker },
  { key: "typ", label: "Typ", text: (a) => a.typ, mono: true },
  { key: "article_no", label: "Artikelnr.", text: (a) => a.article_no, mono: true },
  { key: "name", label: "Bezeichnung", text: (a) => a.name },
  { key: "group", label: "Artikelgruppe", text: (a) => a.group, mono: true },
  { key: "price", label: "Preis", text: (a) => money(a.price), mono: true },
  { key: "price_date", label: "Stand", text: (a) => a.price_date, mono: true },
  { key: "supplier", label: "Lieferant", text: (a) => a.supplier },
  { key: "etim", label: "ETIM", text: (a) => a.etim, mono: true },
  { key: "note", label: "Bemerkung", text: (a) => a.note },
  { key: "aggregate", label: "Aggregat", text: (a) => a.aggregate },
  { key: "status", label: "Status", text: (a) => STATUS[a.status] },
  { key: "origin", label: "Herkunft", text: (a) => ORIGIN[a.origin] },
];
const editable = (c: Col): c is Col & { key: ArtField } => c.key !== "origin" && c.key !== "aggregate";

let lastFilter: ArtOrigin | "" = "";

export function ArticlesTab() {
  const [table, setTable] = useState<ArticleTable | null>(null);
  const [filter, setFilter] = useState<ArtOrigin | "">(lastFilter);
  const [q, setQ] = useState("");
  const [sort, setSort] = useState<{ col: number; up: boolean } | null>(null);
  const [sel, setSel] = useState<number | null>(null);
  const [edit, setEdit] = useState<{ row: number; col: number; value: string } | null>(null);
  const [adding, setAdding] = useState<{ maker: string; typ: string } | null>(null);
  const [importing, setImporting] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const [tick, setTick] = useState(0);
  const project = useUi((s) => s.pages.length > 0);

  useEffect(() => {
    let alive = true;
    art
      .table()
      .then((t) => {
        if (!alive) return;
        setTable(t);
        setErr(t.error ?? "");
        if (t.migrated) store.set({ message: t.migrated });
      })
      .catch((e) => alive && setErr(String(e)));
    return () => {
      alive = false;
    };
  }, [tick]);
  useEffect(() => {
    lastFilter = filter;
  }, [filter]);

  const items = table?.items ?? [];
  const shown = useMemo(() => {
    const words = q.toLowerCase().split(/\s+/).filter(Boolean);
    let idx = items.map((_, i) => i).filter((i) => !filter || items[i].origin === filter);
    if (words.length) idx = idx.filter((i) => words.every((w) => COLS.some((c) => c.text(items[i]).toLowerCase().includes(w))));
    if (sort) idx.sort((a, b) => (sort.up ? 1 : -1) * coll.compare(COLS[sort.col].text(items[a]), COLS[sort.col].text(items[b])));
    return idx;
  }, [items, filter, q, sort]);

  const act = async (f: () => Promise<void>) => {
    setBusy(true);
    setErr("");
    try {
      await f();
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  const put = (row: number, it: ArticleItem) => setTable((t) => (t ? { ...t, items: t.items.map((x, i) => (i === row ? it : x)) } : t));

  const startEdit = (row: number, col: number) => {
    const c = COLS[col];
    if (!editable(c) || table?.read_only) return;
    const a = items[row];
    setSel(row);
    setEdit({ row, col, value: c.key === "price" ? money(a.price) : c.key === "status" ? STATUS[a.status] : c.text(a) });
  };

  const commit = (value?: string) => {
    if (!edit) return;
    const c = COLS[edit.col];
    const a = items[edit.row];
    const v = value ?? edit.value;
    setEdit(null);
    if (!editable(c) || v === (c.key === "price" ? money(a.price) : c.key === "status" ? STATUS[a.status] : c.text(a))) return;
    const row = edit.row;
    void act(async () => put(row, await art.set(a.origin, a.id, a.version, c.key as ArtField, v)));
  };

  const add = () =>
    adding &&
    act(async () => {
      const it = await art.add(adding.maker, adding.typ);
      setAdding(null);
      setTable((t) => (t ? { ...t, items: [it, ...t.items] } : t));
      setFilter("");
      setQ("");
      setSort(null);
      setSel(0);
    });

  const fromProject = () =>
    act(async () => {
      const n = await art.takeProject();
      store.set({ message: n ? `${n} Typen des Projekts als Artikel übernommen.` : "Alle Typen des Projekts stehen schon im Artikelstamm." });
      setTick((x) => x + 1);
    });

  const exportIt = async () => {
    const path = await save({
      title: "Artikel ausgeben",
      defaultPath: "Artikel.xlsx",
      filters: [
        { name: "Excel", extensions: ["xlsx"] },
        { name: "CSV (Excel)", extensions: ["csv"] },
        { name: "BMEcat", extensions: ["xml"] },
      ],
    });
    if (!path) return;
    // mit Filter oder Suche: nur die gezeigten Artikel des Katalogs
    const ids = filter || q.trim() ? shown.filter((i) => items[i].origin === "katalog").map((i) => items[i].id) : [];
    if ((filter || q.trim()) && !ids.length) {
      setErr("Keine Artikel des Katalogs in der Auswahl.");
      return;
    }
    await act(async () => {
      const n = await art.export(path, ids);
      store.set({ message: `${n} Artikel → ${path}` });
    });
  };

  // Löschen in zwei Klicks: der erste prüft (im Projekt verwendet: abkündigen statt löschen), der zweite löscht
  const [del, setDel] = useState<ArtDeleteRow | null>(null);
  useEffect(() => setDel(null), [sel, tick]);
  const selItem = sel !== null ? items[sel] : null;
  const remove = () =>
    selItem &&
    act(async () => {
      if (!del) {
        const [row] = await art.deleteCheck([selItem.id]);
        setDel(row);
        return;
      }
      const r = await art.remove([del.id]);
      store.set({ message: r.message });
      setSel(null);
      setTick((x) => x + 1);
    });

  const count = (o: ArtOrigin | "") => items.filter((a) => !o || a.origin === o).length;

  return (
    <div className="ls lt">
      <div className="ls-bar">
        <div className="lt-kinds" role="tablist" aria-label="Herkunft">
          {(["", "katalog", "artikeldaten"] as const).map((o) => (
            <button key={o} type="button" role="tab" aria-selected={filter === o} className={`lt-kind${filter === o ? " is-on" : ""}`} onClick={() => setFilter(o)}>
              {o ? ORIGIN[o] : "Alle"} <span className="lt-cap">{count(o)}</span>
            </button>
          ))}
        </div>
        <span className="ls-sep" />
        {adding ? (
          <>
            <input className="sg-input at-new" autoFocus value={adding.maker} placeholder="Hersteller" aria-label="Hersteller" onChange={(e) => setAdding({ ...adding, maker: e.target.value })} onKeyDown={(e) => e.key === "Escape" && setAdding(null)} />
            <input
              className="sg-input sg-mono at-new"
              value={adding.typ}
              placeholder="Typ"
              aria-label="Typ"
              onChange={(e) => setAdding({ ...adding, typ: e.target.value })}
              onKeyDown={(e) => (e.key === "Enter" ? void add() : e.key === "Escape" && setAdding(null))}
            />
            <button type="button" className="sg-btn" disabled={busy || !adding.typ.trim()} onClick={() => void add()}>Anlegen</button>
            <button type="button" className="sg-btn" onClick={() => setAdding(null)}>Abbrechen</button>
          </>
        ) : (
          <>
            <button type="button" className="sg-btn" disabled={busy || table?.read_only} onClick={() => setAdding({ maker: "", typ: "" })}>Neu</button>
            <button type="button" className="sg-btn" disabled={busy || !project || table?.read_only} title="Typen der Schemas, die der Artikelstamm noch nicht kennt, als Artikel übernehmen" onClick={() => void fromProject()}>Aus Projekt</button>
            <button type="button" className="sg-btn" disabled={busy || table?.read_only} title="Preisliste oder Herstellerdaten: Excel, CSV, BMEcat" onClick={() => setImporting(true)}>Einlesen …</button>
            <button type="button" className="sg-btn" disabled={busy || !count("katalog")} title="Excel, CSV oder BMEcat" onClick={() => void exportIt()}>Ausgeben …</button>
            <span className="ls-sep" />
            <button
              type="button"
              className="sg-btn"
              disabled={busy || sel === null || !project}
              title="Gerät setzen: das Symbol des Artikels (oder seiner Artikelgruppe) hängt am Zeiger, das Gerät bekommt Typ und Anschlussnamen"
              onClick={() => sel !== null && void execKernel("tool.place.article", items[sel].typ)}
            >
              Setzen
            </button>
            <button
              type="button"
              className="sg-btn"
              style={del ? { color: "var(--danger)" } : undefined}
              disabled={busy || !selItem || selItem.origin !== "katalog" || table?.read_only}
              title={selItem?.origin === "artikeldaten" ? "Artikeldaten des Herstellers lassen sich nicht löschen" : "Artikel aus dem Katalog löschen; im Projekt verwendete werden abgekündigt"}
              onClick={() => void remove()}
            >
              {!del ? "Löschen" : del.action === "abkuendigen" ? "Abkündigen" : "Wirklich löschen"}
            </button>
          </>
        )}
        <span className="ls-err" title={err}>
          {err || (del ? (del.action === "abkuendigen" ? `${del.typ}: im Projekt ${del.used}× verwendet, wird abgekündigt` : `${del.maker} ${del.typ} endgültig löschen?`) : table?.read_only ? "Katalog nicht erreichbar: lokale Kopie, nur lesen" : "")}
        </span>
        <input className="sg-input ls-search" value={q} placeholder="Suchen" aria-label="Artikel suchen" onChange={(e) => setQ(e.target.value)} />
      </div>
      <div className="ls-body">
        {!table ? (
          <div className="sg-muted lt-empty">{err ? "–" : "…"}</div>
        ) : (
          <table className="sg-table ls-table lt-table" aria-label="Artikel">
            <thead>
              <tr>
                {COLS.map((c, i) => (
                  <th key={c.key} className={editable(c) ? "is-edit" : undefined} onClick={() => setSort((s) => (s?.col === i ? (s.up ? { col: i, up: false } : null) : { col: i, up: true }))} aria-sort={sort?.col === i ? (sort.up ? "ascending" : "descending") : undefined}>
                    {c.label}
                    {sort?.col === i && (sort.up ? <CaretUp size={10} weight="bold" /> : <CaretDown size={10} weight="bold" />)}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {shown.slice(0, SHOWN).map((i) => {
                const a = items[i];
                return (
                  <tr key={`${a.origin}:${a.id}`} className={`${sel === i ? "is-selected" : ""}${a.status === "deprecated" ? " at-old" : ""}`} aria-selected={sel === i} onClick={() => setSel(i)}>
                    {COLS.map((c, k) =>
                      edit && edit.row === i && edit.col === k ? (
                        <td key={c.key} className="lt-editing">
                          {c.key === "status" ? (
                            <select className="sg-input lt-cell" autoFocus value={edit.value} aria-label="Status" onChange={(e) => commit(e.target.value)} onBlur={() => setEdit(null)} onKeyDown={(e) => e.key === "Escape" && setEdit(null)}>
                              {Object.values(STATUS).map((s) => <option key={s} value={s}>{s}</option>)}
                            </select>
                          ) : (
                            <CellInput value={edit.value} onChange={(value) => setEdit({ ...edit, value })} onCommit={() => commit()} onCancel={() => setEdit(null)} />
                          )}
                        </td>
                      ) : (
                        <td key={c.key} className={`${editable(c) && !table.read_only ? "is-edit" : ""}${c.mono ? " mono" : ""}${c.key === "origin" && a.origin === "artikeldaten" ? " sg-muted" : ""}`} title={c.text(a)} onDoubleClick={() => startEdit(i, k)}>
                          {c.text(a)}
                        </td>
                      ),
                    )}
                  </tr>
                );
              })}
              {shown.length === 0 && (
                <tr>
                  <td colSpan={COLS.length} className="sg-muted">{items.length ? "Nichts gefunden" : "Noch keine Artikel. Eine Preisliste einlesen oder die Typen des Projekts übernehmen."}</td>
                </tr>
              )}
              {shown.length > SHOWN && (
                <tr>
                  <td colSpan={COLS.length} className="sg-muted">{`… und ${shown.length - SHOWN} weitere: die Suche grenzt ein`}</td>
                </tr>
              )}
            </tbody>
          </table>
        )}
      </div>
      {importing && (
        <ImportWizard
          onBack={(m) => {
            setImporting(false);
            if (m) {
              store.set({ message: m });
              setTick((x) => x + 1);
            }
          }}
        />
      )}
    </div>
  );
}
