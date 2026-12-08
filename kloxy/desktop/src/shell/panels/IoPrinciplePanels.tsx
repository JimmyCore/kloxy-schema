// Fenster für SPS-E/A und Prinzipschema: Modul, Kanal zuweisen, E/A-Blätter, Excel, Aggregat, Abgleich, Datenpunkt,
// Katalog und die Medienwahl des Rohr-Werkzeugs. Gelesen wird über `ipc_plant.ts`, geändert nur über Kernbefehle
// (`execKernel("io.*" | "pr.*", "schlüssel=wert;…")`); Fehler des Kerns stehen im Fenster, nichts ändert sich dann.

import { save } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { applyPages } from "../../commands/open";
import { execKernel } from "../../commands/registry";
import { core, type CommandOut } from "../../ipc";
import { plant, type AggregateChoice, type AggregateDefaults, type CatalogOverview, type CatStatus, type ControllerInfo, type DpInfo, type IoOverview, type MediumInfo, type Product, type ReconFinding } from "../../ipc_plant";
import { refreshProject } from "../../project/sync";
import { useUi, view } from "../../state";
import { Modal, PathPick, Row } from "../PageDialogs";
import { closePanel, openPanel } from "./index";

// ------------------------------------------------------------------ Bausteine

/** Wert für ein Befehlsargument: `;` trennt die Teile und darf im Wert nicht vorkommen. */
const val = (s: string) => s.replace(/;/g, ",").trim();

/** Befehl ausführen und danach Navigator, Befunde und E/A-Liste neu laden. */
async function run(cmd: string, arg: string): Promise<CommandOut> {
  const r = await execKernel(cmd, arg);
  refreshProject();
  return r;
}

const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** Gross-/Kleinschreibung, Umlaute und Akzente egal (wie die Katalogsuche im Kern). */
const fold = (s: string) => s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "").replace(/ß/g, "ss");
const matches = (query: string, text: string) => {
  const t = fold(text);
  return fold(query).split(/\s+/).filter(Boolean).every((w) => t.includes(w));
};

/** Fenster ohne Hauptaktion (Listen, Abgleich): feste Breite, Inhalt scrollt, unten „Schliessen“. */
function Win({ title, width = 720, children, footer, onClose = closePanel }: { title: string; width?: number; children: ReactNode; footer?: ReactNode; onClose?: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => ref.current?.focus(), []);
  return (
    <div style={{ position: "fixed", inset: 0, background: "var(--scrim, rgba(0,0,0,.45))", display: "grid", placeItems: "center", zIndex: 50 }} onMouseDown={onClose}>
      <div
        ref={ref}
        tabIndex={-1}
        className="sg-pop"
        role="dialog"
        aria-label={title}
        style={{ width, maxWidth: "calc(100vw - 32px)", padding: 0, outline: "none", display: "flex", flexDirection: "column", maxHeight: "calc(100vh - 48px)" }}
        onMouseDown={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (e.key === "Escape") onClose();
        }}
      >
        <div className="sg-ins-head"><b>{title}</b></div>
        <div style={{ flex: 1, minHeight: 0, overflow: "auto" }}>{children}</div>
        <div style={{ display: "flex", justifyContent: "flex-end", alignItems: "center", gap: 8, padding: "10px var(--form-pad)", borderTop: "1px solid var(--line)" }}>
          {footer}
          <button type="button" className="sg-btn sg-btn--secondary" onClick={onClose}>Schliessen</button>
        </div>
      </div>
    </div>
  );
}

/** Meldungszeile unter dem Inhalt: Ergebnis des letzten Befehls oder Fehler (feste Höhe, nichts springt). */
function Status({ message, error }: { message: string; error: string }) {
  return (
    <div style={{ minHeight: 32, padding: "6px var(--form-pad)", borderTop: "1px solid var(--line)", lineHeight: "18px", userSelect: "text", color: error ? "var(--danger)" : "var(--ink-muted)" }}>
      {error || message}
    </div>
  );
}

const Section = ({ children }: { children: ReactNode }) => (
  <div style={{ padding: "10px var(--form-pad) 4px", fontSize: 11, fontWeight: 600, color: "var(--ink-muted)" }}>{children}</div>
);

const STATUS: Record<CatStatus, string> = { draft: "Entwurf", released: "freigegeben", deprecated: "abgekündigt" };
const FUNCTION: Record<string, string> = { A: "Alarm / Störung", B: "Betriebsmeldung", R: "Rückmeldung", S: "Schaltbefehl", X: "Messwert", Y: "Stellbefehl" };

const goPage = (p: number) => {
  view.sheet?.scrollToPage(p);
  closePanel();
};

// Vorgaben, die ein Fenster dem nächsten mitgibt (werden beim Öffnen gelesen und gelöscht)
let assignPreset: { ctrl: string; pin: string } | null = null;
let aggregatePreset: string | null = null;

// ------------------------------------------------------------------ Modul (io.module)

