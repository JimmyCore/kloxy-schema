// The window "Katalog pflegen" (cat.edit). The domain logic is in the core (`kxcore::catalog_edit`); here are only input
// and display. The window keeps its size in all views (list, edit, import), so nothing jumps.

import { Database } from "@phosphor-icons/react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useState } from "react";
import { cat, emptyImport, emptyProduct, productInput, STATUS_LABEL, type CatList, type CatType, type ImportPreview, type ImportRequest, type ProductInput, type Status } from "./ipc";
import { Row } from "../project/PageDialogs";
import { ICONS } from "../shell/icons";
import { closePanel } from "../shell/panels/index";
import { Btn, Note, Section, useAction, Win } from "../project/projectUi";
import { Check, Seg, Toolbar, cell, toNum } from "../shell/form";

Object.assign(ICONS, { "cat.edit": Database });

const SIGNALS = ["0–10 V", "4–20 mA", "Pt1000", "Ni1000", "NTC", "Kontakt", "Bus", "230 V"];
const STATUSES: Status[] = ["draft", "released", "deprecated"];
const W = 900;
const H = 420;

const numText = (n: number | null | undefined) => (n === null || n === undefined ? "" : String(n).replace(".", ","));
const money = (n: number | null) => (n === null ? "" : n.toLocaleString("de-CH", { minimumFractionDigits: 2, maximumFractionDigits: 2 }));
const base = (p: string) => p.split(/[\\/]/).pop() ?? p;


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

export const CATALOG_PANELS = { "cat.edit": CatalogEditPanel };
