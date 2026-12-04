// SPS-Reiter (docs/sps-plan.md): Steuerung (Stationen, Steckplätze, Kanäle), SPS-Katalog (Herstellermodule suchen und
// ziehen), SPS-Datenpunkte (Datenpunkte des Anlagenmodells auf Kanäle ziehen, automatisch belegen), SPS-Prüfung (Befunde).
// Alles Schreiben geht über den Kern (`plc.*`): er lehnt falsche Zuweisungen ab und meldet warum.

import { ArrowsClockwise, CaretDown, CaretRight, Crosshair, Info, MagnifyingGlass, Square, Warning, WarningOctagon } from "@phosphor-icons/react";
import { useEffect, useMemo, useState } from "react";
import { argVal, plc, type ChannelView, type DemandView, type IoClass, type ModuleSummary, type ModuleType, type ModuleView, type PlcOverview, type PlcSelection, type Severity, type SlotView, type StationView } from "../ipc_plc";
import { useUi } from "../state";
import { takeGoto } from "../commands/edit";
import { startDrag, type Payload } from "./drag";
import { plcStore, refresh, run, toggleOpen, usePlc } from "./store";
import "./plc.css";

const SEV_LABEL: Record<Severity, string> = { fehler: "Fehler", warnung: "Warnung", hinweis: "Hinweis" };

function SevIcon({ s }: { s: Severity | null }) {
  if (!s) return null;
  const a = { size: 14, "aria-label": SEV_LABEL[s] } as const;
  if (s === "fehler") return <WarningOctagon {...a} weight="fill" className="plc-icon-err" />;
  if (s === "warnung") return <Warning {...a} className="plc-icon" />;
  return <Info {...a} className="plc-icon" />;
}

/** Holt die Übersicht beim Öffnen und wenn das Fenster den Fokus bekommt (gelöste Fenster, Änderungen anderswo). */
function useOverview() {
  useEffect(() => {
    void refresh();
    const f = () => void refresh();
    window.addEventListener("focus", f);
    return () => window.removeEventListener("focus", f);
  }, []);
  return usePlc((s) => s.ov);
}

function Note() {
  const note = usePlc((s) => s.note);
  const error = usePlc((s) => s.error);
  if (error) return <div className="plc-note is-error">{error}</div>;
  if (!note) return null;
  return (
    <div className={`plc-note${note.ok ? "" : " is-error"}`} role="status">
      {note.text}
    </div>
  );
}

/** Ablegen: Modul auf Steckplatz oder Station, Datenpunkt auf Kanal. */
function onDrop(t: HTMLElement, p: Payload) {
  const st = t.dataset.station ?? "";
  if (p.kind === "module") {
    const slot = t.dataset.plcDrop === "slot" ? `;steckplatz=${t.dataset.slot}` : "";
    void run("plc.module", `aktion=stecken;station=${st}${slot};typ=${argVal(p.typ)}`);
  } else {
    void run("plc.assign", `station=${st};steckplatz=${t.dataset.slot};kanal=${argVal(t.dataset.channel ?? "")};dp=${argVal(p.dp)}`);
  }
}

// ------------------------------------------------------------------ SPS (Karten wie Geräte)
// Bedienung: Karte suchen, Treffer anklicken = steckt (Klick ins Blatt zeichnet sie). Kanal-Box im Blatt wählen, Kanal
// anklicken = zugewiesen. Keine Erklärtexte im Reiter: Zustand zeigt sich an den Zeilen (Lage, frei, gewählt).

/** Station, Kartenübersicht oder Kanal-Box an den Zeiger hängen; der Klick ins Blatt setzt das Symbol. */
function placeSymbol(st: StationView, slot?: number, channel?: string) {
  void run("plc.place", `station=${st.id}${slot != null ? `;steckplatz=${slot}` : ""}${channel ? `;kanal=${argVal(channel)}` : ""}`);
}

const PLACEABLE = new Set(["cpu", "ea", "komm", "speicher", "rio"]);