function ModulePanel() {
  const [ov, setOv] = useState<IoOverview | null>(null);
  const [name, setName] = useState("");
  const [edit, setEdit] = useState<{ from: string; to: string } | null>(null);
  const [open, setOpen] = useState("");
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const load = useCallback(() => void plant.ioOverview().then(setOv).catch((e) => setError(msg(e))), []);
  useEffect(load, [load]);
  const act = async (arg: string) => {
    const r = await run("io.module", arg);
    setError(r.ok ? "" : r.message);
    setMessage(r.ok ? r.message : "");
    load();
    return r.ok;
  };
  const defaults = ov && ov.own.length === 0;
  return (
    <Win title="Steuergeräte (E/A-Module)" width={760}>
      <Section>Muster der Steuergeräte</Section>
      <div style={{ padding: "0 var(--form-pad) 8px", lineHeight: "18px" }}>
        {defaults ? (
          <span className="sg-muted">Keine eigenen Muster, es gelten die Vorgaben: {ov?.patterns.join(", ")}. Das erste eigene Muster ersetzt sie.</span>
        ) : (
          ov?.own.map((p) =>
            edit?.from === p ? (
              <div key={p} style={{ display: "flex", gap: 8, margin: "4px 0" }}>
                <input
                  className="sg-input sg-mono"
                  style={{ width: 180 }}
                  autoFocus
                  value={edit.to}
                  aria-label="Neues Muster"
                  onChange={(e) => setEdit({ from: p, to: e.target.value })}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && edit.to.trim()) void act(`aktion=aendern;name=${val(p)};neu=${val(edit.to)}`).then((ok) => ok && setEdit(null));
                    if (e.key === "Escape") {
                      e.stopPropagation();
                      setEdit(null);
                    }
                  }}
                />
                <button type="button" className="sg-btn sg-btn--secondary" disabled={!edit.to.trim()} onClick={() => void act(`aktion=aendern;name=${val(p)};neu=${val(edit.to)}`).then((ok) => ok && setEdit(null))}>Übernehmen</button>
                <button type="button" className="sg-btn sg-btn--secondary" onClick={() => setEdit(null)}>Abbrechen</button>
              </div>
            ) : (
              <div key={p} style={{ display: "flex", gap: 8, alignItems: "center", height: 28 }}>
                <span className="sg-mono" style={{ minWidth: 180 }}>{p}</span>
                <button type="button" className="sg-btn sg-btn--secondary" onClick={() => setEdit({ from: p, to: p })}>Ändern</button>
                <button type="button" className="sg-btn sg-btn--secondary" onClick={() => void act(`aktion=entfernen;name=${val(p)}`)}>Entfernen</button>
              </div>
            ),
          )
        )}
      </div>
      <div style={{ display: "flex", gap: 8, padding: "0 var(--form-pad) 8px" }}>
        <input
          className="sg-input sg-mono"
          style={{ width: 180 }}
          value={name}
          placeholder="Name oder -A1"
          aria-label="Neues Muster"
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && name.trim()) void act(`aktion=anlegen;name=${val(name)}`).then((ok) => ok && setName(""));
          }}
        />
        <button type="button" className="sg-btn sg-btn--primary" disabled={!name.trim()} onClick={() => void act(`aktion=anlegen;name=${val(name)}`).then((ok) => ok && setName(""))}>Festlegen</button>
      </div>
      <Section>Geräte mit Kanal-Anschlüssen (DI, DO, AI, AO)</Section>
      {ov && ov.controllers.length === 0 ? (
        <div className="sg-muted" style={{ padding: "6px var(--form-pad) 12px" }}>Kein Gerät im Projekt hat Kanal-Anschlüsse wie DI1 oder AO2.</div>
      ) : (
        <table className="sg-table">
          <thead>
            <tr><th style={{ width: 90 }}>Kennzeichen</th><th>Symbol</th><th style={{ width: 52 }}>Blatt</th><th style={{ width: 210 }}>Belegung</th><th style={{ width: 120 }} /></tr>
          </thead>
          <tbody>
            {ov?.controllers.flatMap((c) => {
              const key = `${c.page}:${c.tag}`;
              const rows = [
                <tr key={key} style={{ cursor: "pointer" }} onClick={() => setOpen(open === key ? "" : key)}>
                  <td className="mono">{c.tag}</td>
                  <td>{c.name}{c.matched && <span className="sg-muted">, Steuergerät</span>}</td>
                  <td className="mono sg-muted">{c.page}</td>
                  <td className="mono sg-muted">{c.counts.map((k) => `${k.kind} ${k.used}/${k.total}`).join("  ")}</td>
                  <td style={{ textAlign: "right" }}>
                    {!c.matched && (
                      <button type="button" className="sg-btn sg-btn--secondary" title="Dieses Gerät als Steuergerät festlegen" onClick={(e) => { e.stopPropagation(); void act(`aktion=anlegen;name=${val(c.tag)}`); }}>Festlegen</button>
                    )}
                  </td>
                </tr>,
              ];
              if (open === key) rows.push(<tr key={key + "k"}><td colSpan={5} style={{ height: "auto", padding: "6px 12px" }}><Channels c={c} /></td></tr>);
              return rows;
            })}
          </tbody>
        </table>
      )}
      <Status message={message} error={error} />
    </Win>
  );
}

