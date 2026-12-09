// Fenster „Katalog pflegen“ (cat.edit) und „Symbol-Editor“ (sym.edit). Die Fachlogik liegt im Kern
// (`kxcore::catalog_edit`, `kxcore::symbol_edit`); hier stehen nur Eingaben und Anzeige. Beide Fenster behalten ihre
// Grösse in allen Ansichten (Liste, Bearbeiten, Import), damit nichts springt.

import { Database, PencilRuler } from "@phosphor-icons/react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  cat, emptyImport, emptyProduct, productInput, STATUS_LABEL, sym,
  type CatList, type CatType, type ImportPreview, type ImportRequest, type Pin, type ProductInput, type Status,
  type SymFinding, type SymKind, type SymOverview, type SymRow, type SymSaved,
} from "./ipc";
import { execKernel } from "../commands/registry";
import { Row } from "../project/PageDialogs";
import { ICONS } from "../shell/icons";
import { closePanel, openPanel } from "../shell/panels/index";
import { SymbolCanvas, useSymbolDoc } from "../symbols/SymbolCanvas";
import { symbolsIpc, type FachInfo, type SymPlace } from "../symbols/ipc";
import { Btn, Note, Section, useAction, Win } from "../project/projectUi";

Object.assign(ICONS, { "cat.edit": Database, "sym.edit": PencilRuler });

const SIGNALS = ["0–10 V", "4–20 mA", "Pt1000", "Ni1000", "NTC", "Kontakt", "Bus", "230 V"];
const STATUSES: Status[] = ["draft", "released", "deprecated"];
const W = 900;
const H = 420;
/** Symbol-Editor: grösser, damit die Zeichenfläche Platz hat (bleibt in allen Reitern gleich) */
const SW = 960;
const SH = 500;

/** Zahl aus einem Eingabefeld (Komma oder Punkt); leer oder unlesbar = null. */
const toNum = (s: string): number | null => {
  const t = s.trim().replace(",", ".");
  if (!t) return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : null;
};
const numText = (n: number | null | undefined) => (n === null || n === undefined ? "" : String(n).replace(".", ","));
const money = (n: number | null) => (n === null ? "" : n.toLocaleString("de-CH", { minimumFractionDigits: 2, maximumFractionDigits: 2 }));
const base = (p: string) => p.split(/[\\/]/).pop() ?? p;

