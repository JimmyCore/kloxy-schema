// Import into the article master (catalog) from Excel, CSV or BMEcat.

import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useState } from "react";
import { Btn, Note, useAction, Win } from "../../project/projectUi";
import { Check, Seg, Toolbar, cell } from "../../shell/form";
import { cat, emptyImport, type ImportPreview, type ImportRequest } from "../ipc";
import { columnLetter, columnMap, headerFromInput, importDoneMessage, importHint, importTotal, importWaitText, isImportable, sampleValue, toggleSkip, typeCodes } from "../catalogLogic";
import { WIN_H, WIN_W } from "./shared";

const FILE_FILTERS = [
  { name: "Produktliste oder Herstellerdaten", extensions: ["xlsx", "xlsm", "csv", "txt", "tsv", "xml", "bmecat"] },
  { name: "Alle Dateien", extensions: ["*"] },
];

/** Import into the article master (catalog): Excel, CSV, BMEcat. Columns by title or remembered mapping, a preview with a
 *  tick box per row, prices with the date of the price list. Also used from the "Artikel" tab. */
export function ImportWizard({ onBack }: { onBack: (message?: string) => void }) {
  const [req, setReq] = useState<ImportRequest | null>(null);
  const [prev, setPrev] = useState<ImportPreview | null>(null);
  const [previewed, setPreviewed] = useState<ImportRequest | null>(null);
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
  // pick the file as soon as the wizard opens; without a choice go back to the list
  useEffect(() => {
    void pick().then((ok) => !ok && onBack());
  }, []);
  useEffect(() => {
    if (!req) return;
    let live = true;
    cat.importPreview(req).then((p) => live && (setErr(""), setPrev(p), setPreviewed(req))).catch((e) => live && (setPrev(null), setErr(String(e))));
    return () => {
      live = false;
    };
  }, [req]);

  const bme = prev?.kind === "bmecat";
  const typeId = req?.type_id ?? "";
  const off = new Set(req?.skip_rows ?? []);
  const toggle = (row: number) => req && setReq({ ...req, skip_rows: toggleSkip(req.skip_rows, row) });
  const columns = useMemo(() => columnMap(prev?.columns), [prev]);
  const setMeaning = (i: number, key: string) => req && setReq({ ...req, columns: { ...columns, [i]: key } });
  const total = importTotal(prev, req?.skip_rows ?? []);
  const apply = () =>
    run(async () => {
      if (!req || !prev || previewed !== req) return;
      const d = await cat.importApply({ ...req, type_id: typeId, preview_id: prev.preview_id });
      onBack(importDoneMessage(d));
    });
  const codes = typeCodes(prev?.types);

  return (
    <Win
      title="Einlesen in den Katalog"
      width={WIN_W}
      height={WIN_H}
      hint={importHint(prev)}
      error={err}
      onClose={() => onBack()}
      footer={
        <>
          {err && req && <Btn onClick={() => setReq({ ...req })}>Vorschau aktualisieren</Btn>}
          <Btn onClick={() => void pick()}>Andere Datei …</Btn>
          <span style={{ marginRight: "auto" }} />
          <Btn onClick={() => onBack()}>Abbrechen</Btn>
          <Btn primary disabled={busy || !prev || previewed !== req || total === 0} onClick={() => void apply()}>{total > 0 ? `${total} Artikel einlesen` : "Einlesen"}</Btn>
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
            <input className="sg-input sg-mono" style={{ width: 56, flex: "none" }} value={prev.header + 1} inputMode="numeric" aria-label="Kopfzeile" onChange={(e) => { const h = headerFromInput(e.target.value); if (req && h !== null) setReq({ ...req, header: h, columns: null }); }} />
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
                <td className="sg-muted" style={cell}>{sampleValue(prev.sample, i)}</td>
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
                  {isImportable(r.outcome) && <input type="checkbox" checked={!off.has(r.row)} aria-label={`Zeile ${r.row} übernehmen`} onChange={() => toggle(r.row)} />}
                </td>
                <td className="mono sg-muted">{r.row}</td>
                <td style={{ fontWeight: isImportable(r.outcome) ? 600 : 400 }} className={r.outcome === "übersprungen" || r.outcome === "unverändert" ? "sg-muted" : undefined}>{r.outcome}</td>
                <td style={cell} title={r.title}>{r.title}</td>
                <td className="sg-muted" style={cell} title={r.detail}>{r.detail}</td>
              </tr>
            ))}
            {prev.rows_more > 0 && <tr><td colSpan={5} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>… und {prev.rows_more} weitere Zeilen</td></tr>}
          </tbody>
        </table>
      )}
      {!prev && !err && <Note>{importWaitText(req)}</Note>}
    </Win>
  );
}