/** Kanäle eines Steuergeräts: frei oder belegt (mit Gerät). Ein freier Kanal öffnet „Kanal zuweisen“. */
function Channels({ c }: { c: ControllerInfo }) {
  return (
    <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
      {c.channels.map((k) => (
        <button
          key={k.pin}
          type="button"
          className="sg-btn sg-btn--secondary sg-mono"
          style={k.used ? { background: "var(--surface-2)", color: "var(--ink-muted)", cursor: "default" } : undefined}
          title={k.used ? `belegt${k.device ? `: ${k.device}` : ""}` : "frei: Kanal zuweisen"}
          onClick={() => {
            if (k.used) return;
            assignPreset = { ctrl: c.tag, pin: k.pin };
            openPanel("io.assign");
          }}
        >
          {k.pin}{k.used && k.device ? ` ${k.device}` : ""}
        </button>
      ))}
    </div>
  );
}

// ------------------------------------------------------------------ Kanal zuweisen (io.assign)

function AssignPanel() {
  const [ov, setOv] = useState<IoOverview | null>(null);
  const [ctrl, setCtrl] = useState("");
  const [pin, setPin] = useState("");
  const [dev, setDev] = useState("");
  const [dpin, setDpin] = useState("");
  const [err, setErr] = useState("");
  useEffect(() => {
    const pre = assignPreset;
    assignPreset = null;
    void plant.ioOverview().then((o) => {
      setOv(o);
      const first = o.controllers.find((c) => c.matched && c.channels.some((k) => !k.used)) ?? o.controllers.find((c) => c.channels.some((k) => !k.used));
      const c = (pre && o.controllers.find((x) => x.tag === pre.ctrl)) || first;
      setCtrl(c?.tag ?? "");
      setPin(pre?.pin ?? c?.channels.find((k) => !k.used)?.pin ?? "");
    }).catch((e) => setErr(msg(e)));
  }, []);
  const c = ov?.controllers.find((x) => x.tag === ctrl);
  const pick = (tag: string) => {
    setCtrl(tag);
    setPin(ov?.controllers.find((x) => x.tag === tag)?.channels.find((k) => !k.used)?.pin ?? "");
  };
  const go = async () => {
    const r = await run("io.assign", `kanal=${val(ctrl)}:${val(pin)};geraet=${val(dev)}${dpin.trim() ? `;anschluss=${val(dpin)}` : ""}`);
    if (!r.ok) return setErr(r.message);
    closePanel();
  };
  return (
    <Modal title="Kanal zuweisen" hint="Leitung vom freien Kanal zum Gerät auf demselben Blatt" action={() => void go()} actionLabel="Verbinden" disabled={!ctrl || !pin || !dev.trim()} error={err} onClose={closePanel}>
      <Row label="Steuergerät">
        <select className="sg-input" value={ctrl} onChange={(e) => pick(e.target.value)} aria-label="Steuergerät">
          {ov?.controllers.length === 0 && <option value="">Keines vorhanden</option>}
          {ov?.controllers.map((x) => (
            <option key={`${x.page}:${x.tag}`} value={x.tag}>{x.tag}, {x.name} (Blatt {x.page}){x.matched ? "" : ", nicht festgelegt"}</option>
          ))}
        </select>
      </Row>
      <Row label="Kanal">
        <select className="sg-input" value={pin} onChange={(e) => setPin(e.target.value)} aria-label="Kanal">
          {c?.channels.map((k) => (
            <option key={k.pin} value={k.pin} disabled={k.used}>{k.pin}{k.used ? `, belegt${k.device ? `: ${k.device}` : ""}` : ""}</option>
          ))}
        </select>
      </Row>
      <Row label="Gerät"><input className="sg-input sg-mono" autoFocus value={dev} placeholder="Kennzeichen, z. B. -B1" onChange={(e) => setDev(e.target.value)} aria-label="Gerätekennzeichen" /></Row>
      <Row label="Anschluss"><input className="sg-input sg-mono" value={dpin} placeholder="leer = der einzige freie" onChange={(e) => setDpin(e.target.value)} aria-label="Anschluss des Geräts" /></Row>
    </Modal>
  );
}

// ------------------------------------------------------------------ E/A-Blätter (io.sheets)