const cell = { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" } as const;

/** Kopfzeile mit Suche und Auswahl, bleibt beim Scrollen oben. */
const Toolbar = ({ children }: { children: ReactNode }) => (
  <div style={{ display: "flex", gap: 8, alignItems: "center", padding: "8px var(--form-pad)", position: "sticky", top: 0, background: "var(--surface-raised)", zIndex: 1, borderBottom: "1px solid var(--line)" }}>{children}</div>
);

const Seg = <T extends string>({ value, items, onChange }: { value: T; items: [T, string][]; onChange: (v: T) => void }) => (
  <div className="sg-seg" role="tablist">
    {items.map(([k, l]) => (
      <button key={k} type="button" role="tab" aria-selected={value === k} className={`sg-btn ${value === k ? "sg-btn--primary" : "sg-btn--secondary"}`} onClick={() => onChange(k)}>{l}</button>
    ))}
  </div>
);

const Check = ({ label, value, onChange, title }: { label: string; value: boolean; onChange: (v: boolean) => void; title?: string }) => (
  <label className="sg-cb" title={title}><input type="checkbox" checked={value} onChange={(e) => onChange(e.target.checked)} />{label}</label>
);

// ================================================================== Katalog pflegen

type Mode = "list" | "edit" | "import";

export function CatalogEditPanel() {
  const [mode, setMode] = useState<Mode>("list");
  const [data, setData] = useState<CatList | null>(null);
  const [q, setQ] = useState("");
  const [typeId, setTypeId] = useState("");
  const [old, setOld] = useState(false);
  const [tab, setTab] = useState<"produkte" | "typen">("produkte");
  const [edit, setEdit] = useState<ProductInput | null>(null);
  const [note, setNote] = useState("");
  const { err, setErr, run } = useAction();

  const load = () => cat.list(q, typeId || null, old).then(setData).catch((e) => setErr(String(e)));
  useEffect(() => {
    const t = setTimeout(() => void load(), 120);
    return () => clearTimeout(t);
  }, [q, typeId, old]);

  const back = (message = "") => {
    setMode("list");
    setEdit(null);
    setNote(message);
    void load();
  };
  const firstType = (data?.types ?? []).find((t) => t.status !== "deprecated")?.id ?? data?.types[0]?.id ?? "";
  const newProduct = () => {
    setErr("");
    setEdit(emptyProduct(typeId || firstType));
    setMode("edit");
  };
  const exportCsv = () =>
    run(async () => {
      const f = await save({ title: "Katalog als CSV speichern", defaultPath: "Katalog.csv", filters: [{ name: "CSV (Excel)", extensions: ["csv"] }] });
      if (!f) return;
      const n = await cat.export(f, q, typeId || null, old);
      setNote(`${n} Produkte nach ${f} geschrieben.`);
    });
  const setTypeStatus = (t: CatType, status: Status) =>
    run(async () => {
      await cat.status("typ", t.id, status);
      setNote(`${t.code} ${t.name}: ${STATUS_LABEL[status]}.`);
      await load();
    });

  if (mode === "edit" && edit) return <ProductForm data={data} initial={edit} onBack={back} />;
  if (mode === "import") return <ImportWizard onBack={back} />;

  const products = data?.products ?? [];
  return (
    <Win
      title="Katalog pflegen"
      width={W}
      height={H}
      hint={note || undefined}
      error={err || (data && data.problems.length ? `${data.problems.length} Datei(en) nicht lesbar: ${data.problems.slice(0, 3).join("; ")}` : "")}
      onClose={closePanel}
      footer={
        <>
          <span className="sg-muted sg-mono" style={{ marginRight: "auto", ...cell, minWidth: 0, flex: 1 }} title={data?.dir}>{data?.dir}</span>
          <Btn onClick={() => void exportCsv()} disabled={tab !== "produkte" || products.length === 0} title="Die angezeigten Produkte als CSV für Excel speichern">Exportieren …</Btn>
          <Btn onClick={() => { setErr(""); setMode("import"); }} title="Produktliste (Excel, CSV) oder Herstellerdaten (BMEcat) einlesen">Einlesen …</Btn>
          <Btn primary onClick={newProduct} disabled={!data || data.types.length === 0} title={data && data.types.length === 0 ? "Zuerst den Startkatalog anlegen (Fenster Katalog)" : undefined}>Neues Produkt</Btn>
          <Btn onClick={closePanel}>Schliessen</Btn>
        </>
      }
    >
      <Toolbar>
        <input className="sg-input" style={{ flex: 1 }} autoFocus value={q} placeholder="Suchen: Wörter in beliebiger Reihenfolge" aria-label="Suche im Katalog" onChange={(e) => setQ(e.target.value)} />
        <select className="sg-input" style={{ width: 200, flex: "none" }} value={typeId} aria-label="Aggregattyp" onChange={(e) => setTypeId(e.target.value)}>
          <option value="">Alle Aggregattypen</option>
          {(data?.types ?? []).map((t) => <option key={t.id} value={t.id}>{t.code} {t.name}</option>)}
        </select>
        <Check label="Abgekündigte" value={old} onChange={setOld} />
        <Seg value={tab} onChange={setTab} items={[["produkte", `Produkte ${products.length}`], ["typen", `Typen ${data?.types.length ?? 0}`]]} />
      </Toolbar>
      {data && data.types.length === 0 && data.total_products === 0 && (
        <Note>{data.exists ? "Der Katalog ist leer." : "Es gibt noch keinen Katalog."}</Note>
      )}
      {tab === "produkte" ? (
        <table className="sg-table" style={{ tableLayout: "fixed" }}>
          <colgroup><col style={{ width: 140 }} /><col style={{ width: 190 }} /><col style={{ width: 150 }} /><col style={{ width: 120 }} /><col style={{ width: 90 }} /><col style={{ width: 100 }} /><col style={{ width: 50 }} /></colgroup>
          <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Hersteller</th><th>Typ</th><th>Aggregat</th><th>Artikel-Nr.</th><th style={{ textAlign: "right" }}>Preis</th><th>Status</th><th>Stand</th></tr></thead>
          <tbody>
            {products.map((p) => (
              <tr key={p.id} style={{ cursor: "pointer" }} onClick={() => { setErr(""); setEdit(productInput(p)); setMode("edit"); }}>
                <td style={{ paddingLeft: "var(--form-pad)", ...cell }}>{p.maker}</td>
                <td style={cell}>{p.typ}</td>
                <td className="sg-muted" style={cell}>{p.type_label}</td>
                <td className="mono sg-muted" style={cell}>{p.article_no}</td>
                <td className="mono" style={{ textAlign: "right" }}>{money(p.price)}</td>
                <td className="sg-muted">{STATUS_LABEL[p.status]}</td>
                <td className="mono sg-muted">{p.version}</td>
              </tr>
            ))}
            {data && products.length === 0 && <tr><td colSpan={7} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>{data.total_products === 0 ? "Noch keine Produkte. „Neues Produkt“ oder „Einlesen …“." : "Nichts gefunden."}</td></tr>}
          </tbody>
        </table>
      ) : (
        <table className="sg-table" style={{ tableLayout: "fixed" }}>
          <colgroup><col style={{ width: 60 }} /><col /><col style={{ width: 90 }} /><col style={{ width: 150 }} /><col style={{ width: 50 }} /></colgroup>
          <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Code</th><th>Name</th><th style={{ textAlign: "right" }}>Produkte</th><th>Status</th><th>Stand</th></tr></thead>
          <tbody>
            {(data?.types ?? []).map((t) => (
              <tr key={t.id}>
                <td className="mono" style={{ paddingLeft: "var(--form-pad)" }}>{t.code}</td>
                <td style={cell} title={t.id}>{t.name}</td>
                <td className="mono sg-muted" style={{ textAlign: "right" }}>{t.products}</td>
                <td><select className="sg-input" value={t.status} aria-label={`Status ${t.code} ${t.name}`} onChange={(e) => void setTypeStatus(t, e.target.value as Status)}>{STATUSES.map((s) => <option key={s} value={s}>{STATUS_LABEL[s]}</option>)}</select></td>
                <td className="mono sg-muted">{t.version}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Win>
  );
}

// ------------------------------------------------------------------ Produkt bearbeiten

function ProductForm({ data, initial, onBack }: { data: CatList | null; initial: ProductInput; onBack: (message?: string) => void }) {
  const [f, setF] = useState<ProductInput>(initial);
  const [price, setPrice] = useState(numText(initial.price));
  const [va, setVa] = useState(numText(initial.va));
  const [confirm, setConfirm] = useState(false);
  const { err, busy, run } = useAction();
  const isNew = !initial.id;
  const type = data?.types.find((t) => t.id === f.aggregate_type);
  const set = (patch: Partial<ProductInput>) => setF({ ...f, ...patch });
  const input = (): ProductInput => ({ ...f, price: toNum(price), va: toNum(va), status: f.status ?? (isNew ? "draft" : null) });
  const badNum = (price.trim() && toNum(price) === null) || (va.trim() && toNum(va) === null);
  const problem = !f.typ.trim() ? "Typ angeben." : badNum ? "Preis und Leistung als Zahl eingeben." : "";

  const go = () =>
    run(async () => {
      const r = await cat.save(input());
      onBack(`Produkt ${f.maker} ${f.typ} ${r.created ? "angelegt" : "gespeichert"} (Stand ${r.version}).${r.warnings.length ? ` Hinweis: ${r.warnings.join("; ")}` : ""}`);
    });
  const remove = (hard: boolean) =>
    run(async () => {
      const m = await cat.remove(initial.id, hard);
      onBack(m);
    });
  const dataSet = (key: string, v: string) => set({ data: { ...f.data, [key]: v } });

  return (
    <Win
      title={isNew ? "Neues Produkt" : `${initial.maker} ${initial.typ}`}
      width={W}
      height={H}
      hint={isNew ? "Die Kennung entsteht aus Hersteller und Typ. Ein neues Produkt ist zuerst ein Entwurf." : `Kennung ${initial.id}, Stand ${initial.version}. Jede Änderung steht im Änderungsprotokoll des Katalogs.`}
      error={err || problem}
      onClose={() => onBack()}
      footer={
        <>
          {!isNew && f.status !== "deprecated" && (
            <Btn danger={confirm} disabled={busy} onClick={() => (confirm ? void remove(false) : setConfirm(true))} title="Das Produkt bleibt für alte Projekte erhalten, wird aber nicht mehr angeboten">{confirm ? "Wirklich abkündigen?" : "Abkündigen"}</Btn>
          )}
          {!isNew && initial.status === "draft" && <Btn danger disabled={busy} onClick={() => void remove(true)} title="Nur ein Entwurf lässt sich endgültig löschen">Endgültig löschen</Btn>}
          <span style={{ marginRight: "auto" }} />
          <Btn onClick={() => onBack()}>Abbrechen</Btn>
          <Btn primary disabled={busy || !!problem} onClick={() => void go()}>Speichern</Btn>
        </>
      }
    >
      <Section>Artikel</Section>
      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr" }}>
        <Row label="Hersteller"><input className="sg-input" autoFocus value={f.maker} aria-label="Hersteller" onChange={(e) => set({ maker: e.target.value })} /></Row>
        <Row label="Typ"><input className="sg-input" value={f.typ} aria-label="Typ" onChange={(e) => set({ typ: e.target.value })} /></Row>
        <Row label="Aggregattyp">
          <select className="sg-input" value={f.aggregate_type} aria-label="Aggregattyp" onChange={(e) => set({ aggregate_type: e.target.value, data: {} })}>
            <option value="">ohne (Elektroartikel)</option>
            {!type && f.aggregate_type && <option value={f.aggregate_type}>{f.aggregate_type}</option>}
            {(data?.types ?? []).map((t) => <option key={t.id} value={t.id}>{t.code} {t.name}</option>)}
          </select>
        </Row>
        <Row label="Status">
          <select className="sg-input" value={f.status ?? "draft"} aria-label="Status" onChange={(e) => set({ status: e.target.value as Status })}>
            {STATUSES.map((s) => <option key={s} value={s}>{STATUS_LABEL[s]}</option>)}
          </select>
        </Row>
        <Row label="Artikel-Nr."><input className="sg-input sg-mono" value={f.article_no} aria-label="Artikelnummer" onChange={(e) => set({ article_no: e.target.value })} /></Row>
        <Row label="Lieferant"><input className="sg-input" value={f.supplier} aria-label="Lieferant" onChange={(e) => set({ supplier: e.target.value })} /></Row>
        <Row label="Preis"><input className="sg-input sg-mono" value={price} inputMode="decimal" aria-label="Preis" onChange={(e) => setPrice(e.target.value)} /></Row>
        <Row label="ETIM-Klasse"><input className="sg-input sg-mono" value={f.etim} placeholder="EC000000" aria-label="ETIM-Klasse" onChange={(e) => set({ etim: e.target.value })} /></Row>
      </div>
      <Row label="Datenblatt"><input className="sg-input" value={f.datasheet} placeholder="Link oder Pfad" aria-label="Datenblatt" onChange={(e) => set({ datasheet: e.target.value })} /></Row>

      {type && type.params.length > 0 && (
        <>
          <Section>Technische Daten ({type.name})</Section>
          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr" }}>
            {type.params.map((p) => (
              <Row key={p.key} label={p.unit ? `${p.label} (${p.unit})` : p.label}>
                {p.choices && p.choices.length > 0 ? (
                  <select className="sg-input" value={f.data[p.key] ?? ""} aria-label={p.label} onChange={(e) => dataSet(p.key, e.target.value)}>
                    <option value="">–</option>
                    {p.choices.map((c) => <option key={c} value={c}>{c}</option>)}
                  </select>
                ) : (
                  <input className="sg-input sg-mono" value={f.data[p.key] ?? ""} aria-label={p.label} onChange={(e) => dataSet(p.key, e.target.value)} />
                )}
              </Row>
            ))}
          </div>
        </>
      )}

      <Section>Anschlussbild</Section>
      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr" }}>
        <Row label="Signal">
          <input className="sg-input" list="cat-signals" value={f.signal} aria-label="Signal" onChange={(e) => set({ signal: e.target.value })} />
          <datalist id="cat-signals">{SIGNALS.map((s) => <option key={s} value={s} />)}</datalist>
        </Row>
        <Row label="Speisung"><input className="sg-input" value={f.supply} placeholder="24 V AC/DC" aria-label="Speisung" onChange={(e) => set({ supply: e.target.value })} /></Row>
        <Row label="Leistung VA"><input className="sg-input sg-mono" value={va} inputMode="decimal" aria-label="Leistung in VA" onChange={(e) => setVa(e.target.value)} /></Row>
        <Row label="Messbereich"><input className="sg-input" value={f.range} placeholder="-50…150 °C" aria-label="Messbereich" onChange={(e) => set({ range: e.target.value })} /></Row>
        <Row label="Symbol"><input className="sg-input sg-mono" value={f.symbol} placeholder="ETR016" aria-label="Schaltplan-Symbol" onChange={(e) => set({ symbol: e.target.value })} /></Row>
        <Row label="Klemmen"><input className="sg-input sg-mono" value={f.terminals} placeholder="1:+24 V, 2:GND, 3:Signal" aria-label="Klemmen" onChange={(e) => set({ terminals: e.target.value })} /></Row>
      </div>
    </Win>
  );
}

// ------------------------------------------------------------------ Import

const FILE_FILTERS = [
  { name: "Produktliste oder Herstellerdaten", extensions: ["xlsx", "xlsm", "csv", "txt", "tsv", "xml", "bmecat"] },
  { name: "Alle Dateien", extensions: ["*"] },
];

/** Einlesen in den Artikelstamm (Katalog): Excel, CSV, BMEcat. Spalten nach Titel oder gemerkter Zuordnung, Vorschau mit
 *  Häkchen je Zeile, Preise mit dem Datum der Preisliste. Auch aus dem Reiter „Artikel“. */
export function ImportWizard({ onBack }: { onBack: (message?: string) => void }) {
  const [req, setReq] = useState<ImportRequest | null>(null);
  const [prev, setPrev] = useState<ImportPreview | null>(null);
  const [tab, setTab] = useState<"spalten" | "vorschau">("spalten");
  const { err, setErr, busy, run } = useAction();

  const pick = async () => {
    const f = await open({ multiple: false, title: "Produktliste oder BMEcat-Datei wählen", filters: FILE_FILTERS });
    if (!f || Array.isArray(f)) return false;
    setErr("");
    setPrev(null);
    setReq(emptyImport(f));
    return true;
  };
  // beim Öffnen gleich die Datei wählen; ohne Wahl zurück zur Liste
  useEffect(() => {
    void pick().then((ok) => !ok && onBack());
  }, []);
  useEffect(() => {
    if (!req) return;
    let live = true;
    cat.importPreview(req).then((p) => live && (setErr(""), setPrev(p))).catch((e) => live && (setPrev(null), setErr(String(e))));
    return () => {
      live = false;
    };
  }, [req]);

  const bme = prev?.kind === "bmecat";
  const typeId = req?.type_id ?? "";
  const off = new Set(req?.skip_rows ?? []);
  const toggle = (row: number) => req && setReq({ ...req, skip_rows: off.has(row) ? req.skip_rows.filter((r) => r !== row) : [...req.skip_rows, row] });
  const columns = useMemo(() => Object.fromEntries((prev?.columns ?? []).map((c, i) => [i, c])) as Record<number, string>, [prev]);
  const setMeaning = (i: number, key: string) => req && setReq({ ...req, columns: { ...columns, [i]: key } });
  const total = prev ? prev.rows.filter((r) => (r.outcome === "neu" || r.outcome === "geändert") && !off.has(r.row)).length + prev.rows_more : 0;
  const apply = () =>
    run(async () => {
      if (!req) return;
      const d = await cat.importApply({ ...req, type_id: typeId });
      onBack(d.message + (d.failed.length ? ` Nicht gespeichert: ${d.failed.slice(0, 2).map((x) => `${x[0]} (${x[1]})`).join("; ")}` : ""));
    });
  const codes = [...new Set((prev?.types ?? []).map((t) => t.code))];

  return (
    <Win
      title="Einlesen in den Katalog"
      width={W}
      height={H}
      hint={prev ? `${prev.file}: ${prev.counts.new} neu, ${prev.counts.changed} geändert, ${prev.counts.unchanged} unverändert, ${prev.counts.skipped} übersprungen${prev.remembered ? ", Spalten wie beim letzten Mal" : ""}. Leere Zellen löschen nie etwas.` : "Datei wird gelesen …"}
      error={err}
      onClose={() => onBack()}
      footer={
        <>
          <Btn onClick={() => void pick()}>Andere Datei …</Btn>
          <span style={{ marginRight: "auto" }} />
          <Btn onClick={() => onBack()}>Abbrechen</Btn>
          <Btn primary disabled={busy || !prev || total === 0} onClick={() => void apply()}>{total > 0 ? `${total} Artikel einlesen` : "Einlesen"}</Btn>
        </>
      }
    >
      <Toolbar>
        {prev && !bme && prev.sheets.length > 1 && (
          <select className="sg-input" style={{ width: 180, flex: "none" }} value={prev.sheet} aria-label="Tabellenblatt" onChange={(e) => req && setReq({ ...req, sheet: Number(e.target.value), header: null, columns: null })}>
            {prev.sheets.map((s, i) => <option key={i} value={i}>{s}</option>)}
          </select>
        )}
        {prev && !bme && (
          <>
            <label className="sg-muted" style={{ whiteSpace: "nowrap" }}>Kopfzeile</label>
            <input className="sg-input sg-mono" style={{ width: 56, flex: "none" }} value={prev.header + 1} inputMode="numeric" aria-label="Kopfzeile" onChange={(e) => { const n = parseInt(e.target.value, 10); if (req && n >= 1) setReq({ ...req, header: n - 1, columns: null }); }} />
            <label className="sg-muted" style={{ whiteSpace: "nowrap" }}>Aggregat</label>
            <select className="sg-input" style={{ width: 150, flex: "none" }} value={req?.default_code ?? ""} aria-label="Aggregat für Zeilen ohne eigenen Code" title="AKS-Code für Zeilen, die keinen eigenen haben; ohne: Elektroartikel" onChange={(e) => req && setReq({ ...req, default_code: e.target.value })}>
              <option value="">aus der Spalte, sonst ohne</option>
              {codes.map((c) => <option key={c} value={c}>{c}</option>)}
            </select>
          </>
        )}
        {prev && bme && (
          <>
            <label className="sg-muted" style={{ whiteSpace: "nowrap" }}>Aggregattyp</label>
            <select className="sg-input" style={{ width: 220, flex: "none" }} value={typeId} aria-label="Aggregattyp der neuen Produkte" onChange={(e) => req && setReq({ ...req, type_id: e.target.value })}>
              <option value="">ohne (Elektroartikel)</option>
              {prev.types.map((t) => <option key={t.id} value={t.id}>{t.code} {t.name}</option>)}
            </select>
            <Check label="freigeben" value={req?.release ?? false} onChange={(v) => req && setReq({ ...req, release: v })} title="Neue Produkte gleich freigeben (sonst Entwurf)" />
            <Check label="ETIM-Zuordnung" value={req?.apply_map ?? true} onChange={(v) => req && setReq({ ...req, apply_map: v })} title="Anschlussbild und Daten nach der ETIM-Zuordnung der Firma füllen" />
          </>
        )}
        {prev && (
          <>
            <label className="sg-muted" style={{ whiteSpace: "nowrap" }}>Preisstand</label>
            <input className="sg-input sg-mono" type="date" style={{ width: 130, flex: "none" }} value={req?.price_date || prev.price_date} aria-label="Datum der Preisliste" title="Neue Preise tragen dieses Datum" onChange={(e) => req && setReq({ ...req, price_date: e.target.value })} />
          </>
        )}
        <span style={{ marginLeft: "auto" }} />
        {prev && !bme && <Seg value={tab} onChange={setTab} items={[["spalten", "Spalten"], ["vorschau", `Vorschau ${prev.rows.length + prev.rows_more}`]]} />}
      </Toolbar>
      {prev && !bme && tab === "spalten" && (
        <table className="sg-table" style={{ tableLayout: "fixed" }}>
          <colgroup><col style={{ width: 40 }} /><col style={{ width: 200 }} /><col /><col style={{ width: 260 }} /></colgroup>
          <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Sp.</th><th>Spaltentitel</th><th>Beispiel</th><th>Bedeutung</th></tr></thead>
          <tbody>
            {prev.headers.map((h, i) => (
              <tr key={i}>
                <td className="mono sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>{columnLetter(i)}</td>
                <td style={cell} title={h}>{h || "–"}</td>
                <td className="sg-muted" style={cell}>{prev.sample.map((r) => r[i]).find((v) => v) ?? ""}</td>
                <td>
                  <select className="sg-input" value={prev.columns[i] ?? ""} aria-label={`Bedeutung von ${h || columnLetter(i)}`} onChange={(e) => setMeaning(i, e.target.value)}>
                    {prev.meanings.map((m) => <option key={m.key} value={m.key}>{m.label}</option>)}
                  </select>
                </td>
              </tr>
            ))}
            {prev.headers.length === 0 && <tr><td colSpan={4} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>Keine Spalten gefunden. Die Kopfzeile stimmt vielleicht nicht.</td></tr>}
          </tbody>
        </table>
      )}
      {prev && (bme || tab === "vorschau") && (
        <table className="sg-table" style={{ tableLayout: "fixed" }}>
          <colgroup><col style={{ width: 36 }} /><col style={{ width: 56 }} /><col style={{ width: 110 }} /><col style={{ width: 280 }} /><col /></colgroup>
          <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }} /><th>{bme ? "Nr." : "Zeile"}</th><th>Ergebnis</th><th>Artikel</th><th>Hinweis</th></tr></thead>
          <tbody>
            {prev.rows.map((r, i) => (
              <tr key={i}>
                <td style={{ paddingLeft: "var(--form-pad)" }}>
                  {(r.outcome === "neu" || r.outcome === "geändert") && <input type="checkbox" checked={!off.has(r.row)} aria-label={`Zeile ${r.row} übernehmen`} onChange={() => toggle(r.row)} />}
                </td>
                <td className="mono sg-muted">{r.row}</td>
                <td style={{ fontWeight: r.outcome === "neu" || r.outcome === "geändert" ? 600 : 400 }} className={r.outcome === "übersprungen" || r.outcome === "unverändert" ? "sg-muted" : undefined}>{r.outcome}</td>
                <td style={cell} title={r.title}>{r.title}</td>
                <td className="sg-muted" style={cell} title={r.detail}>{r.detail}</td>
              </tr>
            ))}
            {prev.rows_more > 0 && <tr><td colSpan={5} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>… und {prev.rows_more} weitere Zeilen</td></tr>}
          </tbody>
        </table>
      )}
      {!prev && !err && <Note>{req ? `${base(req.file)} wird gelesen …` : "Keine Datei gewählt."}</Note>}
    </Win>
  );
}

/** Spaltenbuchstaben wie in Excel: 0 → A, 26 → AA. */
function columnLetter(i: number): string {
  let s = "";
  for (let n = i + 1; n > 0; n = Math.floor((n - 1) / 26)) s = String.fromCharCode(65 + ((n - 1) % 26)) + s;
  return s;
}

// ================================================================== Symbol-Editor

/** Anschlüsse eines Symbols: Name und Lage zum Einfügepunkt. */
function PinEditor({ pins, onChange }: { pins: Pin[]; onChange: (p: Pin[]) => void }) {
  const set = (i: number, patch: Partial<Pin>) => onChange(pins.map((p, k) => (k === i ? { ...p, ...patch } : p)));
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
        <Btn onClick={() => onChange([...pins, { name: freePinName(pins), x: pins.length ? pins[pins.length - 1].x + 20 : 0, y: pins.length ? pins[pins.length - 1].y : 0 }])}>Anschluss hinzufügen</Btn>
      </div>
    </div>
  );
}

/** Gruppe der Firmenbibliothek: eine vorhandene oder eine neue (Code und Name). */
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

/** Zeile der Arten-Tabelle zu einer Objektart (`MGer_M` passt auf `MGer_*`). */
function kindRow(kinds: SymKind[], kind: string): SymKind | undefined {
  const k = kind.trim();
  return kinds.find((r) => r.kind === k) ?? kinds.find((r) => r.kind.endsWith("*") && k.startsWith(r.kind.slice(0, -1)) && k.length === r.kind.length);
}
const concrete = (r: SymKind, letter: string) => r.kind.replace("*", letter || r.letter);

/** Art nach der Arten-Tabelle; bei Arten mit Kennbuchstabe (Gerät M, B …) daneben der Buchstabe. */
function KindPick({ ov, value, auto, onChange }: { ov: SymOverview; value: string | null; auto?: boolean; onChange: (k: string | null) => void }) {
  const row = value === null ? undefined : kindRow(ov.kinds, value);
  const letter = row?.letter_free ? (value ?? "").slice(row.kind.length - 1) : "";
  return (
    <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
      <select
        className="sg-input"
        value={value === null ? AUTO : row ? row.key : value}
        aria-label="Art"
        onChange={(e) => {
          const r = ov.kinds.find((k) => k.key === e.target.value);
          onChange(e.target.value === AUTO ? null : r ? concrete(r, "") : e.target.value);
        }}
      >
        {auto && <option value={AUTO}>automatisch (Gerät, wenn Anschlüsse da sind)</option>}
        {!row && value !== null && <option value={value}>{value || "Grafik"}</option>}
        {ov.kinds.map((k) => <option key={k.key} value={k.key}>{k.label}</option>)}
      </select>
      {row?.letter_free && (
        <input className="sg-input sg-mono" style={{ width: 44, flex: "none" }} value={letter} maxLength={2} aria-label="Kennbuchstabe" title="Kennbuchstabe (IEC 81346: M Motor, B Fühler, K Schütz …)" onChange={(e) => onChange(concrete(row, e.target.value.toUpperCase().replace(/[^A-Z]/g, "")))} />
      )}
    </div>
  );
}

/** Artikelgruppe: frei, mit Vorschlägen aus Artikeldaten und Bibliotheken. */
function TypPick({ ov, value, onChange }: { ov: SymOverview; value: string; onChange: (t: string) => void }) {
  return (
    <>
      <input className="sg-input sg-mono" list="sym-article-groups" value={value} placeholder="keine" aria-label="Artikelgruppe" title="Artikelgruppe: setzt das Gerät nur Artikel dieser Gruppe" onChange={(e) => onChange(e.target.value)} />
      <datalist id="sym-article-groups">{ov.article_groups.map((g) => <option key={g} value={g} />)}</datalist>
    </>
  );
}

/** Ergebnis der Prüfung beim Speichern: Fehler rot, Hinweise grau. */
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

interface EditState {
  id: string;
  name: string;
  group: string;
  groupName: string;
  kind: string;
  typ: string;
  pins: Pin[];
}

/** Symbol auf der Zeichenfläche: `id` leer = neu (`template`: aus der Vorlage einer Art); `own`: liegt in der
 *  bearbeitbaren Bibliothek, `lib`: dorthin schreiben; `kind`, `typ`: Art und Artikelgruppe, wie sie gespeichert werden. */
interface DrawFor {
  id: string;
  name: string;
  own: boolean;
  lib: string;
  template: string;
  kind: string;
  typ: string;
  /** Stand beim Laden (geändert = mitschreiben) */
  kind0: string;
  typ0: string;
}

interface SaveState {
  name: string;
  group: string;
  groupName: string;
  kind: string | null;
  pins: Pin[];
  source: string;
  anchor: "oben" | "mitte";
  fields: boolean;
}

/** Wörter aus «Pumpe, Ventilator» */
const wordList = (t: string) => t.split(/[,;]/).map((w) => w.trim()).filter(Boolean);

/** Einordnung eines Symbols: Fachgruppe im Explorer und eigene Suchwörter (Begleitdatei `Symbole/einordnung.json` im
 * Firmenordner). Gilt für jedes Symbol, auch aus fremden Bibliotheken, deren Ordner unberührt bleibt. */
function PlaceEdit({ id }: { id: string }) {
  const [fach, setFach] = useState<FachInfo[]>([]);
  const [p, setP] = useState<SymPlace | null>(null);
  const [f, setF] = useState("");
  const [w, setW] = useState("");
  /** Familie von Hand (leer: aus dem Namen), allein (keine Familie), Name der Variante */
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
        setF(r.set ? r.fach : "");
        setW(r.words.join(", "));
        setAlone(r.familie === "-");
        setFa(r.familie === "-" ? "" : r.familie);
        setVa(r.variante);
      })
      .catch((e) => alive && setErr(String(e)));
    return () => {
      alive = false;
    };
  }, [id, n]);
  if (!p) return err ? <Note>{err}</Note> : null;
  const familie = alone ? "-" : fa.trim();
  const dirty = f !== (p.set ? p.fach : "") || wordList(w).join(", ") !== p.words.join(", ") || familie !== p.familie || va.trim() !== p.variante;
  const title = (k: string) => fach.find((x) => x.key === k)?.title ?? k;
  const save = () =>
    void symbolsIpc
      .placeSet(id, { fach: f, words: wordList(w), familie, variante: va.trim() })
      .then(() => {
        // Familie und Varianten ergeben sich im Kern neu: frisch lesen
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

/** Symbol, das der Symbol-Editor beim Öffnen wählen soll (Explorer › Bearbeiten). */
let editWanted: { id: string; library: string } | null = null;

/** Den Symbol-Editor mit diesem Symbol öffnen (Bibliothek gewählt, Symbol in der Liste gewählt). */
export function editSymbolInEditor(id: string, library: string) {
  editWanted = { id, library };
  window.dispatchEvent(new Event("kloxy:symedit"));
  openPanel("sym.edit");
}

/** Den Symbol-Editor im Reiter „Auswahl speichern“ öffnen (Kontextmenü im Blatt: „Als Symbol speichern …“). */
export function saveSelectionAsSymbol() {
  window.dispatchEvent(new Event("kloxy:symsave"));
  openPanel("sym.edit");
  // ein eben geöffnetes Fenster liest die Auswahl beim ersten Laden und wechselt selbst in den Reiter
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
  // Zeichenfläche: Symbol, das gezeichnet wird (`id` leer: neues); `own`: liegt in der bearbeitbaren Bibliothek, `lib`: dorthin schreiben
  const model = useSymbolDoc();
  const [drawFor, setDrawFor] = useState<DrawFor | null>(null);
  const [copyName, setCopyName] = useState("");
  const [discard, setDiscard] = useState(false);
  const drawDirty = model.shapesDirty || model.pinsDirty || model.fieldsDirty || (!!drawFor && (drawFor.kind !== drawFor.kind0 || drawFor.typ !== drawFor.typ0));
  // Prüfung des letzten Speicherns; Geräte im Projekt mit dem gewählten / gezeichneten Symbol
  const [findings, setFindings] = useState<SymFinding[]>([]);
  const [uses, setUses] = useState<{ id: string; n: number } | null>(null);
  const [replaceBy, setReplaceBy] = useState("");
  // Wunsch aus dem Explorer: dieses Symbol wählen, sobald die Liste da ist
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
    setEd({ id: s.id, name: s.name, group: s.group, groupName: s.group_name, kind: s.kind, typ: s.article_group, pins: s.pins.map((p) => ({ ...p })) });
    setReplaceBy("");
  };
  // Wie viele Geräte im Projekt das gewählte (oder gezeichnete) Symbol benutzen
  const usesId = tab === "zeichnen" ? drawFor?.id ?? "" : sel?.id ?? "";
  const countUses = (id: string) => (id ? sym.uses(id).then((n) => setUses({ id, n })).catch(() => setUses(null)) : Promise.resolve(setUses(null)));
  useEffect(() => {
    void countUses(usesId);
  }, [usesId]);
  /** Nach dem Speichern: Meldung und Prüfung zeigen */
  const saved = (r: SymSaved) => {
    setNote(r.message);
    setFindings(r.findings ?? []);
  };
  /** DXF oder SVG als Formen zur Zeichnung dazu (ein Rückgängig-Schritt). */
  const importDrawing = async () => {
    const p = await open({ title: "Zeichnung einlesen", filters: [{ name: "Zeichnung", extensions: ["dxf", "svg"] }] }).catch(() => null);
    if (typeof p !== "string" || !p) return;
    await run(async () => {
      const r = await sym.importDrawing(p);
      model.commit({ ...model.doc, shapes: [...model.doc.shapes, ...r.shapes] });
      setNote(r.message);
    });
  };

  /** Alle Geräte im Projekt mit `old` auf `neu` umstellen (gleiche Kennung: die geänderte Zeichnung übernehmen); ein Rückgängig-Schritt. */
  const replaceInProject = (old: string, neu: string, lib: string) =>
    run(async () => {
      const r = await execKernel("sym.edit", `aktion=ersetzen;alt=${old};id=${neu}${lib ? `;bibliothek=${lib}` : ""}`);
      if (!r.ok) throw new Error(r.message);
      setNote(r.message);
      await countUses(usesId);
    });
  const libArg = ov && ov.editable && ov.library !== ov.company_library ? ov.library : "";
  const saveEdit = () =>
    run(async () => {
      if (!ed || !sel) return;
      const moved = ed.group !== sel.group;
      const r = await sym.edit({ id: ed.id, name: ed.name, group: moved ? ed.group : null, group_name: ed.groupName, kind: ed.kind, pins: ed.pins, library: libArg, typ: ed.typ !== sel.article_group ? ed.typ : null });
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
    setSv({ name: `${s.name} (Kopie)`, group: ov?.groups.some((g) => g.code === "E") ? "E" : "", groupName: "Eigene Symbole", kind: null, pins: [], source: s.id, anchor: "oben", fields: false });
    setTab("auswahl");
    setErr("");
  };
  const saveSelection = () =>
    run(async () => {
      const r = await sym.save({ name: sv.name, group: sv.group, group_name: sv.groupName, kind: sv.kind, pins: sv.pins.length ? sv.pins : null, source: sv.source, anchor: sv.anchor, fields: sv.fields, library: libArg });
      setNote(r.message);
      setSv({ ...sv, name: "", source: "" });
      setTab("bibliothek");
      await load();
    });

  /** Zeichenfläche mit dem Symbol `x` öffnen (null: leeres neues Symbol). Ungespeicherte Änderungen verwirft erst der zweite Klick. */
  const openDraw = (x: SymRow | null) =>
    run(async () => {
      if (drawFor && drawFor.id === (x?.id ?? "")) {
        // dasselbe Symbol: zurück zur Zeichnung, nichts neu laden (Änderungen bleiben)
        setTab("zeichnen");
        return;
      }
      if (drawDirty && (drawFor?.id ?? "") !== (x?.id ?? "") && !discard) {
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
  /** Neues Symbol aus der Vorlage einer Art (Gerät, Hauptelement mit Kontaktspiegel, Kontakt, Klemme …) */
  const newFromKind = (key: string) =>
    run(async () => {
      if (drawDirty && !discard) {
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
      const r = await sym.edit({
        id: drawFor.id,
        name: null,
        group: null,
        group_name: "",
        kind: drawFor.kind !== drawFor.kind0 ? drawFor.kind : null,
        pins: model.doc.pins,
        draw: model.shapesDirty ? model.doc.shapes : null,
        field_boxes: model.fieldsDirty ? model.doc.fields : null,
        typ: drawFor.typ !== drawFor.typ0 ? drawFor.typ : null,
        library: drawFor.lib,
      });
      saved(r);
      const d = await sym.draw(r.id, drawFor.lib || ov?.company_library || null);
      model.load(d);
      setDrawFor({ ...drawFor, id: r.id, name: r.name, kind: d.kind, typ: d.typ, kind0: d.kind, typ0: d.typ });
      await load();
    });
  const saveDrawAsNew = () =>
    run(async () => {
      // Felder: die der Zeichenfläche; eine leere neue Zeichnung bekommt die üblichen links daneben
      const autoFields = !drawFor?.id && !drawFor?.template && model.doc.fields.length === 0;
      const r = await sym.save({
        name: copyName,
        group: ov?.groups.some((g) => g.code === "E") ? "E" : "",
        group_name: "Eigene Symbole",
        kind: drawFor?.kind || (drawFor?.template ? drawFor.kind : null),
        pins: model.doc.pins,
        source: drawFor?.id ?? "",
        template: drawFor?.template ?? "",
        anchor: "oben",
        fields: autoFields,
        field_boxes: autoFields ? null : model.doc.fields,
        typ: drawFor?.typ ? drawFor.typ : null,
        library: libArg,
        draw: model.doc.shapes,
      });
      saved(r);
      const d = await sym.draw(r.id, r.library);
      model.load(d);
      setDrawFor({ id: r.id, name: r.name, own: true, lib: libArg, template: "", kind: d.kind, typ: d.typ, kind0: d.kind, typ0: d.typ });
      setCopyName(`${r.name} (Kopie)`);
      await load();
    });

  const s = ov?.selection;
  const canSave = !!sv.name.trim() && (!!sv.source || s?.kind === "geraet" || s?.kind === "formen") && !!ov?.editable;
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
              {!!drawFor?.id && drawFor.own && <Btn primary disabled={busy || !drawDirty} onClick={() => void saveDraw()} title="Zeichnung und Anschlüsse im Symbol speichern; gesetzte Geräte bekommen die Änderung über „Symbol tauschen“">Speichern</Btn>}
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
        {tab === "zeichnen" && <span className="sg-muted" style={{ flex: 1, ...cell }}>{drawFor?.id ? `${drawFor.id} ${drawFor.name}${drawFor.own ? "" : " (nur lesbar: als neues Symbol speichern)"}` : drawFor?.template ? `Neues Symbol: ${ov?.kinds.find((k) => k.key === drawFor.template)?.label ?? drawFor.template}` : "Neues Symbol"}{drawDirty ? ", geändert" : ""}</span>}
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
              {ov.symbols.length === 0 && <tr><td colSpan={5} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>{ov.total === 0 && !q ? (ov.editable && !ov.company_exists ? "Die Firmenbibliothek entsteht beim ersten Speichern." : "Keine Symbole.") : "Nichts gefunden."}</td></tr>}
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
                  <Section>Im Projekt: {uses.n} {uses.n === 1 ? "Gerät" : "Geräte"}</Section>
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
                <Btn disabled={busy || drawDirty} onClick={() => void replaceInProject(drawFor.id, drawFor.id, drawFor.lib)} title={drawDirty ? "Erst speichern" : "Die gesetzten Geräte zeigen danach die gespeicherte Zeichnung; ein Rückgängig-Schritt"}>
                  {uses.n} {uses.n === 1 ? "Gerät" : "Geräte"} im Projekt aktualisieren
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
            <Row label="Quelle"><span className="sg-muted" style={cell}>{s?.kind === "geraet" ? `Gerät ${s.symbol_id}: Zeichnung, Felder und Anschlüsse werden kopiert` : s?.kind === "formen" ? `${s.shapes} Formen aus dem Blatt, Einfügepunkt oben in der Mitte` : "Nichts gewählt: im Blatt ein Gerät oder Formen wählen, dann dieses Fenster öffnen"}</span></Row>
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

export const CATALOG_PANELS = { "cat.edit": CatalogEditPanel, "sym.edit": SymbolEditPanel };

/** Kleinster freier Zahlenname für einen neuen Anschluss (nach dem Löschen eines mittleren entstehen keine doppelten). */
function freePinName(pins: { name: string }[]): string {
  const used = new Set(pins.map((p) => p.name));
  let n = 1;
  while (used.has(String(n))) n++;
  return String(n);
}