/** Suchfeld: Treffer anklicken steckt die Karte in die Station und hängt ihre Übersicht an den Zeiger. */
function CardSearch({ ov }: { ov: PlcOverview }) {
  const sel = usePlc((s) => s.sel);
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<ModuleSummary[]>([]);
  const [hi, setHi] = useState(0);
  const st = ov.stations.find((s) => s.id === sel && !s.rio) ?? ov.stations.find((s) => !s.rio);
  useEffect(() => {
    if (!q.trim()) {
      setHits([]);
      return;
    }
    // alle Familien: eine CPU ist eine neue SPS, eine Karte kommt in die passende (der Kern sagt, wenn keine passt)
    const t = setTimeout(() => void plc.catalog({ query: q }).then((h) => setHits(h.filter((m) => PLACEABLE.has(m.kind)).slice(0, 12))), 80);
    return () => clearTimeout(t);
  }, [q]);
  useEffect(() => setHi(0), [hits]);
  const take = (m: ModuleSummary) => {
    setQ("");
    void run("plc.card", `typ=${argVal(m.typ)}${st && m.kind !== "rio" && m.kind !== "cpu" ? `;station=${st.id}` : ""}`);
  };
  return (
    <div className="sps-search">
      <div className="sps-search-row">
        <MagnifyingGlass size={14} className="sg-muted" />
        <input
          className="sg-input"
          placeholder="Karte"
          aria-label="Karte suchen und stecken"
          value={q}
          onChange={(e) => setQ(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") {
              e.preventDefault();
              setHi((h) => Math.min(h + 1, hits.length - 1));
            } else if (e.key === "ArrowUp") {
              e.preventDefault();
              setHi((h) => Math.max(h - 1, 0));
            } else if (e.key === "Enter" && hits[hi]) take(hits[hi]);
            else if (e.key === "Escape") setQ("");
          }}
        />
      </div>
      {hits.length > 0 && (
        <div className="sps-hits" role="listbox">
          {hits.map((m, i) => (
            <div key={m.typ} role="option" aria-selected={i === hi} className={`sps-hit${i === hi ? " is-hi" : ""}`} title={m.title} onMouseEnter={() => setHi(i)} onClick={() => take(m)}>
              <span className="sg-mono">{m.typ}</span>
              <span className="sps-ell">{m.summary || m.title}</span>
              {m.kind === "rio" ? <span className="sg-muted">E-Line</span> : m.kind === "cpu" ? <span className="sg-muted">SPS</span> : <span />}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export function PlcStations() {
  const ov = useOverview();
  // Auswahl im Blatt geändert (die Meldung ändert sich mit jedem Klick): das gewählte SPS-Symbol neu lesen
  const selection = useUi((s) => s.selection);
  const selPage = useUi((s) => s.selectionPage);
  const message = useUi((s) => s.message);
  useEffect(() => void refresh(), [selection, selPage, message]);
  if (!ov) return <Note />;
  const box = ov.selected?.role === "kanal" ? ov.selected : null;
  const go = async (sym: number) => {
    if (await run("plc.select", `sym=${sym}`)) await takeGoto();
  };
  return (
    <>
      <CardSearch ov={ov} />
      {ov.loose
        .filter((b) => b.card)
        .map((b) => (
          <div key={b.sym} className="sps-card is-loose" title="Steckt in keiner SPS. Rechtsklick auf die Karte: In SPS stecken" onClick={() => void go(b.sym)}>
            <Warning size={12} className="plc-icon" />
            <span className="sg-mono sps-tag">{b.tag}</span>
            <span className="sps-ell">
              <span className="sg-mono">{b.typ}</span> <span className="sg-muted">{b.why}</span>
            </span>
            <span />
            <span />
            <span className="sg-mono sg-muted sps-at">/{b.lage}</span>
            <span />
          </div>
        ))}
      {(ov.loose.some((b) => !b.card) || ov.on_principle.length > 0) && (
        <div className="sps-chips">
          {ov.loose
            .filter((b) => !b.card)
            .map((b) => (
              <button key={b.sym} type="button" className="sps-chip" title="Kanal-Box ohne Kanal (Rechtsklick: Kanal)" onClick={() => void go(b.sym)}>
                <Square size={12} /> /{b.lage}
              </button>
            ))}
          {ov.on_principle.map((p) => (
            <span key={p} className="sps-chip is-warn" title="Prinzipschema: SPS-Symbole hier sind keine Geräte">
              <Warning size={12} /> {p}
            </span>
          ))}
        </div>
      )}
      {ov.stations.map((st) => (
        <Station key={st.id} st={st} box={box} />
      ))}
      <div className="sps-foot">
        <span className="sps-ell">
          {ov.errors > 0 && (
            <span title={`${ov.errors} Fehler`}>
              <WarningOctagon size={14} className="plc-icon-err" /> {ov.errors}
            </span>
          )}
          {ov.warnings > 0 && (
            <span title={`${ov.warnings} Warnungen`}>
              {" "}
              <Warning size={14} className="plc-icon" /> {ov.warnings}
            </span>
          )}
        </span>
        <button type="button" className="sg-btn sg-btn--icon" aria-label="SPS-Symbole nachführen" title="Nachführen" onClick={() => void run("plc.refresh", "")}>
          <ArrowsClockwise size={14} />
        </button>
      </div>
      <Note />
    </>
  );
}

/** Wo ein Symbol gezeichnet ist, sonst der Knopf zum Setzen. */
function Drawn({ at, label, onPlace }: { at: string; label: string; onPlace: () => void }) {
  // Schema mit Kartenblättern: Boxen und Karten entstehen dort, nicht mit den alten Symbolen
  const native = useOverview()?.native ?? false;
  if (!at && native) return <span />;
  if (at)
    return (
      <span className="sg-mono sg-muted sps-at" title={label}>
        /{at}
      </span>
    );
  return (
    <button
      type="button"
      className="sg-btn sg-btn--icon"
      aria-label={label}
      title={label}
      onClick={(e) => {
        e.stopPropagation();
        onPlace();
      }}
    >
      <Crosshair size={14} />
    </button>
  );
}

function Station({ st, box }: { st: StationView; box: PlcSelection | null }) {
  const sel = usePlc((s) => s.sel);
  const cards = st.slots.filter((s) => s.module);
  return (
    <div className={`sps-station${st.id === sel ? " is-selected" : ""}`} onClick={() => plcStore.set({ sel: st.id })}>
      <div className="sps-st" title={st.usage.map(([c, u, k]) => `${c} ${u}/${k}`).join(", ")}>
        <span className="sg-mono sps-tag">{st.tag}</span>
        <span className="sg-mono sps-ell" title="CPU wechseln: im Schema das Symbol tauschen">
          {st.head.typ}
        </span>
        <span />
        <SevIcon s={st.state} />
        {!st.rio ? <Drawn at={st.drawn} label={`Station ${st.tag} zeichnen`} onPlace={() => placeSymbol(st)} /> : <span />}
        <span />
      </div>
      {st.rio ? <Card st={st} s={st.slots[0]} box={box} /> : cards.map((s) => <Card key={s.slot} st={st} s={s} box={box} />)}
    </div>
  );
}

function Card({ st, s, box }: { st: StationView; s: SlotView | undefined; box: PlcSelection | null }) {
  const key = `${st.id}:${s?.slot ?? 0}`;
  const toggled = usePlc((x) => x.open.has(key));
  const m = s?.module;
  if (!s || !m) return null;
  // eine Kanal-Box ist gewählt: alle Kanäle zeigen, ein Klick weist zu
  const open = box ? !toggled : toggled;
  const used = m.channels.filter((c) => c.uses.length > 0 || c.drawn).length;
  return (
    <>
      <div className="sps-card" title={`${m.info.title}\nSteckplatz ${s.slot}${s.base != null ? `, Basisadresse ${s.base}` : ""}`} onClick={() => toggleOpen(key)}>
        {open ? <CaretDown size={12} /> : <CaretRight size={12} />}
        <span className="sg-mono sps-tag">{m.tag}</span>
        <span className="sps-ell">
          <span className="sg-mono">{m.info.typ}</span> <span className="sg-muted">{m.info.summary}</span>
        </span>
        {m.channels.length > 0 ? (
          <span className="sg-muted sps-count">
            {used}/{m.channels.length}
          </span>
        ) : (
          <span />
        )}
        <SevIcon s={s.state} />
        <Drawn at={m.drawn} label={`${m.tag} zeichnen`} onPlace={() => placeSymbol(st, s.slot)} />
        <span />
      </div>
      {open && !box && <ModuleExtras st={st} slot={s.slot} m={m} />}
      {open && m.channels.map((c) => <Channel key={c.name} st={st} slot={s.slot} tag={m.tag} c={c} box={box} />)}
    </>
  );
}

function Channel({ st, slot, tag, c, box }: { st: StationView; slot: number; tag: string; c: ChannelView; box: PlcSelection | null }) {
  const u = c.uses[0];
  const terms = c.terminals.map((t) => t.id).join(", ");
  const current = !!box && box.tag === tag && box.channel === c.name;
  // nur Kanäle, die zur gewählten Box passen (DI auf Eingänge, DO auf Ausgänge) und noch frei sind
  const fits = !!box && box.choices.some((x) => x.fits && x.card === tag && x.channel === c.name);
  const take = box && fits && !current && !c.drawn;
  const assign = () => void run("plc.link", `station=${st.id};steckplatz=${slot};kanal=${argVal(c.name)}`);
  return (
    <div
      className={`sps-ch${current ? " is-current" : ""}${take ? " is-target" : ""}`}
      data-plc-drop="channel"
      data-station={st.id}
      data-slot={slot}
      data-channel={c.name}
      data-kind={c.kind}
      title={`${c.kind}, Klemme ${terms || "?"}${c.address != null ? `, Adresse ${c.address}` : ""}${u?.text ? `\n${u.text}` : ""}`}
      onClick={take ? assign : undefined}
    >
      <span className="sg-mono">{c.name}</span>
      <span className="sg-mono sg-muted sps-ell">{terms}</span>
      {c.options.length > 0 && !box ? (
        <select
          className="plc-select"
          aria-label={`Stellung ${c.name}`}
          value={c.setting ?? ""}
          onClick={(e) => e.stopPropagation()}
          onChange={(e) => void run("plc.config", `station=${st.id};steckplatz=${slot};kanal=${c.name};stellung=${argVal(e.target.value)}`)}
        >
          <option value="">–</option>
          {c.options.map((o) => (
            <option key={o.key} value={o.key} title={o.detail || undefined}>
              {o.key}
            </option>
          ))}
        </select>
      ) : (
        <span />
      )}
      <span className={`sps-ell${u ? " sg-mono" : " sg-muted"}`}>{u ? u.text || u.dp : ""}</span>
      <SevIcon s={c.state} />
      {c.drawn ? (
        <span className="sg-mono sg-muted sps-at">/{c.drawn}</span>
      ) : box ? (
        <span />
      ) : (
        <Drawn at="" label={`${c.name} zeichnen`} onPlace={() => placeSymbol(st, slot, c.name)} />
      )}
    </div>
  );
}

/** Einstellungen des Moduls (Schalter, Brücken, Zusatzmodul, Protokoll) und Kommunikationsports mit Klemmen. */
function ModuleExtras({ st, slot, m }: { st: StationView; slot: number; m: ModuleView }) {
  if (m.settings.length === 0 && m.ports.length === 0) return null;
  const set = (key: string, value: string) => void run("plc.setting", `station=${st.id};steckplatz=${slot};name=${argVal(key)};wert=${argVal(value)}`);
  return (
    <>
      {m.settings.map((x) => {
        const missing = x.required && !x.value && !x.default;
        return (
          <div key={x.key} className="plc-ch" title={[x.note, x.default ? `Vorgabe: ${x.default}` : ""].filter(Boolean).join("\n")}>
            <span className="use">{x.label}</span>
            {x.values.length > 0 ? (
              <select className="plc-select" style={{ width: 150 }} aria-label={x.label} value={x.value ?? ""} onChange={(e) => set(x.key, e.target.value)}>
                <option value="">{x.default ? `Vorgabe (${x.default})` : "–"}</option>
                {x.values.map((v) => (
                  <option key={v} value={v}>
                    {v}
                  </option>
                ))}
              </select>
            ) : (
              <input className="sg-input sg-mono" style={{ width: 70 }} aria-label={x.label} defaultValue={x.value ?? ""} onBlur={(e) => e.target.value !== (x.value ?? "") && set(x.key, e.target.value)} />
            )}
            <SevIcon s={missing ? "warnung" : null} />
          </div>
        );
      })}
      {m.ports.map((p) => (
        <div key={p.name} className="plc-ch" title={p.terminals.map((t) => `${t.id}: ${t.label}`).join("\n")}>
          <span className="name">{p.name}</span>
          <span className="use">
            {p.protocol}
            {p.logical && <span className="sg-muted"> ({p.logical})</span>}
          </span>
          <span className="sg-mono sg-muted" style={{ flex: "none" }}>
            {p.terminals
              .filter((t) => t.label !== "nc")
              .map((t) => `${t.id.replace(/^X\d\./, "")} ${t.label}`)
              .join(", ")}
          </span>
        </div>
      ))}
    </>
  );
}

// ------------------------------------------------------------------ SPS-Katalog

const CLASSES: IoClass[] = ["DI", "DO", "AI", "AO"];
const SLOTTED = new Set(["ea", "komm", "speicher"]);

export function PlcCatalog() {
  const ov = useOverview();
  const sel = usePlc((s) => s.sel);
  const station = ov?.stations.find((s) => s.id === sel) ?? null;
  const [q, setQ] = useState("");
  const [cls, setCls] = useState<IoClass | "">("");
  const [fit, setFit] = useState(true);
  const [old, setOld] = useState(false);
  const [hits, setHits] = useState<ModuleSummary[]>([]);
  const [pick, setPick] = useState<string>("");
  const family = fit && station && !station.rio ? station.family : undefined;
  useEffect(() => {
    const t = setTimeout(() => void plc.catalog({ query: q, family, class: cls || undefined, withOld: old }).then((h) => setHits(family ? h.filter((m) => m.kind === "ea" || m.kind === "komm" || m.kind === "speicher") : h)), 80);
    return () => clearTimeout(t);
  }, [q, family, cls, old]);
  const insert = (typ: string) => station && void run("plc.module", `aktion=stecken;station=${station.id};typ=${argVal(typ)}`);
  return (
    <>
      <div className="plc-bar">
        <input className="sg-input plc-full" placeholder="Suchen: 8 ai pt1000, W340, Relais …" aria-label="Module suchen" value={q} onChange={(e) => setQ(e.target.value)} />
        <select className="plc-select" aria-label="Klasse" value={cls} onChange={(e) => setCls(e.target.value as IoClass | "")}>
          <option value="">alle</option>
          {CLASSES.map((c) => (
            <option key={c} value={c}>
              {c}
            </option>
          ))}
        </select>
        <label className="sg-cb sg-muted">
          <input type="checkbox" checked={fit} onChange={(e) => setFit(e.target.checked)} /> passend zu {station?.tag ?? "Station"}
        </label>
        <label className="sg-cb sg-muted">
          <input type="checkbox" checked={old} onChange={(e) => setOld(e.target.checked)} /> abgekündigte
        </label>
      </div>
      {hits.map((m) => (
        <div
          key={m.typ}
          className={`plc-item${pick === m.typ ? " is-selected" : ""}`}
          role="button"
          title={`${m.title}\n${m.lifecycle}\nQuelle: ${m.source}\nAuf einen freien Steckplatz ziehen, Doppelklick steckt in die gewählte Station`}
          onPointerDown={(e) => SLOTTED.has(m.kind) && startDrag(e, { kind: "module", typ: m.typ, label: m.typ }, onDrop)}
          onClick={() => setPick(pick === m.typ ? "" : m.typ)}
          onDoubleClick={() => SLOTTED.has(m.kind) && insert(m.typ)}
        >
          <span className="typ">{m.typ}</span>
          <span className="label">{m.summary || m.title}</span>
          {m.lifecycle !== "aktiv" && <span className="end">{m.lifecycle}</span>}
          {!m.checked && <span className="plc-draft">Entwurf</span>}
        </div>
      ))}
      {hits.length === 0 && <div className="sg-muted" style={{ padding: 12 }}>Kein Modul gefunden.</div>}
      {pick && <ModuleDetail typ={pick} onInsert={station && !station.rio ? () => insert(pick) : undefined} />}
      <Note />
    </>
  );
}

function ModuleDetail({ typ, onInsert }: { typ: string; onInsert?: () => void }) {
  const [m, setM] = useState<ModuleType | null>(null);
  useEffect(() => {
    void plc.module(typ).then(setM);
  }, [typ]);
  if (!m) return null;
  const src = m.source;
  return (
    <div className="plc-detail">
      <h4>
        {m.typ}: {m.title}
      </h4>
      <div className="meta">
        {m.maker}. Quelle: {src.doc} {src.rev} {src.date && `(${src.date})`}
        {src.page && `, S. ${src.page}`}
        {src.title && `, ${src.title}`}
        {src.url && (
          <>
            <br />
            <span className="sg-mono" style={{ userSelect: "text", wordBreak: "break-all" }}>
              {src.url}
            </span>
          </>
        )}
      </div>
      {m.connector && <div className="meta">Stecker: {m.connector}</div>}
      {m.incomplete && <div className="meta">Unvollständig: {m.incomplete}</div>}
      {m.terminals.length > 0 && (
        <div className="plc-terms" aria-label="Klemmenbelegung">
          {m.terminals.map((t) => (
            <span key={t.id}>
              <b>{t.id}</b>
              {t.label}
            </span>
          ))}
        </div>
      )}
      {(m.bus_5v != null || m.bus_vplus != null) && (
        <div className="meta">
          Busstrom: {m.bus_5v ?? "?"} mA an +5 V, {m.bus_vplus ?? "?"} mA an V+
        </div>
      )}
      {m.notes.map((n, i) => (
        <div key={i} className="meta">
          {n}
        </div>
      ))}
      {onInsert && SLOTTED.has(m.kind) && (
        <button type="button" className="sg-btn sg-btn--secondary" onClick={onInsert}>
          In gewählte Station stecken
        </button>
      )}
    </div>
  );
}

// ------------------------------------------------------------------ SPS-Datenpunkte

export function PlcDemands() {
  const ov = useOverview();
  const sel = usePlc((s) => s.sel);
  const [q, setQ] = useState("");
  const [onlyOpen, setOnlyOpen] = useState(true);
  const [reserve, setReserve] = useState("10");
  const rows = useMemo(() => {
    const n = q.trim().toLowerCase();
    return (ov?.demands ?? []).filter((d) => (!onlyOpen || !d.placed) && (!n || `${d.dp} ${d.device} ${d.text} ${d.class}`.toLowerCase().includes(n)));
  }, [ov, q, onlyOpen]);
  if (!ov) return <Note />;
  const station = ov.stations.find((s) => s.id === sel);
  const open = ov.demands.filter((d) => !d.placed).length;
  return (
    <>
      <div className="plc-bar">
        <input className="sg-input" style={{ width: 220 }} placeholder="Filtern …" aria-label="Datenpunkte filtern" value={q} onChange={(e) => setQ(e.target.value)} />
        <label className="sg-cb sg-muted">
          <input type="checkbox" checked={onlyOpen} onChange={(e) => setOnlyOpen(e.target.checked)} /> nur ohne Kanal
        </label>
        <span className="grow sg-muted">
          {open} von {ov.demands.length} ohne Kanal
        </span>
        <label className="sg-muted" htmlFor="plc-res">
          Reserve %
        </label>
        <input id="plc-res" className="sg-input sg-mono" style={{ width: 48 }} inputMode="numeric" value={reserve} onChange={(e) => setReserve(e.target.value)} />
        <button type="button" className="sg-btn sg-btn--primary" disabled={!station || open === 0} onClick={() => station && void run("plc.auto", `station=${station.id};reserve=${argVal(reserve)}`)}>
          Automatisch belegen{station ? ` (${station.tag})` : ""}
        </button>
      </div>
      {ov.demands.length === 0 ? (
        <div className="sg-muted" style={{ padding: 12, lineHeight: "18px" }}>
          Das Anlagenmodell hat keine Datenpunkte. Aggregate im Prinzipschema oder aus dem Katalog anlegen; ihre Datenpunkte erscheinen hier und lassen sich auf Kanäle ziehen.
        </div>
      ) : (
        <table className="sg-table plc-table">
          <thead>
            <tr>
              <th>Datenpunkt</th>
              <th>Gerät</th>
              <th style={{ width: 44 }}>Klasse</th>
              <th style={{ width: 80 }}>Signal</th>
              <th>Text</th>
              <th>Kanal</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((d: DemandView) => (
              <tr key={d.dp}>
                <td className="mono drag" title="Auf einen Kanal im Reiter „Steuerung“ ziehen" onPointerDown={(e) => startDrag(e, { kind: "dp", dp: d.dp, cls: d.class, label: `${d.dp} ${d.class}` }, onDrop)}>
                  {d.dp}
                </td>
                <td className="mono sg-muted">{d.device}</td>
                <td className="mono">{d.class}</td>
                <td className="sg-muted">{d.signal ?? "–"}</td>
                <td>{d.text}</td>
                <td className="mono sg-muted">{d.placed ?? "offen"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <Note />
    </>
  );
}

// ------------------------------------------------------------------ E/A-Belegung (Tabelle)

interface AssignRow {
  st: StationView;
  slot: number;
  m: ModuleView;
  c: ChannelView;
}

/** Ein bearbeitbares Feld: Enter oder Verlassen übernimmt, Esc verwirft, Enter springt eine Zeile weiter (Umschalt: zurück). */
function Cell({ value, col, row, placeholder, onCommit }: { value: string; col: string; row: string; placeholder?: string; onCommit: (v: string) => void }) {
  return (
    <input
      key={value}
      className="sps-cell"
      defaultValue={value}
      placeholder={placeholder}
      data-col={col}
      data-row={row}
      aria-label={`${col} ${row}`}
      onBlur={(e) => {
        const v = e.target.value.trim();
        if (v !== value) onCommit(v);
      }}
      onKeyDown={(e) => {
        const el = e.currentTarget;
        if (e.key === "Escape") {
          el.value = value;
          el.blur();
        } else if (e.key === "Enter" || e.key === "ArrowDown" || e.key === "ArrowUp") {
          e.preventDefault();
          const all = [...document.querySelectorAll<HTMLInputElement>(`.sps-table input[data-col="${col}"]`)];
          const i = all.indexOf(el) + (e.key === "ArrowUp" || (e.key === "Enter" && e.shiftKey) ? -1 : 1);
          el.blur();
          all[i]?.focus();
          all[i]?.select();
        }
      }}
    />
  );
}

/** Unten: alle Kanäle aller Karten als Tabelle. Datenpunkt, Gerät, Funktionstext, Signal und Brücke direkt ändern; die
 *  gezeichneten Kanal-Boxen folgen sofort. Ein leerer Datenpunkt gibt den Kanal frei. */
export function PlcAssignTable() {
  const ov = useOverview();
  const [q, setQ] = useState("");
  const [card, setCard] = useState("");
  const [onlyUsed, setOnlyUsed] = useState(false);
  const all = useMemo<AssignRow[]>(() => {
    const out: AssignRow[] = [];
    for (const st of ov?.stations ?? []) for (const s of st.slots) if (s.module) for (const c of s.module.channels) out.push({ st, slot: s.slot, m: s.module, c });
    return out;
  }, [ov]);
  const rows = useMemo(() => {
    const n = q.trim().toLowerCase();
    return all.filter((r) => {
      const u = r.c.uses[0];
      if (card && card !== `${r.st.id}:${r.slot}`) return false;
      if (onlyUsed && !u) return false;
      return !n || `${r.m.tag} ${r.m.info.typ} ${r.c.name} ${r.c.kind} ${u?.dp ?? ""} ${u?.device ?? ""} ${u?.text ?? ""}`.toLowerCase().includes(n);
    });
  }, [all, q, card, onlyUsed]);
  if (!ov) return <Note />;
  if (all.length === 0)
    return (
      <div className="sps-empty">
        <p>Keine Karte</p>
      </div>
    );
  const set = (r: AssignRow, feld: string, wert: string) => void run("plc.assign", `aktion=aendern;station=${r.st.id};steckplatz=${r.slot};kanal=${argVal(r.c.name)};feld=${feld};wert=${argVal(wert)}`);
  const cards = all.filter((r, i) => i === 0 || all[i - 1].m !== r.m);
  return (
    <>
      <div className="plc-bar">
        <input className="sg-input" style={{ width: 200 }} placeholder="Filter" aria-label="Belegung filtern" value={q} onChange={(e) => setQ(e.target.value)} />
        <select className="plc-select" aria-label="Karte" value={card} onChange={(e) => setCard(e.target.value)}>
          <option value="">alle Karten</option>
          {cards.map((r) => (
            <option key={`${r.st.id}:${r.slot}`} value={`${r.st.id}:${r.slot}`}>
              {r.m.tag} {r.m.info.typ}
            </option>
          ))}
        </select>
        <label className="sg-cb sg-muted">
          <input type="checkbox" checked={onlyUsed} onChange={(e) => setOnlyUsed(e.target.checked)} /> nur belegte
        </label>
        <span className="grow sg-muted">
          {all.filter((r) => r.c.uses.length).length}/{all.length}
        </span>
      </div>
      <table className="sg-table sps-table">
        <thead>
          <tr>
            <th style={{ width: 70 }}>Karte</th>
            <th style={{ width: 44 }}>Kanal</th>
            <th style={{ width: 54 }}>Klemme</th>
            <th style={{ width: 40 }}>Art</th>
            <th style={{ width: 44 }}>Adr</th>
            <th style={{ width: 150 }}>Datenpunkt</th>
            <th style={{ width: 90 }}>Gerät</th>
            <th>Funktionstext</th>
            <th style={{ width: 120 }}>Signal</th>
            <th style={{ width: 64 }}>Brücke</th>
            <th style={{ width: 60 }}>Box</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => {
            const u = r.c.uses[0];
            const id = `${r.m.tag} ${r.c.name}`;
            return (
              <tr key={id} className={u ? "" : "is-free"}>
                <td className="mono" title={r.m.info.typ}>
                  {r.m.tag}
                </td>
                <td className="mono">{r.c.name}</td>
                <td className="mono sg-muted">{r.c.terminals.map((t) => t.id).join(", ")}</td>
                <td className="sg-muted">{r.c.kind}</td>
                <td className="mono sg-muted">{r.c.address ?? ""}</td>
                <td>
                  <Cell value={u?.dp ?? ""} col="dp" row={id} placeholder="frei" onCommit={(v) => set(r, "dp", v)} />
                </td>
                <td>{ov.native ? <span className="mono sg-muted">{u?.device ?? ""}</span> : <Cell value={u?.device ?? ""} col="geraet" row={id} onCommit={(v) => set(r, "geraet", v)} />}</td>
                <td>
                  <Cell value={u?.text ?? ""} col="text" row={id} onCommit={(v) => set(r, "text", v)} />
                </td>
                <td>
                  {ov.native ? (
                    <span className="sg-muted">{r.c.signals.find(([code]) => code === u?.signal)?.[1] ?? ""}</span>
                  ) : (
                  <select className="plc-select sps-cellsel" aria-label={`Signal ${id}`} value={u?.signal ?? ""} onChange={(e) => set(r, "signal", e.target.value)}>
                    <option value="">–</option>
                    {r.c.signals.map(([code, label]) => (
                      <option key={code} value={code}>
                        {label}
                      </option>
                    ))}
                  </select>
                  )}
                </td>
                <td>
                  {!ov.native && r.c.options.length > 0 && (
                    <select className="plc-select sps-cellsel" aria-label={`Brücke ${id}`} value={r.c.setting ?? ""} onChange={(e) => void run("plc.config", `station=${r.st.id};steckplatz=${r.slot};kanal=${r.c.name};stellung=${argVal(e.target.value)}`)}>
                      <option value="">–</option>
                      {r.c.options.map((o) => (
                        <option key={o.key} value={o.key} title={o.detail || undefined}>
                          {o.key}
                        </option>
                      ))}
                    </select>
                  )}
                </td>
                <td>
                  {ov.native ? <span className="mono sg-muted">{r.c.drawn ? `/${r.c.drawn}` : ""}</span> : <Drawn at={r.c.drawn} label={`${id} setzen`} onPlace={() => placeSymbol(r.st, r.slot, r.c.name)} />}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <Note />
    </>
  );
}

// ------------------------------------------------------------------ SPS-Prüfung

export function PlcFindings() {
  const ov = useOverview();
  const [hints, setHints] = useState(false);
  if (!ov) return <Note />;
  const list = ov.findings.filter((f) => hints || f.severity !== "hinweis");
  const tag = (id: number | null) => ov.stations.find((s) => s.id === id)?.tag ?? "";
  return (
    <>
      <div className="plc-bar">
        <span className="grow">
          {ov.errors} Fehler, {ov.warnings} Warnungen
        </span>
        <label className="sg-cb sg-muted">
          <input type="checkbox" checked={hints} onChange={(e) => setHints(e.target.checked)} /> Hinweise zeigen
        </label>
      </div>
      {list.length === 0 ? (
        <div className="sg-muted" style={{ padding: 12 }}>Keine Befunde.</div>
      ) : (
        <table className="sg-table">
          <thead>
            <tr>
              <th style={{ width: 28 }} />
              <th style={{ width: 60 }}>Code</th>
              <th style={{ width: 60 }}>Station</th>
              <th>Befund</th>
              <th style={{ width: 200 }}>Quelle</th>
              <th style={{ width: 150 }} />
            </tr>
          </thead>
          <tbody>
            {list.map((f, i) => (
              <tr
                key={i}
                style={{ cursor: f.station != null ? "pointer" : "default" }}
                onClick={() => {
                  if (f.station == null) return;
                  const open = new Set(plcStore.get().open);
                  if (f.slot != null) open.add(`${f.station}:${f.slot}`);
                  plcStore.set({ sel: f.station, open });
                }}
              >
                <td>
                  <SevIcon s={f.severity} />
                </td>
                <td className="mono sg-muted">{f.code}</td>
                <td className="mono">{tag(f.station)}</td>
                <td style={{ userSelect: "text", whiteSpace: "normal" }}>{f.message}</td>
                <td className="sg-muted">{f.source}</td>
                <td>
                  {f.fix && (
                    <button type="button" className="sg-btn sg-btn--secondary" onClick={(e) => (e.stopPropagation(), void run(f.fix!.command, f.fix!.arg))}>
                      {f.fix.label}
                    </button>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <Note />
    </>
  );
}
