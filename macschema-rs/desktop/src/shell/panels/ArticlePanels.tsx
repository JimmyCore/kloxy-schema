// Fenster der Artikel: „Artikelliste der Firma“ (art.list), „Artikeltyp wählen“ (dev.type), „Artikel zuweisen“ (dev.article)
// und „Hilfskontakt zuordnen“ (dev.aux). Die Fachlogik liegt im Kern (`mscore::articles`); hier stehen nur Eingaben und
// Anzeige. Die Geräte-Fenster wirken auf das gewählte Gerät des Blatts; jede Änderung ist ein Rückgängig-Schritt.

import { ListDashes, Package, PlugsConnected, Tag } from "@phosphor-icons/react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useState } from "react";
import { art, type ArtPlan, type ArtProblem, type ArtRow, type DeviceDetail, type MasterCand, type ProductChoice, type TypeCand } from "../../ipc_cabinet";
import { Row } from "../PageDialogs";
import { ICONS } from "../icons";
import { closePanel } from "./index";
import { afterChange, Btn, Note, Section, useAction, Win } from "./projectUi";

Object.assign(ICONS, { "art.list": ListDashes, "dev.type": Tag, "dev.article": Package, "dev.aux": PlugsConnected });

const cell = { overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" } as const;
const base = (p: string) => p.split(/[\\/]/).pop() ?? p;
const money = (n: number | null) => (n === null ? "" : n.toLocaleString("de-CH", { minimumFractionDigits: 2, maximumFractionDigits: 2 }));
const SHOWN = 150;
const SOURCE: Record<TypeCand["source"], string> = { artikeldaten: "Artikeldaten", firma: "Firmenliste", katalog: "Katalog" };

// ================================================================== Artikelliste der Firma

const EMPTY: ArtRow = { typ: "", price: "", supplier: "", etim: "", name: "", maker: "", note: "" };

export function ArticlesPanel() {
  const [file, setFile] = useState("");
  const [rows, setRows] = useState<ArtRow[]>([]);
  const [dirty, setDirty] = useState(false);
  const [problems, setProblems] = useState<ArtProblem[]>([]);
  const [q, setQ] = useState("");
  const [note, setNote] = useState("");
  const { err, busy, run } = useAction();

  const take = (l: { file: string; rows: ArtRow[]; problems: ArtProblem[] }) => {
    setFile(l.file);
    setRows(l.rows);
    setProblems(l.problems);
    setDirty(false);
  };
  useEffect(() => {
    void run(async () => take(await art.list()));
  }, []);
  // Prüfung nach jeder Eingabe (der Kern prüft doppelte Typen, Preise und ETIM-Klassen)
  useEffect(() => {
    if (!dirty) return;
    let alive = true;
    const t = setTimeout(() => void art.check(rows).then((p) => alive && setProblems(p)).catch(() => {}), 250);
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, [rows, dirty]);

  const shown = useMemo(() => {
    const w = q.toLowerCase().split(/\s+/).filter(Boolean);
    const all = rows.map((r, i) => ({ r, i }));
    return w.length ? all.filter(({ r }) => w.every((x) => Object.values(r).join(" ").toLowerCase().includes(x))) : all;
  }, [rows, q]);
  const edit = (i: number, p: Partial<ArtRow>) => {
    setRows((rs) => rs.map((r, k) => (k === i ? { ...r, ...p } : r)));
    setDirty(true);
  };

  const saveIt = () =>
    run(async () => {
      const l = await art.save(rows);
      take(l);
      setNote(`Gespeichert: ${l.rows.length} Artikel${l.problems.length ? `, ${l.problems.length} Befunde` : ""}.`);
    });
  const importIt = () =>
    run(async () => {
      const path = await open({ title: "Preisliste (CSV) wählen", multiple: false, filters: [{ name: "CSV / Text", extensions: ["csv", "txt", "tsv"] }] });
      if (!path || Array.isArray(path)) return;
      // eigene Änderungen gehen vor dem Einlesen in die Datei, sonst würden sie überschrieben
      if (dirty) await art.save(rows);
      const r = await art.import(path);
      take(r.list);
      setNote(r.message);
    });
  const exportIt = () =>
    run(async () => {
      const path = await save({ title: "Artikelliste als CSV speichern", defaultPath: "schemagpt-preise.csv", filters: [{ name: "CSV (Excel)", extensions: ["csv"] }] });
      if (!path) return;
      if (dirty) await art.save(rows);
      const n = await art.export(path);
      setNote(`${n} Artikel nach ${base(path)} geschrieben.`);
    });
  const fromProject = () =>
    run(async () => {
      const add = await art.projectTypes(rows);
      if (!add.length) {
        setNote("Alle Typen des Projekts stehen schon in der Liste.");
        return;
      }
      setRows([...rows, ...add]);
      setDirty(true);
      setNote(`${add.length} Typen des Projekts übernommen (noch nicht gespeichert).`);
    });

  const inp = (i: number, key: keyof ArtRow, label: string, mono?: boolean) => (
    <input className={mono ? "sg-input sg-mono" : "sg-input"} value={rows[i][key]} aria-label={label} onChange={(e) => edit(i, { [key]: e.target.value })} style={{ height: 24 }} />
  );

  return (
    <Win
      title="Artikelliste der Firma"
      width={1000}
      height={500}
      hint={note || (file ? `Datei: ${file}` : undefined)}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>{dirty ? "Verwerfen und schliessen" : "Schliessen"}</Btn>
          <Btn primary disabled={busy || !dirty} onClick={() => void saveIt()}>Speichern</Btn>
        </>
      }
    >
      <div style={{ display: "flex", gap: 8, alignItems: "center", padding: "0 var(--form-pad)" }}>
        <input className="sg-input" style={{ width: 240 }} value={q} placeholder="Suchen" aria-label="Suchen" onChange={(e) => setQ(e.target.value)} />
        <span style={{ flex: 1 }} />
        <Btn disabled={busy} onClick={() => { setRows([...rows, { ...EMPTY }]); setDirty(true); setQ(""); }}>Zeile</Btn>
        <Btn disabled={busy} onClick={() => void fromProject()} title="Alle Typen aus den Schemas, die noch nicht in der Liste stehen, mit den Angaben aus den Artikeldaten übernehmen">Typen des Projekts</Btn>
        <Btn disabled={busy} onClick={() => void importIt()} title="CSV einer Preisliste: neue Typen kommen dazu, ausgefüllte Zellen ersetzen die alten, leere löschen nichts">Importieren …</Btn>
        <Btn disabled={busy} onClick={() => void exportIt()}>Exportieren …</Btn>
      </div>
      <Note>{`${rows.length} Artikel${q ? `, ${shown.length} gefunden` : ""}${shown.length > SHOWN ? `, die ersten ${SHOWN} gezeigt` : ""}`}</Note>
      <table className="sg-table" style={{ tableLayout: "fixed" }}>
        <colgroup><col style={{ width: 140 }} /><col style={{ width: 80 }} /><col style={{ width: 120 }} /><col style={{ width: 100 }} /><col /><col style={{ width: 120 }} /><col style={{ width: 120 }} /><col style={{ width: 44 }} /></colgroup>
        <thead>
          <tr>
            {["Typ", "Preis", "Lieferant", "ETIM", "Bezeichnung", "Hersteller", "Bemerkung", ""].map((h, i) => (
              <th key={i} style={i === 0 ? { paddingLeft: "var(--form-pad)" } : undefined}>{h}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {shown.slice(0, SHOWN).map(({ i }) => {
            const bad = problems.some((p) => p.row === i);
            return (
              <tr key={i} style={bad ? { boxShadow: "inset 2px 0 0 var(--danger)" } : undefined} title={problems.filter((p) => p.row === i).map((p) => p.text).join("\n")}>
                <td style={{ paddingLeft: "var(--form-pad)" }}>{inp(i, "typ", "Typ", true)}</td>
                <td>{inp(i, "price", "Preis", true)}</td>
                <td>{inp(i, "supplier", "Lieferant")}</td>
                <td>{inp(i, "etim", "ETIM", true)}</td>
                <td>{inp(i, "name", "Bezeichnung")}</td>
                <td>{inp(i, "maker", "Hersteller")}</td>
                <td>{inp(i, "note", "Bemerkung")}</td>
                <td style={{ paddingRight: 8 }}>
                  <button type="button" className="sg-btn sg-btn--icon" aria-label="Zeile löschen" title="Zeile löschen" onClick={() => { setRows((rs) => rs.filter((_, k) => k !== i)); setDirty(true); }}>×</button>
                </td>
              </tr>
            );
          })}
          {shown.length === 0 && <tr><td colSpan={8} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>{rows.length === 0 ? "Noch keine Artikel. Eine Preisliste importieren oder die Typen des Projekts übernehmen." : "Nichts gefunden."}</td></tr>}
        </tbody>
      </table>
      {problems.length > 0 && (
        <>
          <Section>{`Befunde (${problems.length})`}</Section>
          {problems.slice(0, 6).map((p, i) => (
            <div key={i} style={{ padding: "0 var(--form-pad)", color: "var(--danger)" }}>{p.text}</div>
          ))}
          {problems.length > 6 && <Note>{`… und ${problems.length - 6} weitere`}</Note>}
        </>
      )}
    </Win>
  );
}

// ================================================================== Gerät

/** Das gewählte Gerät lesen; Fehler und „nichts gewählt“ stehen im Fenster. */
function useDevice() {
  const [dev, setDev] = useState<DeviceDetail | null | undefined>(undefined);
  const a = useAction();
  useEffect(() => {
    void a.run(async () => setDev(await art.device()));
  }, []);
  return { dev, ...a };
}

const DeviceLine = ({ d }: { d: DeviceDetail }) => (
  <Note>{`Gerät ${d.tag.trim() || `Nr. ${d.sym}`}, Blatt ${d.page}, Art ${d.kind}${d.typ ? `, Typ jetzt ${d.typ}` : ", noch ohne Typ"}`}</Note>
);

export function DeviceTypePanel() {
  const { dev, err, setErr, busy, run } = useDevice();
  const [q, setQ] = useState("");
  const [onlyGroup, setOnlyGroup] = useState(true);
  const [list, setList] = useState<TypeCand[]>([]);
  const [typ, setTyp] = useState("");
  const [more, setMore] = useState(false);
  useEffect(() => {
    if (dev) setTyp(dev.typ);
  }, [dev?.sym]);
  useEffect(() => {
    if (!dev) return;
    let alive = true;
    const t = setTimeout(() => void art.typeCandidates(q, onlyGroup && dev.group ? dev.group : null, 200).then((v) => alive && setList(v)).catch((e) => alive && setErr(String(e))), 120);
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, [dev?.sym, q, onlyGroup]);

  const set = (t: string) =>
    run(async () => {
      const r = await art.setType(t, dev ? [dev.page, dev.obj] : undefined);
      await afterChange(r);
      closePanel();
    });
  return (
    <Win
      title="Artikeltyp wählen"
      width={760}
      height={440}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Abbrechen</Btn>
          <Btn disabled={busy || !dev || !dev.typ} danger onClick={() => void set("")} title="Den Typ vom Gerät entfernen">Typ entfernen</Btn>
          <Btn primary disabled={busy || !dev || !typ.trim() || typ.trim() === dev.typ} onClick={() => void set(typ)}>Setzen</Btn>
        </>
      }
    >
      {dev === undefined ? (
        <Note>Gerät wird gelesen …</Note>
      ) : dev === null ? (
        <Note>Erst ein Gerät auf dem Blatt wählen.</Note>
      ) : (
        <>
          <DeviceLine d={dev} />
          <div style={{ display: "flex", gap: 12, alignItems: "center", padding: "0 var(--form-pad)" }}>
            <input className="sg-input" autoFocus value={q} placeholder="Typ, Bezeichnung, Hersteller, Gruppe …" aria-label="Suchen" onChange={(e) => setQ(e.target.value)} />
            {dev.group && (
              <label className="sg-cb">
                <input type="checkbox" checked={onlyGroup} onChange={(e) => setOnlyGroup(e.target.checked)} />{`nur Gruppe ${dev.group}`}
              </label>
            )}
          </div>
          <div style={{ maxHeight: 220, overflow: "auto" }}>
            <table className="sg-table" style={{ tableLayout: "fixed" }}>
              <colgroup><col style={{ width: 170 }} /><col /><col style={{ width: 130 }} /><col style={{ width: 110 }} /><col style={{ width: 80 }} /></colgroup>
              <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Typ</th><th>Bezeichnung</th><th>Hersteller</th><th>Quelle</th><th style={{ paddingRight: "var(--form-pad)" }}>Preis</th></tr></thead>
              <tbody>
                {list.map((c, i) => (
                  <tr key={`${c.source}${c.typ}${i}`} className={c.typ === typ ? "is-selected" : ""} style={{ cursor: "default" }} onClick={() => setTyp(c.typ)} onDoubleClick={() => void set(c.typ)} title="Doppelklick setzt den Typ sofort">
                    <td className="mono" style={{ ...cell, paddingLeft: "var(--form-pad)" }}>{c.typ}</td>
                    <td style={cell} title={c.name}>{c.name}</td>
                    <td style={cell}>{c.maker}</td>
                    <td>{SOURCE[c.source]}</td>
                    <td className="mono" style={{ paddingRight: "var(--form-pad)" }}>{money(c.price)}</td>
                  </tr>
                ))}
                {list.length === 0 && <tr><td colSpan={5} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>Keine passenden Typen. Unten einen Typ von Hand eingeben.</td></tr>}
              </tbody>
            </table>
          </div>
          <Row label="Typ"><input className="sg-input sg-mono" value={typ} aria-label="Typ" placeholder="oder von Hand eingeben" onChange={(e) => { setTyp(e.target.value); setMore(true); }} onKeyDown={(e) => e.key === "Enter" && typ.trim() && void set(typ)} /></Row>
          {more && !list.some((c) => c.typ === typ) && typ.trim() && <Note under>Dieser Typ steht in keiner Quelle; er wird trotzdem gesetzt.</Note>}
        </>
      )}
    </Win>
  );
}

export function DeviceArticlePanel() {
  const { dev, err, setErr, busy, run } = useDevice();
  const [q, setQ] = useState("");
  const [list, setList] = useState<ProductChoice[]>([]);
  const [sel, setSel] = useState("");
  const [plan, setPlan] = useState<ArtPlan | null>(null);
  useEffect(() => {
    if (!dev) return;
    let alive = true;
    const t = setTimeout(() => void art.products(q, 100).then((v) => alive && setList(v)).catch((e) => alive && setErr(String(e))), 120);
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, [dev?.sym, q]);
  useEffect(() => {
    setPlan(null);
    if (!dev || !sel) return;
    let alive = true;
    void art.plan(sel).then((p) => alive && setPlan(p)).catch((e) => alive && setErr(String(e)));
    return () => {
      alive = false;
    };
  }, [dev?.sym, sel]);
  const assign = () =>
    run(async () => {
      const r = await art.assign(sel, dev ? [dev.page, dev.obj] : undefined);
      await afterChange(r);
      closePanel();
    });
  return (
    <Win
      title="Artikel zuweisen"
      width={760}
      height={500}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Abbrechen</Btn>
          <Btn primary disabled={busy || !dev || !sel} onClick={() => void assign()} title="Typ und Anschlussbezeichnungen des Produkts auf das Gerät schreiben">Zuweisen</Btn>
        </>
      }
    >
      {dev === undefined ? (
        <Note>Gerät wird gelesen …</Note>
      ) : dev === null ? (
        <Note>Erst ein Gerät auf dem Blatt wählen.</Note>
      ) : (
        <>
          <DeviceLine d={dev} />
          <div style={{ padding: "0 var(--form-pad)" }}>
            <input className="sg-input" autoFocus value={q} placeholder="Hersteller, Typ, Artikelnummer …" aria-label="Suchen" onChange={(e) => setQ(e.target.value)} />
          </div>
          <div style={{ maxHeight: 200, overflow: "auto" }}>
            <table className="sg-table" style={{ tableLayout: "fixed" }}>
              <colgroup><col style={{ width: 130 }} /><col style={{ width: 170 }} /><col style={{ width: 120 }} /><col /><col style={{ width: 80 }} /></colgroup>
              <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Hersteller</th><th>Typ</th><th>Artikel-Nr.</th><th>Anschlussbild</th><th style={{ paddingRight: "var(--form-pad)" }}>Preis</th></tr></thead>
              <tbody>
                {list.map((p) => (
                  <tr key={p.id} className={p.id === sel ? "is-selected" : ""} style={{ cursor: "default" }} onClick={() => setSel(p.id)}>
                    <td style={{ ...cell, paddingLeft: "var(--form-pad)" }}>{p.maker}</td>
                    <td className="mono" style={cell}>{p.typ}</td>
                    <td className="mono" style={cell}>{p.article_no}</td>
                    <td style={cell}>{p.summary || "–"}</td>
                    <td className="mono" style={{ paddingRight: "var(--form-pad)" }}>{money(p.price)}</td>
                  </tr>
                ))}
                {list.length === 0 && <tr><td colSpan={5} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>Keine Produkte im Katalog (Befehl KATALOGPFLEGE legt sie an).</td></tr>}
              </tbody>
            </table>
          </div>
          {plan && (
            <>
              <Section>Vorher und nachher</Section>
              <table className="sg-table" style={{ tableLayout: "fixed" }}>
                <colgroup><col style={{ width: 120 }} /><col /><col /></colgroup>
                <tbody>
                  {plan.rows.map(([what, from, to]) => (
                    <tr key={what} style={from !== to ? { fontWeight: 600 } : undefined}>
                      <td style={{ paddingLeft: "var(--form-pad)" }}>{what}</td>
                      <td style={cell}>{from}</td>
                      <td style={{ ...cell, paddingRight: "var(--form-pad)" }}>{to}</td>
                    </tr>
                  ))}
                  {plan.pins.length > 0 && (
                    <tr>
                      <td style={{ paddingLeft: "var(--form-pad)" }}>Anschlüsse</td>
                      <td colSpan={2} style={{ ...cell, paddingRight: "var(--form-pad)" }}>{plan.pins.map(([n, a, b]) => (a === b ? `${n}: ${a || "–"}` : `${n}: ${a || "–"} → ${b}`)).join(", ")}</td>
                    </tr>
                  )}
                </tbody>
              </table>
              {plan.warnings.map((w, i) => (
                <div key={i} style={{ padding: "0 var(--form-pad)", color: "var(--danger)" }}>{w}</div>
              ))}
            </>
          )}
        </>
      )}
    </Win>
  );
}

export function DeviceAuxPanel() {
  const { dev, err, setErr, busy, run } = useDevice();
  const [cands, setCands] = useState<MasterCand[]>([]);
  const [sel, setSel] = useState<number | null>(null);
  useEffect(() => {
    if (!dev?.aux) return;
    void art.auxCandidates().then((c) => {
      setCands(c);
      setSel(dev.master ?? null);
    }).catch((e) => setErr(String(e)));
  }, [dev?.sym]);
  const assign = () =>
    run(async () => {
      const r = await art.assignMaster(String(sel), dev ? [dev.page, dev.obj] : undefined);
      await afterChange(r);
      closePanel();
    });
  return (
    <Win
      title="Hilfskontakt zuordnen"
      width={560}
      height={360}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Abbrechen</Btn>
          <Btn primary disabled={busy || sel === null || sel === dev?.master} onClick={() => void assign()}>Zuordnen</Btn>
        </>
      }
    >
      {dev === undefined ? (
        <Note>Gerät wird gelesen …</Note>
      ) : dev === null ? (
        <Note>Erst einen Hilfskontaktblock (Teilsymbol) auf dem Blatt wählen.</Note>
      ) : !dev.aux ? (
        <Note>{`${dev.kind} ist kein Teilsymbol. Gebraucht wird ein Hilfskontaktblock (Kleinbuchstabe in der Art, z. B. mKon_K).`}</Note>
      ) : (
        <>
          <DeviceLine d={dev} />
          <Note>Block und Kontakte übernehmen das Kennzeichen des Geräts.</Note>
          <div style={{ maxHeight: 180, overflow: "auto" }}>
            <table className="sg-table" style={{ tableLayout: "fixed" }}>
              <colgroup><col /><col style={{ width: 90 }} /><col style={{ width: 110 }} /></colgroup>
              <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Gerät</th><th>Blatt</th><th style={{ paddingRight: "var(--form-pad)" }} /></tr></thead>
              <tbody>
                {cands.map((c) => (
                  <tr key={c.sym} className={c.sym === sel ? "is-selected" : ""} style={{ cursor: "default" }} onClick={() => setSel(c.sym)}>
                    <td className="mono" style={{ paddingLeft: "var(--form-pad)" }}>{c.tag.trim() || `Nr. ${c.sym}`}</td>
                    <td className="mono">{c.page}</td>
                    <td className="sg-muted" style={{ paddingRight: "var(--form-pad)" }}>{c.sym === dev.master ? "gehört jetzt dazu" : ""}</td>
                  </tr>
                ))}
                {cands.length === 0 && <tr><td colSpan={3} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>Kein passendes Hauptgerät im Projekt.</td></tr>}
              </tbody>
            </table>
          </div>
        </>
      )}
    </Win>
  );
}

export const ARTICLE_PANELS = { "art.list": ArticlesPanel, "dev.type": DeviceTypePanel, "dev.article": DeviceArticlePanel, "dev.aux": DeviceAuxPanel };