function SheetsPanel() {
  const [forms, setForms] = useState<{ name: string; path: string }[]>([]);
  const [form, setForm] = useState("");
  const [first, setFirst] = useState("");
  const [next, setNext] = useState(0);
  const [err, setErr] = useState("");
  useEffect(() => {
    void core.pageDefaults().then(([f, n]) => {
      setForms(f);
      setNext(n);
    }).catch((e) => setErr(msg(e)));
  }, []);
  const bad = first.trim() !== "" && !/^\d+$/.test(first.trim());
  const go = async () => {
    const parts: string[] = [];
    if (form) parts.push(`form=${val(form)}`);
    if (first.trim()) parts.push(`erstes=${first.trim()}`);
    const r = await run("io.sheets", parts.join(";"));
    if (!r.ok) return setErr(r.message);
    applyPages(await core.workspace(), first.trim() ? parseInt(first, 10) : next);
    closePanel();
  };
  return (
    <Modal title="E/A-Blätter" hint="Listenblätter am Ende des Projekts; erneut ausführen ersetzt sie." action={() => void go()} actionLabel="Schreiben" disabled={bad} error={err} onClose={closePanel}>
      <Row label="Formular">
        <select className="sg-input" value={form} onChange={(e) => setForm(e.target.value)} aria-label="Formular">
          <option value="">Automatisch (erstes Formular)</option>
          {forms.map((f) => (
            <option key={f.path} value={f.path}>{f.name}</option>
          ))}
        </select>
      </Row>
      <Row label="Erstes Blatt"><input className="sg-input sg-mono" value={first} placeholder={next ? `${next} (nach dem letzten)` : "nach dem letzten"} onChange={(e) => setFirst(e.target.value)} aria-label="Erste Blattnummer" /></Row>
    </Modal>
  );
}

// ------------------------------------------------------------------ Excel (io.excel)

function ExcelPanel() {
  const [path, setPath] = useState("");
  const [err, setErr] = useState("");
  const pick = async () => {
    let def = "E-A-Liste.csv";
    try {
      def = (await core.outputName(0, "csv")).replace(/\.[^.\\/]+$/, "") + "_E-A-Liste.csv";
    } catch {
      /* Vorschlag ist nur eine Hilfe */
    }
    try {
      const p = await save({ title: "E/A-Liste speichern", defaultPath: def, filters: [{ name: "CSV (Excel)", extensions: ["csv"] }] });
      if (p) setPath(p);
    } catch (e) {
      setErr(msg(e));
    }
  };
  const go = async () => {
    const r = await run("io.excel", path ? `pfad=${path.replace(/;/g, ",")}` : "");
    if (!r.ok) return setErr(r.message);
    closePanel();
  };
  return (
    <Modal title="E/A-Liste für Excel" hint="CSV mit Semikolon, öffnet direkt in Excel." action={() => void go()} actionLabel="Exportieren" error={err} onClose={closePanel}>
      <Row label="Datei"><PathPick value={path} onPick={() => void pick()} /></Row>
    </Modal>
  );
}

// ------------------------------------------------------------------ Aggregat (pr.aggregate)

function AggregatePanel() {
  const pages = useUi((s) => s.pages);
  const cur = useUi((s) => s.page);
  const prPages = pages.filter((p) => p.kind === "prinzip");
  const [choices, setChoices] = useState<AggregateChoice[]>([]);
  const [fromCat, setFromCat] = useState(false);
  const [products, setProducts] = useState<Product[]>([]);
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const nameSet = useRef(false);
  const [page, setPage] = useState(() => (prPages.some((p) => p.num === cur) ? String(cur) : ""));
  const [column, setColumn] = useState("1");
  const [anl, setAnl] = useState("");
  const [num, setNum] = useState("");
  const [numSet, setNumSet] = useState(false);
  const [params, setParams] = useState<Record<string, string>>({});
  const [product, setProduct] = useState("");
  const [def, setDef] = useState<AggregateDefaults | null>(null);
  const [err, setErr] = useState("");
  useEffect(() => {
    const pre = aggregatePreset;
    aggregatePreset = null;
    void plant.choices().then((c) => {
      setChoices(c.choices);
      setFromCat(c.from_catalog);
      setCode((pre && c.choices.find((x) => x.code === pre)?.code) || c.choices[0]?.code || "");
    }).catch((e) => setErr(msg(e)));
    void plant.catalog().then((c: CatalogOverview) => setProducts(c.products)).catch(() => undefined);
  }, []);
  const choice = choices.find((c) => c.code === code);
  const refPage = page ? parseInt(page, 10) : pages.some((p) => p.num === cur) ? cur : (pages[0]?.num ?? 0);
  // Vorschlag: Anlage und nächste freie Nummer hängen am Blatt und am Typ
  useEffect(() => {
    if (!choice) return;
    let alive = true;
    void plant.defaults(refPage, choice.code, choice.name).then((d) => {
      if (!alive) return;
      setDef(d);
      if (d) {
        setAnl(d.anl);
        if (!numSet) setNum(d.num);
      }
    }).catch((e) => alive && setErr(msg(e)));
    return () => {
      alive = false;
    };
  }, [choice, refPage, numSet]);
  useEffect(() => {
    if (!choice) return;
    if (!nameSet.current) setName(choice.name);
    setParams(Object.fromEntries(choice.params.map((p) => [p.key, p.default ?? ""])));
    setProduct("");
  }, [choice]);
  const mine = products.filter((p) => choice?.type_id && p.aggregate_type === choice.type_id);
  const col = parseInt(column, 10);
  const colBad = !!page && (isNaN(col) || col < 1 || (def ? col > def.columns : false));
  const numBad = num.trim() !== "" && !/^\d{1,4}$/.test(num.trim());
  const go = async () => {
    if (!choice) return;
    const parts = [`typ=${val(choice.type_id ?? choice.code)}`];
    if (name.trim()) parts.push(`name=${val(name)}`);
    if (!page && anl.trim()) parts.push(`anlage=${val(anl)}`);
    if (numSet && num.trim()) parts.push(`nummer=${num.trim()}`);
    for (const p of choice.params) if ((params[p.key] ?? "").trim()) parts.push(`param.${p.key}=${val(params[p.key])}`);
    if (product) parts.push(`produkt=${val(product)}`);
    if (page) parts.push(`blatt=${page}`, `spalte=${col}`);
    const r = await run("pr.aggregate", parts.join(";"));
    if (!r.ok) return setErr(r.message);
    closePanel();
  };
  return (
    <Modal
      title="Aggregat anlegen"
      hint={fromCat ? "Typ und Parameter kommen aus dem Katalog. Mit Blatt steht der Spaltentitel auf dem Prinzip-Blatt; ohne Blatt ändert sich nur das Anlagenmodell." : "Kein Katalog gefunden: es gilt die eingebaute Typliste (ohne Parameter und Produkte). Der Katalog legt Parameter, Datenpunkte und Produkte fest."}
      action={() => void go()}
      actionLabel="Anlegen"
      disabled={!choice || !def || colBad || numBad || (!page && !anl.trim())}
      error={err}
      onClose={closePanel}
    >
      <Row label="Typ">
        <select className="sg-input" value={code} onChange={(e) => { setCode(e.target.value); setNumSet(false); }} aria-label="Typ">
          {choices.map((c) => (
            <option key={`${c.code}${c.type_id ?? ""}`} value={c.code}>{c.code}, {c.name}</option>
          ))}
        </select>
      </Row>
      <Row label="Name"><input className="sg-input" autoFocus value={name} onChange={(e) => { setName(e.target.value); nameSet.current = true; }} aria-label="Name" /></Row>
      <Row label="Blatt">
        <select className="sg-input" value={page} onChange={(e) => { setPage(e.target.value); setNumSet(false); }} aria-label="Blatt">
          <option value="">Nur im Modell</option>
          {prPages.map((p) => (
            <option key={p.num} value={p.num}>{p.num}  {p.title}</option>
          ))}
        </select>
      </Row>
      {page && <Row label={`Spalte (1–${def?.columns ?? "?"})`}><input className="sg-input sg-mono" value={column} onChange={(e) => setColumn(e.target.value)} aria-label="Spalte" /></Row>}
      <Row label="Anlage"><input className="sg-input sg-mono" value={anl} disabled={!!page} title={page ? "Die Anlage ist die des Blatts" : undefined} onChange={(e) => setAnl(e.target.value)} aria-label="Anlage" /></Row>
      <Row label="Nummer"><input className="sg-input sg-mono" value={num} placeholder="nächste freie" onChange={(e) => { setNum(e.target.value); setNumSet(true); }} aria-label="Nummer" /></Row>
      {choice?.params.map((p) => (
        <Row key={p.key} label={p.unit ? `${p.label} (${p.unit})` : p.label}>
          {p.choices && p.choices.length > 0 ? (
            <select className="sg-input" value={params[p.key] ?? ""} onChange={(e) => setParams({ ...params, [p.key]: e.target.value })} aria-label={p.label}>
              {!p.default && <option value="">–</option>}
              {p.choices.map((c) => (
                <option key={c} value={c}>{c}</option>
              ))}
            </select>
          ) : (
            <input className="sg-input" value={params[p.key] ?? ""} onChange={(e) => setParams({ ...params, [p.key]: e.target.value })} aria-label={p.label} />
          )}
        </Row>
      ))}
      {mine.length > 0 && (
        <Row label="Produkt">
          <select className="sg-input" value={product} onChange={(e) => setProduct(e.target.value)} aria-label="Produkt">
            <option value="">Keines</option>
            {mine.map((p) => (
              <option key={p.id} value={p.id}>{p.maker} {p.typ}</option>
            ))}
          </select>
        </Row>
      )}
    </Modal>
  );
}

// ------------------------------------------------------------------ Abgleich (pr.reconcile)

function ReconcilePanel() {
  const [list, setList] = useState<ReconFinding[] | null>(null);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const load = useCallback(async () => {
    try {
      setList(await plant.findings());
    } catch (e) {
      setError(msg(e));
    }
  }, []);
  useEffect(() => void load(), [load]);
  const act = async (arg: string) => {
    setBusy(true);
    try {
      const r = await run("pr.reconcile", arg);
      setError(r.ok ? "" : r.message);
      setMessage(r.ok ? r.message : "");
      await load();
    } finally {
      setBusy(false);
    }
  };
  const warn = list?.filter((f) => f.severity === "warnung").length ?? 0;
  return (
    <Win
      title="Abgleich Prinzip ↔ Stromlauf ↔ Katalog"
      width={780}
      footer={
        <>
          <span className="sg-muted" style={{ marginRight: "auto" }}>{list ? `${warn} Warnungen, ${list.length - warn} Hinweise` : "Prüft …"}</span>
          <button type="button" className="sg-btn sg-btn--secondary" disabled={busy} onClick={() => void load()}>Neu prüfen</button>
          <button type="button" className="sg-btn sg-btn--secondary" disabled={busy} title="Alle Spaltentitel, die das Modell nicht kennt, ins Modell übernehmen" onClick={() => void act("aktion=alle_uebernehmen")}>Alle Titel übernehmen</button>
        </>
      }
    >
      <div style={{ minHeight: 240 }}>
        {list && list.length === 0 && <div className="sg-muted" style={{ padding: "12px var(--form-pad)" }}>Modell, Katalog und Schema stimmen überein.</div>}
        {list?.map((f, i) => (
          <div key={`${f.tag}${f.kind}${i}`} style={{ padding: "8px var(--form-pad)", borderBottom: "1px solid var(--line)" }}>
            <div style={{ display: "flex", gap: 8, alignItems: "baseline" }}>
              <b className="sg-mono">{f.tag}</b>
              <span style={{ fontWeight: f.severity === "warnung" ? 600 : 400 }}>{f.kind}</span>
              <span className="sg-muted">{f.severity === "warnung" ? "Warnung" : "Hinweis"}, Anlage {f.anl}</span>
              <span style={{ marginLeft: "auto", display: "flex", gap: 6 }}>
                {f.pages.map((p) => (
                  <button key={p} type="button" className="sg-btn sg-btn--secondary" title={`Zu Blatt ${p}`} onClick={() => goPage(p)}>Blatt {p}</button>
                ))}
              </span>
            </div>
            <div style={{ userSelect: "text", margin: "2px 0 6px" }}>{f.text}</div>
            {f.actions.length > 0 && (
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                {f.actions.map((a) => (
                  <button key={a.arg} type="button" className={`sg-btn ${a.primary ? "sg-btn--primary" : "sg-btn--secondary"}`} disabled={busy} onClick={() => void act(a.arg)}>{a.label}</button>
                ))}
              </div>
            )}
          </div>
        ))}
      </div>
      <Status message={message} error={error} />
    </Win>
  );
}

// ------------------------------------------------------------------ Datenpunkt (pr.datapoint)

function DatapointPanel() {
  const [info, setInfo] = useState<DpInfo | null>(null);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const load = useCallback(() => void plant.datapointInfo().then(setInfo).catch((e) => setError(msg(e))), []);
  useEffect(load, [load]);
  const act = async (a: "zeigen" | "ausblenden" | "umschalten") => {
    const r = await run("pr.datapoint", `aktion=${a}`);
    setError(r.ok ? "" : r.message);
    setMessage(r.ok ? r.message : "");
    load();
  };
  return (
    <Win
      title="Datenpunkte am Symbol"
      width={480}
      footer={
        <>
          <button type="button" className="sg-btn sg-btn--secondary" disabled={!info?.symbol || info.shown} onClick={() => void act("zeigen")}>Zeigen</button>
          <button type="button" className="sg-btn sg-btn--secondary" disabled={!info?.symbol || !info.shown} onClick={() => void act("ausblenden")}>Ausblenden</button>
          <button type="button" className="sg-btn sg-btn--primary" disabled={!info?.symbol} onClick={() => void act("umschalten")}>Umschalten</button>
        </>
      }
    >
      <div style={{ padding: "10px var(--form-pad)", lineHeight: "20px", minHeight: 120 }}>
        {!info?.symbol ? (
          <span className="sg-muted">Zuerst ein Symbol im Prinzipschema wählen, dann dieses Fenster öffnen. Die Soll-Datenpunkte kommen aus dem Katalogtyp des Aggregats.</span>
        ) : (
          <>
            <div>Symbol {info.symbol} auf Blatt {info.page}{info.aks ? <>, <span className="sg-mono">{info.aks}</span></> : <span className="sg-muted">, noch keine Beschriftung mit AKS</span>}</div>
            <div className="sg-muted">{info.shown ? "Die Datenpunkte stehen am Symbol." : "Am Symbol stehen keine Datenpunkte."}</div>
            {info.targets.length > 0 && (
              <table className="sg-table" style={{ marginTop: 8 }}>
                <tbody>
                  {info.targets.map(([k, t]) => (
                    <tr key={k}><td className="mono" style={{ width: 56 }}>{k}</td><td>{t}</td></tr>
                  ))}
                </tbody>
              </table>
            )}
          </>
        )}
      </div>
      <Status message={message} error={error} />
    </Win>
  );
}

// ------------------------------------------------------------------ Katalog (pr.catalog)

function CatalogPanel() {
  const [cat, setCat] = useState<CatalogOverview | null>(null);
  const [q, setQ] = useState("");
  const [tab, setTab] = useState<"typen" | "produkte">("typen");
  const [open, setOpen] = useState("");
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const load = useCallback(() => void plant.catalog().then(setCat).catch((e) => setError(msg(e))), []);
  useEffect(load, [load]);
  const start = async () => {
    const r = await execKernel("pr.catalog", "aktion=startkatalog");
    setError(r.ok ? "" : r.message);
    setMessage(r.ok ? r.message : "");
    load();
  };
  const types = useMemo(() => (cat?.types ?? []).filter((t) => matches(q, `${t.code} ${t.name} ${t.category ?? ""} ${t.trades.join(" ")} ${t.note ?? ""} ${t.params.map((p) => p.label).join(" ")} ${t.datapoints.map((d) => d.text).join(" ")}`)), [cat, q]);
  const products = useMemo(() => (cat?.products ?? []).filter((p) => matches(q, `${p.maker} ${p.typ} ${p.article_no ?? ""} ${p.supplier ?? ""} ${p.etim ?? ""} ${p.aggregate_type}`)), [cat, q]);
  const typeOf = (id: string) => cat?.types.find((t) => t.id === id);
  const empty = !!cat && cat.types.length === 0 && cat.products.length === 0;
  return (
    <Win
      title="Katalog"
      width={820}
      footer={
        <>
          <span className="sg-muted sg-mono" style={{ marginRight: "auto", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", minWidth: 0, flex: 1 }} title={cat?.dir}>{cat?.dir}</span>
          <button type="button" className="sg-btn sg-btn--secondary" onClick={load}>Aktualisieren</button>
        </>
      }
    >
      <div style={{ display: "flex", gap: 12, alignItems: "center", padding: "8px var(--form-pad)", position: "sticky", top: 0, background: "var(--surface-raised)", zIndex: 1, borderBottom: "1px solid var(--line)" }}>
        <input className="sg-input" style={{ flex: 1 }} autoFocus value={q} placeholder="Suchen: Wörter in beliebiger Reihenfolge" aria-label="Suche im Katalog" onChange={(e) => setQ(e.target.value)} />
        <div className="sg-seg" role="tablist">
          <button type="button" role="tab" aria-selected={tab === "typen"} className={`sg-btn ${tab === "typen" ? "sg-btn--primary" : "sg-btn--secondary"}`} onClick={() => setTab("typen")}>Aggregattypen {types.length}</button>
          <button type="button" role="tab" aria-selected={tab === "produkte"} className={`sg-btn ${tab === "produkte" ? "sg-btn--primary" : "sg-btn--secondary"}`} onClick={() => setTab("produkte")}>Produkte {products.length}</button>
        </div>
      </div>
      {cat?.offline && <div className="sg-muted" style={{ padding: "6px var(--form-pad)" }}>Der Katalogordner ist nicht erreichbar: lokale Kopie vom {cat.offline}, nur lesbar.</div>}
      {cat && cat.problems.length > 0 && <div className="sg-muted" style={{ padding: "6px var(--form-pad)" }}>{cat.problems.length} Datei(en) nicht lesbar: {cat.problems.slice(0, 3).join("; ")}</div>}
      {empty && (
        <div style={{ padding: "16px" }}>
          <div className="sg-muted" style={{ marginBottom: 8 }}>{cat?.exists ? "Der Katalog ist leer." : "Es gibt noch keinen Katalog."} Der Startkatalog legt die 18 Aggregattypen als Entwurf an.</div>
          <button type="button" className="sg-btn sg-btn--primary" onClick={() => void start()}>Startkatalog anlegen</button>
        </div>
      )}
      {!empty && tab === "typen" && (
        <table className="sg-table">
          <thead>
            <tr><th style={{ width: 56 }}>Code</th><th>Name</th><th style={{ width: 110 }}>Gewerke</th><th style={{ width: 100 }}>Status</th><th style={{ width: 52 }}>Stand</th></tr>
          </thead>
          <tbody>
            {types.flatMap((t) => {
              const rows = [
                <tr key={t.id} style={{ cursor: "pointer" }} onClick={() => setOpen(open === t.id ? "" : t.id)}>
                  <td className="mono">{t.code}</td><td>{t.name}</td><td className="sg-muted">{t.trades.join(", ")}</td><td className="sg-muted">{STATUS[t.status]}</td><td className="mono sg-muted">{t.version}</td>
                </tr>,
              ];
              if (open === t.id)
                rows.push(
                  <tr key={t.id + "d"}>
                    <td colSpan={5} style={{ height: "auto", padding: "8px var(--form-pad)", whiteSpace: "normal" }}>
                      {t.note && <div style={{ marginBottom: 6 }}>{t.note}</div>}
                      {t.params.length > 0 && (
                        <div style={{ marginBottom: 6 }}>
                          <b>Parameter</b>
                          {t.params.map((p) => (
                            <div key={p.key} className="sg-muted">{p.label}{p.unit ? ` (${p.unit})` : ""}: {p.choices && p.choices.length ? p.choices.join(", ") : "freie Eingabe"}{p.default ? `, Vorgabe ${p.default}` : ""}</div>
                          ))}
                        </div>
                      )}
                      {t.datapoints.length > 0 && (
                        <div style={{ marginBottom: 6 }}>
                          <b>Soll-Datenpunkte</b>
                          {t.datapoints.map((d, i) => (
                            <div key={i} className="sg-muted"><span className="sg-mono">{d.function} {d.channel}</span>, {FUNCTION[d.function]}: {d.text}{d.required ? ", erforderlich" : ""}</div>
                          ))}
                        </div>
                      )}
                      <button type="button" className="sg-btn sg-btn--secondary" disabled={t.status === "deprecated"} title={t.status === "deprecated" ? "Abgekündigte Typen sind für neue Aggregate gesperrt" : undefined} onClick={() => { aggregatePreset = t.code; openPanel("pr.aggregate"); }}>Als Aggregat anlegen</button>
                    </td>
                  </tr>,
                );
              return rows;
            })}
          </tbody>
        </table>
      )}
      {!empty && tab === "produkte" && (
        <table className="sg-table">
          <thead>
            <tr><th style={{ width: 150 }}>Hersteller</th><th>Typ</th><th style={{ width: 130 }}>Artikel</th><th style={{ width: 150 }}>Aggregattyp</th><th style={{ width: 100 }}>Status</th></tr>
          </thead>
          <tbody>
            {products.map((p) => (
              <tr key={p.id}>
                <td>{p.maker}</td><td>{p.typ}</td><td className="mono sg-muted">{p.article_no}</td>
                <td className="sg-muted">{typeOf(p.aggregate_type) ? `${typeOf(p.aggregate_type)!.code} ${typeOf(p.aggregate_type)!.name}` : p.aggregate_type}</td>
                <td className="sg-muted">{STATUS[p.status]}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {!empty && cat && ((tab === "typen" && types.length === 0) || (tab === "produkte" && products.length === 0)) && <div className="sg-muted" style={{ padding: "12px var(--form-pad)" }}>Keine Treffer.</div>}
      <Status message={message} error={error} />
    </Win>
  );
}

// ------------------------------------------------------------------ Rohr (pr.pipe): Medium wählen

function PipePanel() {
  const [media, setMedia] = useState<MediumInfo[] | null>(null);
  const [pick, setPick] = useState("");
  const [arrow, setArrow] = useState("");
  const [label, setLabel] = useState(false);
  const [err, setErr] = useState("");
  useEffect(() => {
    void plant.media().then(setMedia).catch((e) => setErr(msg(e)));
  }, []);
  const go = async (name = pick) => {
    const parts = [`medium=${val(name)}`];
    if (name && arrow) parts.push(`pfeil=${arrow}`);
    if (name && label) parts.push("kuerzel=ja");
    const r = await execKernel("pr.pipe", parts.join(";"));
    if (!r.ok) return setErr(r.message);
    closePanel();
  };
  const groups = [...new Set((media ?? []).map((m) => m.group))];
  const sample = (m: MediumInfo) => <span style={{ width: 28, flex: "none", borderTop: `${Math.max(2, Math.min(4, m.size))}px ${m.dash && m.dash !== "solid" ? "dashed" : "solid"} ${m.color}` }} aria-hidden />;
  return (
    <Modal title="Rohr zeichnen" hint="Medium wählen, dann Anfang und Ende klicken (Esc beendet)." action={() => void go()} actionLabel="Starten" error={err} onClose={closePanel}>
      <div style={{ maxHeight: 280, overflow: "auto" }}>
        <button type="button" className={`sg-mi${pick === "" ? " is-checked is-hover" : ""}`} style={{ width: "100%", textAlign: "left" }} onClick={() => { setPick(""); setLabel(false); setArrow(""); }} onDoubleClick={() => void go("")}>
          <span /><span>Gewöhnliche Leitung</span>
        </button>
        {groups.map((g) => (
          <div key={g}>
            <Section>{g}</Section>
            {media!.filter((m) => m.group === g).map((m) => (
              <button key={m.index} type="button" className={`sg-mi${pick === m.name ? " is-checked is-hover" : ""}`} style={{ width: "100%", textAlign: "left" }} onClick={() => setPick(m.name)} onDoubleClick={() => void go(m.name)}>
                {sample(m)}<span>{m.name}</span><small className="sg-mono">{m.short}</small>
              </button>
            ))}
          </div>
        ))}
      </div>
      <Row label="Fliesspfeil">
        <select className="sg-input" value={arrow} disabled={!pick} onChange={(e) => setArrow(e.target.value)} aria-label="Fliesspfeil">
          <option value="">Keiner</option>
          <option value="vor">Vorwärts (Anfang → Ende)</option>
          <option value="rueck">Rückwärts (Ende → Anfang)</option>
        </select>
      </Row>
      <Row label="Kürzel"><label className="sg-cb"><input type="checkbox" checked={label} disabled={!pick} onChange={(e) => setLabel(e.target.checked)} /> Kürzel des Mediums neben das Rohr schreiben</label></Row>
    </Modal>
  );
}

// ------------------------------------------------------------------ Eintrag in die Fenstertabelle

export const IO_PRINCIPLE_PANELS = {
  "io.module": ModulePanel,
  "io.assign": AssignPanel,
  "io.sheets": SheetsPanel,
  "io.excel": ExcelPanel,
  "pr.aggregate": AggregatePanel,
  "pr.reconcile": ReconcilePanel,
  "pr.datapoint": DatapointPanel,
  "pr.catalog": CatalogPanel,
  "pr.pipe": PipePanel,
};
