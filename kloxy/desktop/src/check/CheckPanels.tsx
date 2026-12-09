// Fenster der Prüfungen und der Simulation: Kennbuchstaben, Firmenstandard (Regeln), Schema einschalten und Bereich
// prüfen, Revisionen auf dem Blatt (Marken, Seite-an-Seite-Vergleich) und die Rückfrage beim Öffnen eines freigegebenen
// Schemas. Die Fachlogik liegt im Kern (`kxcore::{checks, standard, sim, revview}`); hier stehen Eingaben und Anzeige.

import { changeSettings, getSettings } from "../commands/settings";
import { Eye, FilePdf, FileSvg, GitDiff, IdentificationBadge, ListChecks, Power, Scales, SelectionPlus, ShieldCheck } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import { areaCheck, exportRevPdf, refreshMarks, setArea, simOperate, simReset, simTimerElapsed, toggleRevMarks, toggleSim } from "../commands/check";
import { execKernel } from "../commands/registry";
import { core } from "../ipc";
import { check, type DesigOut, type RevCompare, type RevMark, type SimDevice, type SimTimer, type Standard, type StdEdit } from "./ipc";
import { proj, type RevInfo, type RevRow } from "../project/ipc";
import { symbolsIpc, type RoleRow } from "../symbols/ipc";
import { checkUi, cloudPath, decodePage, LIGHT_LOOK, prepareImages, renderPage, REV_COLORS, useCheckUi, type PageData } from "../sheet";
import { store, useUi, view } from "../state";
import { ICONS } from "../shell/icons";
import { Row } from "../project/PageDialogs";
import { Thumb } from "../shell/Ribbon";
import { symbolsChanged } from "../symbols/symbolCache";
import { closePanel, openPanel } from "../shell/panels/index";
import { Btn, Note, Section, useAction, Win } from "../project/projectUi";

// Symbole der neuen Befehle (die Tabelle in icons.tsx kennt sie nicht)
Object.assign(ICONS, {
  "check.designations": IdentificationBadge,
  "proj.designations.apply": IdentificationBadge,
  "check.standard": ShieldCheck,
  "check.standard.rules": Scales,
  "check.texts": ListChecks,
  "check.pipes": ListChecks,
  "sim.toggle": Power,
  "sim.area": SelectionPlus,
  "sim.reset": Power,
  "rev.view": Eye,
  "rev.marks": Eye,
  "rev.compare": GitDiff,
  "out.revpdf": FilePdf,
  "out.svg": FileSvg,
});

const fmtDate = (d: string) => {
  const p = d.split("-");
  return p.length === 3 && p[0].length === 4 ? `${p[2]}.${p[1]}.${p[0].slice(2)}` : d;
};

const Check = ({ label, checked, onChange, title }: { label: string; checked: boolean; onChange: (v: boolean) => void; title?: string }) => (
  <label className="sg-check" title={title}>
    <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
    {label}
  </label>
);

// ================================================================== Kennbuchstaben

export function DesignationsPanel() {
  const [info, setInfo] = useState<DesigOut | null>(null);
  const [profile, setProfile] = useState("");
  const [note, setNote] = useState("");
  const { err, busy, run } = useAction();
  const load = (p?: string) =>
    run(async () => {
      const r = await check.designations(p);
      setInfo(r);
      setProfile(r.profile);
    });
  useEffect(() => {
    void load();
  }, []);
  const apply = () =>
    run(async () => {
      const r = await execKernel("proj.designations.apply", profile);
      if (!r.ok) throw r.message;
      setNote(r.message);
      setInfo(await check.designations(profile));
    });
  const issues = info?.issues ?? [];
  return (
    <Win
      title="Kennbuchstaben"
      width={560}
      height={440}
      hint={note || "Ein Kennbuchstabe je Gerätetyp (DIN 40719)."}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || issues.length === 0} onClick={() => void apply()} title="Schreibt die neuen Buchstaben in das Schema und nummeriert je Buchstabe neu (ein Rückgängig-Schritt)">Auf dieses Profil umstellen</Btn>
        </>
      }
    >
      <Row label="Profil">
        <select
          className="sg-input"
          value={profile}
          aria-label="Profil"
          disabled={!info}
          onChange={(e) => {
            setProfile(e.target.value);
            void load(e.target.value);
          }}
        >
          {(info?.profiles ?? []).map(([id, name]) => (
            <option key={id} value={id}>{name}{id === info?.current ? " (im Projekt)" : ""}</option>
          ))}
        </select>
      </Row>
      {info && !info.is_project && <Note>Kennbuchstaben gibt es nur in Projekten (.ewf).</Note>}
      {info?.is_project && issues.length === 0 && <Note under>Alle Kennzeichen entsprechen dem Profil.</Note>}
      {issues.length > 0 && (
        <>
          <Section>{issues.length} Kennzeichen weichen ab</Section>
          <table className="sg-table">
            <thead><tr><th>Heute</th><th /><th>Nach Profil</th><th style={{ width: 60 }}>Blatt</th></tr></thead>
            <tbody>
              {issues.slice(0, 300).map((i) => (
                <tr key={i.ken} style={{ cursor: "pointer" }} onClick={() => view.sheet?.scrollToPage(i.page)}>
                  <td className="mono">{i.tag}</td>
                  <td className="sg-muted">→</td>
                  <td className="mono">{i.expected}</td>
                  <td className="mono sg-muted">{i.page > 0 ? i.page : "–"}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {profile !== "din40719" && <Note>Vorschlag nach IEC 81346-2. Nur umstellen, wenn das Schema nicht mehr im Altprogramm bearbeitet wird.</Note>}
        </>
      )}
    </Win>
  );
}

// ================================================================== Firmenstandard: Regeln

// die Rolle „pflegt den Firmenstandard“ liegt in den Einstellungen (Datei im Nutzerordner), nicht im Browserspeicher
const isManager = () => getSettings()?.paths.standard_manager ?? false;

interface RulesForm {
  e: StdEdit;
  sizes: string[];
  fonts: string[];
  bold: number[];
  wire: string;
  grid: string;
  tol: string;
  cable: string;
  device: string;
  folders: string;
  map: [string, string][];
  /** Rolle → gewählte Symbol-Id; fehlt oder leer: Vorgabe */
  roles: Record<string, string>;
  note: string;
}

const ntext = (v: number | null | undefined) => (v === null || v === undefined ? "" : String(v));

function toForm(e: StdEdit, note = ""): RulesForm {
  const s = e.standard;
  const t = (k: string) => s.texts.find((x) => x.kind === k);
  return {
    e,
    sizes: e.text_kinds.map(([k]) => ntext(t(k)?.size)),
    fonts: e.text_kinds.map(([k]) => t(k)?.font ?? ""),
    bold: e.text_kinds.map(([k]) => (t(k)?.bold === null || t(k)?.bold === undefined ? 0 : t(k)?.bold ? 2 : 1)),
    wire: ntext(s.wire_width),
    grid: ntext(s.grid),
    tol: ntext(s.terminal_tolerance),
    cable: ntext(s.bands.cable),
    device: ntext(s.bands.device),
    folders: s.folders.join("\n"),
    map: s.symbol_map.map((m) => [m.from, m.to]),
    roles: { ...(s.symbol_roles ?? {}) },
    note,
  };
}

/** Regeln aus den Feldern; Fehlertext bei ungültigen Zahlen. */
function build(f: RulesForm): Standard | string {
  const parse = (t: string, what: string): number | null | string => {
    const x = t.trim().replace(",", ".");
    if (!x) return null;
    const v = Number(x);
    return Number.isFinite(v) && v > 0 ? v : `${what}: „${t}“ ist keine Zahl`;
  };
  const s: Standard = { ...f.e.standard, texts: [...f.e.standard.texts] };
  for (let i = 0; i < f.e.text_kinds.length; i++) {
    const [kind, name] = f.e.text_kinds[i];
    const size = parse(f.sizes[i], name);
    if (typeof size === "string") return size;
    const style = { kind, size, font: f.fonts[i].trim() || null, bold: f.bold[i] === 1 ? false : f.bold[i] === 2 ? true : null };
    const at = s.texts.findIndex((x) => x.kind === kind);
    if (at >= 0) s.texts[at] = style;
    else s.texts.push(style);
  }
  const num = (t: string, what: string, def: number): number | string => {
    const v = parse(t, what);
    return typeof v === "string" ? v : v ?? def;
  };
  const w = num(f.wire, "Strichstärke", 1);
  const g = num(f.grid, "Raster", 10);
  const tol = num(f.tol, "Klemmen-Toleranz", 20);
  const cable = num(f.cable, "Kabelabstand", 40);
  const device = num(f.device, "Geräteabstand", 60);
  for (const v of [w, g, tol, cable, device]) if (typeof v === "string") return v;
  s.wire_width = w as number;
  if (s.wire_width < 1) return "Strichstärke mindestens 1 pt: dünnere Linien gelten nicht als Leitung.";
  s.grid = g as number;
  s.terminal_tolerance = tol as number;
  s.bands = { cable: cable as number, device: device as number };
  if (s.bands.device <= s.bands.cable) return "Das Feldgerät muss unter dem Kabel liegen: Geräteabstand grösser als Kabelabstand.";
  s.folders = f.folders.split("\n").map((l) => l.trim()).filter(Boolean);
  s.symbol_map = f.map.filter(([a, b]) => a.trim() && b.trim()).map(([a, b]) => ({ from: a.trim().toUpperCase(), to: b.trim().toUpperCase() }));
  // sortiert wie im Kern (BTreeMap), sonst gälte das Formular nach dem Laden als geändert
  s.symbol_roles = Object.fromEntries(
    Object.entries(f.roles)
      .filter(([, v]) => v.trim())
      .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
      .map(([k, v]) => [k, v.trim().toUpperCase()]),
  );
  return s;
}

/** Symbole je Rolle: welches Symbol Klemmen-Werkzeug, Feldabgang, Netz, Vorlagen und Bauteile-Leiste setzen. */
function RoleTable({ rows, roles, onChange }: { rows: RoleRow[] | null; roles: Record<string, string>; onChange: (key: string, id: string) => void }) {
  if (!rows) return <Note>Wird gelesen …</Note>;
  const line: React.CSSProperties = { display: "grid", gridTemplateColumns: "28px 180px minmax(0, 1fr)", gap: 8, alignItems: "center", padding: "0 var(--form-pad)" };
  const part = (principle: boolean) =>
    rows
      .filter((r) => r.principle === principle)
      .map((r) => {
        const pick = roles[r.key] ?? "";
        const shown = pick || r.default?.id || "";
        const label = (c: { id: string; name: string }) => `${c.name} (${c.id})`;
        return (
          <div key={r.key} style={line}>
            {shown ? <Thumb id={shown} size={24} /> : <span />}
            <span title={r.key}>{r.label}</span>
            <select className="sg-input" value={pick} aria-label={r.label} onChange={(e) => onChange(r.key, e.target.value)}>
              <option value="">{r.default ? `Vorgabe: ${label(r.default)}` : "Vorgabe: keines"}</option>
              {pick && !r.choices.some((c) => c.id === pick) && <option value={pick}>{pick}</option>}
              {r.choices.map((c) => (
                <option key={c.id} value={c.id}>{label(c)}</option>
              ))}
            </select>
          </div>
        );
      });
  return (
    <>
      {part(false)}
      <Section>Symbole Prinzip</Section>
      {part(true)}
    </>
  );
}

export function StandardRulesPanel() {
  const [f, setF] = useState<RulesForm | null>(null);
  const [roleRows, setRoleRows] = useState<RoleRow[] | null>(null);
  const [manager, setManager] = useState(isManager());
  const [msg, setMsg] = useState("");
  const { err, busy, run } = useAction();
  const load = () =>
    run(async () => {
      setF(toForm(await check.stdGet()));
      setMsg("");
    });
  useEffect(() => {
    void load();
    symbolsIpc.roles(true).then(setRoleRows, () => setRoleRows([]));
  }, []);
  const setManagerFlag = (v: boolean) => {
    setManager(v);
    void changeSettings({ paths: { standard_manager: v } }).catch(() => undefined);
  };
  if (!f) {
    return (
      <Win title="Firmenstandard" width={620} error={err} onClose={closePanel} footer={<Btn onClick={closePanel}>Schliessen</Btn>}>
        <Note>Wird gelesen …</Note>
      </Win>
    );
  }
  const upd = (p: Partial<RulesForm>) => setF({ ...f, ...p });
  const upStd = (p: Partial<Standard>) => setF({ ...f, e: { ...f.e, standard: { ...f.e.standard, ...p } } });
  const built = build(f);
  const dirty = typeof built === "string" || JSON.stringify(built) !== JSON.stringify(f.e.exists ? f.e.standard : null);
  const learn = () =>
    run(async () => {
      if (typeof built === "string") throw built;
      const l = await check.stdLearn(built);
      setF(toForm({ ...f.e, standard: l }, f.note || "Werte aus Schema übernommen"));
      setMsg("Werte übernommen: prüfen und speichern.");
    });
  const saveIt = () =>
    run(async () => {
      if (typeof built === "string") throw built;
      const e = await check.stdSave(built, f.note);
      setF(toForm(e));
      // Bauteile-Leiste, Schnellauswahl und Vorschaubilder nehmen die neuen Rollen
      symbolsChanged();
      symbolsIpc.roles(true).then(setRoleRows, () => undefined);
      setMsg(`Gespeichert als Version ${e.standard.version}.`);
    });
  const s = f.e.standard;
  const grid = (cols: string): React.CSSProperties => ({ display: "grid", gridTemplateColumns: cols, gap: 8, alignItems: "center", padding: "0 var(--form-pad)" });
  return (
    <Win
      title="Firmenstandard"
      width={640}
      height={560}
      hint={msg || (typeof built === "string" ? built : undefined)}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn disabled={busy || !manager} onClick={() => void learn()} title="Häufigste Textgrössen, Schriften und Strichstärke des geöffneten Schemas">Aus Schema übernehmen</Btn>
          <Btn disabled={busy} onClick={() => void load()} title="Änderungen verwerfen und den gespeicherten Stand lesen">Neu laden</Btn>
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || !manager || !dirty || typeof built === "string"} onClick={() => void saveIt()}>{`Als Version ${s.version + 1} speichern`}</Btn>
        </>
      }
    >
      <Section>Ablage</Section>
      <Row label="Datei"><span className="sg-mono sg-muted" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", userSelect: "text" }} title={f.e.dir}>{f.e.dir}</span></Row>
      <Row label="Version"><span className="sg-mono">{f.e.exists ? s.version : "noch nicht gespeichert"}</span></Row>
      <Check label="Ich pflege den Firmenstandard (Standardverwalter)" checked={manager} onChange={setManagerFlag} />
      <Note check>Nur dann lassen sich die Regeln ändern.</Note>
      <fieldset disabled={!manager} style={{ border: 0, padding: 0, margin: 0, display: "grid", gap: 8, minWidth: 0 }}>
        <Row label="Name"><input className="sg-input" value={s.name} aria-label="Name" onChange={(e) => upStd({ name: e.target.value })} /></Row>
        <Section>Texte der Geräte</Section>
        <Check label="Textgrössen und Schriften prüfen" checked={s.check_texts} onChange={(v) => upStd({ check_texts: v })} />
        <Note check>Leer = beliebig.</Note>
        <div className="sg-muted" style={{ ...grid("170px 84px 140px 120px"), fontSize: 11 }}><span>Textart</span><span>Grösse pt</span><span>Schrift</span><span>Schnitt</span></div>
        {f.e.text_kinds.map(([k, name], i) => (
          <div key={k} style={grid("170px 84px 140px 120px")}>
            <span>{name}</span>
            <input className="sg-input sg-mono" value={f.sizes[i]} aria-label={`${name}: Grösse`} onChange={(e) => upd({ sizes: f.sizes.map((x, j) => (j === i ? e.target.value : x)) })} />
            <input className="sg-input" value={f.fonts[i]} aria-label={`${name}: Schrift`} onChange={(e) => upd({ fonts: f.fonts.map((x, j) => (j === i ? e.target.value : x)) })} />
            <select className="sg-input" value={f.bold[i]} aria-label={`${name}: Schnitt`} onChange={(e) => upd({ bold: f.bold.map((x, j) => (j === i ? Number(e.target.value) : x)) })}>
              <option value={0}>beliebig</option>
              <option value={1}>normal</option>
              <option value={2}>fett</option>
            </select>
          </div>
        ))}
        <Section>Leitungen</Section>
        <Check label="Strichstärke der Leitungen prüfen" checked={s.check_wires} onChange={(v) => upStd({ check_wires: v })} />
        <Row label="Strichstärke pt"><input className="sg-input sg-mono" style={{ width: 84 }} value={f.wire} aria-label="Strichstärke" onChange={(e) => upd({ wire: e.target.value })} /></Row>
        <Section>Raster</Section>
        <Check label="Geräte im Raster" checked={s.check_grid} onChange={(v) => upStd({ check_grid: v })} />
        <Note check>Gemessen am ersten Anschluss jedes Geräts; Klemmen und Verweise zählen nicht.</Note>
        <Row label="Raster pt"><input className="sg-input sg-mono" style={{ width: 84 }} value={f.grid} aria-label="Raster" onChange={(e) => upd({ grid: e.target.value })} /></Row>
        <Section>Klemmen</Section>
        <Check label="Klemmen einer Leiste auf einer Linie" checked={s.check_terminals} onChange={(v) => upStd({ check_terminals: v })} />
        <Note check>Klemmenlinie = häufigste Höhe je Blatt und Leiste.</Note>
        <Row label="Toleranz pt"><input className="sg-input sg-mono" style={{ width: 84 }} value={f.tol} aria-label="Klemmen-Toleranz" onChange={(e) => upd({ tol: e.target.value })} /></Row>
        <Section>Feldabgänge</Section>
        <Check label="Mehradrige Kabel in festem Abstand unter der Klemmenlinie" checked={s.check_bands} onChange={(v) => upStd({ check_bands: v })} />
        <Note check>Klemmen, darunter Kabel, darunter Feldgerät.</Note>
        <Row label="Kabel pt"><input className="sg-input sg-mono" style={{ width: 84 }} value={f.cable} aria-label="Kabelabstand" onChange={(e) => upd({ cable: e.target.value })} /></Row>
        <Row label="Feldgerät pt"><input className="sg-input sg-mono" style={{ width: 84 }} value={f.device} aria-label="Geräteabstand" onChange={(e) => upd({ device: e.target.value })} /></Row>
        <Section>Kennzeichnung</Section>
        <Check label="Kennbuchstaben nach Profil" checked={s.check_tags} onChange={(v) => upStd({ check_tags: v })} />
        <Row label="Profil">
          <select className="sg-input" value={s.tag_profile} aria-label="Profil" onChange={(e) => upStd({ tag_profile: e.target.value })}>
            {f.e.profiles.map(([id, name]) => (
              <option key={id} value={id}>{name}</option>
            ))}
          </select>
        </Row>
        <Section>Symbolstil</Section>
        <Check label="Alte Symbole durch Firmensymbole ersetzen" checked={s.check_symbols} onChange={(v) => upStd({ check_symbols: v })} />
        <Note check>Symbol-Id alt → neu (z. B. ETM017 → FAM101), nur bei gleicher Anschlusslage.</Note>
        {f.map.map(([a, b], i) => (
          <div key={i} style={grid("110px 20px 110px auto")}>
            <input className="sg-input sg-mono" value={a} placeholder="alt" aria-label="Symbol alt" onChange={(e) => upd({ map: f.map.map((m, j) => (j === i ? [e.target.value, m[1]] : m)) })} />
            <span className="sg-muted">→</span>
            <input className="sg-input sg-mono" value={b} placeholder="neu" aria-label="Symbol neu" onChange={(e) => upd({ map: f.map.map((m, j) => (j === i ? [m[0], e.target.value] : m)) })} />
            <span><Btn onClick={() => upd({ map: f.map.filter((_, j) => j !== i) })} title="Zuordnung entfernen">Entfernen</Btn></span>
          </div>
        ))}
        <div style={{ padding: "0 var(--form-pad)" }}><Btn onClick={() => upd({ map: [...f.map, ["", ""]] })}>Zuordnung hinzufügen</Btn></div>
        <Section>Symbole Elektro</Section>
        <RoleTable rows={roleRows} roles={f.roles} onChange={(key, id) => upd({ roles: { ...f.roles, [key]: id } })} />
        <Section>Ordnervorlage</Section>
        <Note>Ein Ordner je Zeile.</Note>
        <div style={{ padding: "0 var(--form-pad)" }}>
          <textarea className="sg-input" rows={5} style={{ height: "auto", padding: 6, font: "inherit", resize: "vertical" }} value={f.folders} aria-label="Ordnervorlage" onChange={(e) => upd({ folders: e.target.value })} />
        </div>
      </fieldset>
      <Section>Speichern</Section>
      {manager && <Row label="Notiz"><input className="sg-input" value={f.note} placeholder="Was hat sich geändert?" aria-label="Notiz" onChange={(e) => upd({ note: e.target.value })} /></Row>}
      {s.log.length > 0 && (
        <>
          <Section>Änderungen</Section>
          {s.log.slice(-6).reverse().map((l) => (
            <Row key={l.version} label={`Version ${l.version}`}><span>{`${l.date}  ${l.note}`}</span></Row>
          ))}
        </>
      )}
    </Win>
  );
}

// ================================================================== Schema einschalten und Bereich prüfen

export function SimPanel() {
  const on = useCheckUi((s) => s.simOn);
  const sim = useCheckUi((s) => s.sim);
  const area = useCheckUi((s) => s.area);
  const log = useCheckUi((s) => s.log);
  const page = useUi((s) => s.page);
  const [devs, setDevs] = useState<SimDevice[]>([]);
  const [timers, setTimers] = useState<SimTimer[]>([]);
  const showPage = area?.page ?? page;
  useEffect(() => {
    const h = (e: KeyboardEvent) => {
      if (e.key === "Escape") closePanel();
    };
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, []);
  useEffect(() => {
    if (!on || !showPage) {
      setDevs([]);
      setTimers([]);
      return;
    }
    let alive = true;
    void Promise.all([check.simDevices(showPage, area?.rect), check.simTimers()])
      .then(([d, t]) => {
        if (!alive) return;
        setDevs(d);
        setTimers(t);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [on, sim, showPage, area]);
  const f = sim?.focus;
  return (
    <div className="sg-pop" role="dialog" aria-label="Schema einschalten" style={{ position: "fixed", top: "calc(var(--h-title) + var(--h-rtabs) + 8px)", right: 16, width: 400, padding: 0, zIndex: 50, display: "flex", flexDirection: "column" }}>
      <div className="sg-ins-head" style={{ justifyContent: "space-between" }}>
        <b>{area ? "Bereich prüfen" : "Schema einschalten"}</b>
        <button type="button" className="sg-btn sg-btn--icon" title="Schliessen (Esc): das Schema bleibt eingeschaltet" aria-label="Schliessen" onClick={closePanel}>×</button>
      </div>
      <div style={{ display: "flex", gap: 8, padding: "8px var(--form-pad)", flexWrap: "wrap" }}>
        <Btn primary={!on} onClick={() => void toggleSim()}>{on ? "Ausschalten" : "Einschalten"}</Btn>
        <Btn disabled={!on} onClick={() => void simReset()} title="Alle Taster los, Sicherungen ein, keine erzwungenen Kontakte">Ausgangszustand</Btn>
        <Btn onClick={() => void areaCheck()} title="Den im Blatt markierten Bereich (z. B. eine Spulenschaltung) betrachten">Auswahl als Bereich</Btn>
        {area && <Btn onClick={() => setArea(null)}>Ganzes Blatt</Btn>}
      </div>
      <div className="sg-muted" style={{ padding: "0 var(--form-pad) 8px", lineHeight: "16px", minHeight: 34 }}>
        {!on
          ? "Färbt die Leitungen nach Spannung. Klick auf Taster, Schalter oder Sicherung schaltet, Alt+Klick erzwingt einen Kontakt, Klick auf eine Leitung zeigt ihr Potential auf allen Blättern."
          : f
            ? `Potential ${f.name || "(ohne Namen)"}, ${f.live.length ? `Spannung von ${f.live.join("/")}` : "spannungslos"}, Blätter ${f.pages.join(", ")}`
            : "Klick auf eine Leitung zeigt ihr Potential über alle Blätter."}
        {on && sim && !sim.stable && <div style={{ color: "var(--danger)" }}>Die Schaltung schwingt: kein stabiler Zustand.</div>}
      </div>
      {on && (
        <>
          <div className="sg-group"><span>{`Geräte, Blatt ${showPage}${area ? ", Bereich" : ""}`}</span><span>{devs.length}</span></div>
          <div style={{ maxHeight: 220, overflow: "auto" }}>
            {devs.length === 0 && <div className="sg-muted" style={{ padding: "6px var(--form-pad)" }}>Keine Spulen, Lasten oder bedienbaren Geräte{area ? " im Bereich" : " auf diesem Blatt"}.</div>}
            {devs.map((d) => (
              <button
                key={`${d.sym}-${d.state}`}
                type="button"
                className="sg-dev"
                title={d.kind === "spule" ? "Die Spule folgt dem Stromkreis (Alt+Klick erzwingt einen Kontakt)" : d.kind === "last" ? "Die Last folgt dem Stromkreis" : "Klick schaltet, Alt+Klick erzwingt den Kontakt"}
                onClick={(e) => void simOperate(d.sym, d.page, e.altKey)}
              >
                <span className="sg-mono">{d.tag}</span>
                <span className={d.active ? "is-on" : undefined}>{d.state}</span>
                <span className="sg-muted">{d.kind === "spule" ? "Spule" : d.kind === "taster" ? "Taster" : d.kind === "schutz" ? "Schutz" : "Last"}</span>
              </button>
            ))}
          </div>
          {timers.length > 0 && (
            <>
              <div className="sg-group"><span>Zeitrelais</span><span>{timers.length}</span></div>
              {timers.map((t) => (
                <div key={t.sym} className="sg-row">
                  <span className="sg-mono">{t.tag}</span>
                  <span className="sg-muted">{t.kind === "an" ? "anzugsverzögert" : "abfallverzögert"}</span>
                  <span className="end">
                    <span>{t.phase}</span>
                    {t.waiting && <Btn onClick={() => void simTimerElapsed(t.sym)}>Zeit abgelaufen</Btn>}
                  </span>
                </div>
              ))}
            </>
          )}
          <div className="sg-group"><span>Ablauf</span><span>{log.length}</span></div>
          <div style={{ height: 84, overflow: "auto", padding: "0 var(--form-pad) 8px", userSelect: "text" }}>
            {log.length === 0 && <span className="sg-muted">Noch nichts geschaltet.</span>}
            {log.map((l, i) => (
              <div key={i}>{`${i + 1}. ${l}`}</div>
            ))}
          </div>
        </>
      )}
    </div>
  );
}

// ================================================================== Revisionen auf dem Blatt

const centre = (b: [number, number, number, number]): [number, number] => [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2];

export function RevViewPanel() {
  const marksOn = useCheckUi((s) => s.revMarksOn);
  const marksId = useCheckUi((s) => s.revMarksId);
  const marks = useCheckUi((s) => s.marks);
  const page = useUi((s) => s.page);
  const [info, setInfo] = useState<RevInfo | null>(null);
  const [oldId, setOldId] = useState("");
  const [cmpPage, setCmpPage] = useState(String(page || ""));
  const { err, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      const i = await proj.revisions();
      setInfo(i);
      const frozen = i.revisions.filter((r) => r.frozen);
      setOldId(frozen[frozen.length - 1]?.id ?? "");
      if (checkUi.get().revMarksOn) await refreshMarks();
    });
  }, []);
  const frozen = (info?.revisions ?? []).filter((r) => r.frozen);
  const pick = (id: string) => {
    checkUi.set({ revMarksId: id });
    void refreshMarks();
  };
  const jump = (m: RevMark) => {
    const b = m.new_box ?? m.old_box;
    if (!b) return view.sheet?.scrollToPage(m.page);
    view.sheet?.focusOn(m.page, centre(b), [b[0] - 5, b[1] - 5, b[2] + 5, b[3] + 5]);
  };
  const compare = () => {
    const n = Number(cmpPage);
    if (!oldId || !Number.isFinite(n) || n <= 0) return;
    checkUi.set({ compare: { id: oldId, page: n } });
    openPanel("rev.compare");
  };
  return (
    <Win
      title="Revisionen im Blatt"
      width={680}
      height={460}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn disabled={!info?.tracking} onClick={() => void exportRevPdf(marksId || undefined)} title="Änderungsliste und die geänderten Blätter mit Wolken als PDF">Revisions-PDF …</Btn>
          <Btn onClick={() => openPanel("proj.revisions")}>Revisionen …</Btn>
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Schliessen</Btn>
        </>
      }
    >
      {info && !info.tracking && <Note>Revisionsverwaltung nicht gestartet (Fenster «Revisionen»).</Note>}
      {info?.tracking && (
        <>
          <Section>Änderungen im Blatt markieren</Section>
          <Check label="Wolken in den Blättern zeigen (neu grün, geändert orange, verschoben blau, entfallen rot)" checked={marksOn} onChange={(v) => void toggleRevMarks(v)} />
          <Row label="Revision">
            <select className="sg-input" value={marksId} aria-label="Revision" onChange={(e) => pick(e.target.value)}>
              <option value="">{info.open ? `Offene Revision (Index ${info.next_index}): aktuelle Änderungen` : "Letzte Revision"}</option>
              {frozen.map((r: RevRow) => (
                <option key={r.id} value={r.id}>{`Index ${r.index}, ${fmtDate(r.date)}${r.title ? `, ${r.title}` : ""}`}</option>
              ))}
            </select>
          </Row>
          {marksOn && marks && marks.message && <Note>{marks.message}</Note>}
          {marksOn && marks && marks.marks.length > 0 && (
            <div style={{ maxHeight: 190, overflow: "auto", borderTop: "1px solid var(--line)", borderBottom: "1px solid var(--line)" }}>
              <table className="sg-table">
                <thead><tr><th style={{ width: 52 }}>Blatt</th><th style={{ width: 96 }}>Art</th><th>Änderung</th></tr></thead>
                <tbody>
                  {marks.marks.map((m, i) => (
                    <tr key={i} style={{ cursor: m.page > 0 ? "pointer" : "default" }} onClick={() => m.page > 0 && jump(m)}>
                      <td className="mono sg-muted">{m.page > 0 ? m.page : "–"}</td>
                      <td style={{ color: REV_COLORS[m.kind] }}>{m.kind}</td>
                      <td style={{ whiteSpace: "normal", userSelect: "text" }}>{m.what}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          <Section>Vergleich mit einem früheren Index</Section>
          {frozen.length === 0 ? (
            <Note>Noch kein freigegebener Stand zum Vergleichen.</Note>
          ) : (
            <>
              <Row label="Früherer Stand">
                <select className="sg-input" value={oldId} aria-label="Früherer Stand" onChange={(e) => setOldId(e.target.value)}>
                  {frozen.map((r) => (
                    <option key={r.id} value={r.id}>{`Index ${r.index}, ${fmtDate(r.date)}${r.title ? `, ${r.title}` : ""}`}</option>
                  ))}
                </select>
              </Row>
              <Row label="Blatt"><input className="sg-input sg-mono" style={{ width: 84 }} value={cmpPage} aria-label="Blatt" onChange={(e) => /^\d{0,5}$/.test(e.target.value) && setCmpPage(e.target.value)} /></Row>
              <div style={{ padding: "0 var(--form-pad)" }}><Btn disabled={busy || !cmpPage} onClick={compare} title="Das Blatt im alten Stand und heute nebeneinander, Änderungen farbig">Seite an Seite …</Btn></div>
            </>
          )}
        </>
      )}
    </Win>
  );
}

// ================================================================== Seite-an-Seite-Vergleich

type Box = [number, number, number, number];

export function RevComparePanel() {
  const start = checkUi.get().compare;
  const [rows, setRows] = useState<RevRow[]>([]);
  const [id, setId] = useState(start?.id ?? "");
  const [page, setPage] = useState(start?.page ?? store.get().page);
  const [pageText, setPageText] = useState(String(start?.page ?? store.get().page));
  const [mode, setMode] = useState<"fit" | "1" | "2">("fit");
  const [res, setRes] = useState<RevCompare | null>(null);
  const [msg, setMsg] = useState("");
  const [ver, setVer] = useState(0);
  const oldCv = useRef<HTMLCanvasElement>(null);
  const curCv = useRef<HTMLCanvasElement>(null);
  const oldBox = useRef<HTMLDivElement>(null);
  const curBox = useRef<HTMLDivElement>(null);
  const data = useRef<{ old: PageData | null; cur: PageData | null }>({ old: null, cur: null });
  const aim = useRef<Box | null>(null);
  const zoomRef = useRef(1);
  const syncing = useRef(false);
  const [sel, setSel] = useState(-1);
  useEffect(() => {
    void proj.revisions().then((i) => {
      const fr = i.revisions.filter((r) => r.frozen);
      setRows(fr);
      if (!id && fr.length) setId(fr[fr.length - 1].id);
    });
  }, []);
  useEffect(() => {
    if (!id || !page) return;
    let alive = true;
    setMsg("");
    void (async () => {
      try {
        const [oldBuf, curBuf, cmp] = await Promise.all([check.revOldPage(id, page).catch(() => null), core.page(page), check.revCompare(id, page)]);
        const o = oldBuf ? decodePage(oldBuf) : null;
        const c = decodePage(curBuf);
        if (o) await prepareImages(o);
        await prepareImages(c);
        if (!alive) return;
        data.current = { old: o, cur: c };
        setRes(cmp);
        setSel(-1);
        setMsg(cmp.existed ? "" : `Das Blatt ${page} gab es in Index ${cmp.index} noch nicht.`);
        setVer((v) => v + 1);
      } catch (e) {
        if (alive) setMsg(String(e));
      }
    })();
    return () => {
      alive = false;
    };
  }, [id, page]);
  // zeichnen: beide Blätter im gleichen Mass, Änderungen als Wolken
  useEffect(() => {
    const { old, cur } = data.current;
    if (!cur || !curBox.current) return;
    const w = Math.max(200, curBox.current.clientWidth - 4);
    const fit = w / cur.paper[2];
    const z = mode === "fit" ? fit : mode === "1" ? 1 : 2;
    zoomRef.current = z;
    const look = view.sheet?.look ?? LIGHT_LOOK;
    const draw = (cv: HTMLCanvasElement | null, d: PageData | null, side: "old" | "cur") => {
      if (!cv) return;
      const ph = cur.paper[3];
      cv.width = Math.ceil(cur.paper[2] * z);
      cv.height = Math.ceil(ph * z);
      const ctx = cv.getContext("2d")!;
      ctx.fillStyle = look.paper;
      ctx.fillRect(0, 0, cv.width, cv.height);
      if (d) ctx.drawImage(renderPage(d, z, 1, undefined, look).canvas, 0, 0);
      else {
        ctx.fillStyle = "#888";
        ctx.font = "14px sans-serif";
        ctx.fillText("Dieses Blatt gab es damals nicht.", 16, 28);
      }
      ctx.lineWidth = 1.6;
      (res?.changes ?? []).forEach((c, i) => {
        const b = side === "old" ? c.old_box ?? c.new_box : c.new_box ?? c.old_box;
        if (!b || (side === "old" && !d)) return;
        const m = 5;
        const x0 = (b[0] - m) * z, x1 = (b[2] + m) * z, y0 = (ph - (b[3] + m)) * z, y1 = (ph - (b[1] - m)) * z;
        ctx.strokeStyle = REV_COLORS[c.kind] ?? REV_COLORS["geändert"];
        ctx.lineWidth = i === sel ? 3 : 1.6;
        const own = side === "old" ? !!c.old_box : !!c.new_box;
        ctx.setLineDash(own ? [] : [5, 3]);
        cloudPath(ctx, x0, y0, x1, y1, Math.max(6, Math.min(14, (x1 - x0 + (y1 - y0)) / 12)));
        ctx.stroke();
      });
      ctx.setLineDash([]);
    };
    draw(oldCv.current, old, "old");
    draw(curCv.current, cur, "cur");
    if (aim.current) {
      const b = aim.current;
      aim.current = null;
      const ph = cur.paper[3];
      for (const box of [oldBox.current, curBox.current]) {
        if (!box) continue;
        box.scrollTo({ left: ((b[0] + b[2]) / 2) * z - box.clientWidth / 2, top: (ph - (b[1] + b[3]) / 2) * z - box.clientHeight / 2 });
      }
    }
  }, [ver, mode, res, sel]);
  const link = (from: React.RefObject<HTMLDivElement | null>, to: React.RefObject<HTMLDivElement | null>) => () => {
    if (syncing.current || !from.current || !to.current) return;
    syncing.current = true;
    to.current.scrollLeft = from.current.scrollLeft;
    to.current.scrollTop = from.current.scrollTop;
    requestAnimationFrame(() => {
      syncing.current = false;
    });
  };
  const showChange = (i: number) => {
    const c = res?.changes[i];
    setSel(i);
    const b = c && (c.new_box ?? c.old_box);
    if (!b) return;
    aim.current = b;
    if (mode === "fit") setMode("1");
    else setVer((v) => v + 1);
  };
  const go = () => {
    const n = Number(pageText);
    if (Number.isFinite(n) && n > 0) setPage(n);
  };
  const idx = rows.find((r) => r.id === id);
  const boxStyle: React.CSSProperties = { height: 360, overflow: "auto", border: "1px solid var(--line)", background: "var(--surface-0)", minWidth: 0 };
  return (
    <Win
      title="Revisionsvergleich"
      width={1240}
      height={620}
      hint={msg || undefined}
      onClose={closePanel}
      footer={
        <>
          <span className="sg-muted" style={{ marginRight: "auto" }}>Beide Blätter scrollen zusammen. Gestrichelt: die Änderung liegt nur auf der anderen Seite.</span>
          <Btn onClick={closePanel}>Schliessen</Btn>
        </>
      }
    >
      <div style={{ display: "flex", gap: 8, alignItems: "center", padding: "0 var(--form-pad)", flexWrap: "wrap" }}>
        <span className="sg-muted">Früherer Stand</span>
        <select className="sg-input" style={{ width: 280 }} value={id} aria-label="Früherer Stand" onChange={(e) => setId(e.target.value)}>
          {rows.map((r) => (
            <option key={r.id} value={r.id}>{`Index ${r.index}, ${fmtDate(r.date)}${r.title ? `, ${r.title}` : ""}`}</option>
          ))}
        </select>
        <span className="sg-muted">Blatt</span>
        <input className="sg-input sg-mono" style={{ width: 72 }} value={pageText} aria-label="Blatt" onChange={(e) => /^\d{0,5}$/.test(e.target.value) && setPageText(e.target.value)} onKeyDown={(e) => e.key === "Enter" && go()} onBlur={go} />
        <span className="sg-muted">Ansicht</span>
        <select className="sg-input" style={{ width: 130 }} value={mode} aria-label="Ansicht" onChange={(e) => setMode(e.target.value as "fit" | "1" | "2")}>
          <option value="fit">Ganzes Blatt</option>
          <option value="1">100 %</option>
          <option value="2">200 %</option>
        </select>
      </div>
      <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8, padding: "0 var(--form-pad)" }}>
        <div className="sg-muted" style={{ fontWeight: 600 }}>{idx ? `Index ${idx.index} (${fmtDate(idx.date)})` : "Früherer Stand"}</div>
        <div className="sg-muted" style={{ fontWeight: 600 }}>Heute</div>
        <div ref={oldBox} style={boxStyle} onScroll={link(oldBox, curBox)}><canvas ref={oldCv} /></div>
        <div ref={curBox} style={boxStyle} onScroll={link(curBox, oldBox)}><canvas ref={curCv} /></div>
      </div>
      <div style={{ maxHeight: 96, overflow: "auto", padding: "0 var(--form-pad)" }}>
        {res && res.existed && res.changes.length === 0 && <span className="sg-muted">Keine Änderungen auf diesem Blatt.</span>}
        {(res?.changes ?? []).map((c, i) => (
          <div key={i} className={`sg-row${i === sel ? " is-selected" : ""}`} role="button" onClick={() => showChange(i)} style={{ padding: 0 }}>
            <span style={{ color: REV_COLORS[c.kind], minWidth: 84 }}>{c.kind}</span>
            <span className="label">{c.what}</span>
          </div>
        ))}
      </div>
    </Win>
  );
}

// ================================================================== Rückfrage beim Öffnen

export function RevAskPanel() {
  const ask = useCheckUi((s) => s.ask);
  const [title, setTitle] = useState("");
  const { err, busy, run } = useAction();
  if (!ask) return null;
  const begin = () =>
    run(async () => {
      const r = await proj.revNew(title.trim());
      store.set({ message: r.message });
      checkUi.set({ ask: null });
      closePanel();
      await refreshMarks();
    });
  const later = () => {
    checkUi.set({ ask: null });
    closePanel();
  };
  return (
    <Win
      title="Freigegebenes Schema"
      width={520}
      error={err}
      onClose={later}
      footer={
        <>
          <Btn onClick={later} title="Das Schema nur ansehen: Änderungen werden nicht erfasst">Nur ansehen</Btn>
          <Btn primary disabled={busy} onClick={() => void begin()}>{`Revision ${ask.next_index} beginnen`}</Btn>
        </>
      }
    >
      <Note>{`Dieses Schema ist freigegeben (Index ${ask.last_index}, ${fmtDate(ask.last_date)}). Wer es ändert, ohne eine neue Revision zu beginnen, ändert den freigegebenen Stand.`}</Note>
      {ask.differs > 0 && <Note>{`Seit der Freigabe wurden schon ${ask.differs} Änderungen gemacht, die in keiner Revision stehen. Sie kommen in die neue Revision.`}</Note>}
      <Row label="Text">
        <input className="sg-input" autoFocus value={title} placeholder="Was wird geändert?" aria-label="Text der Revision" onChange={(e) => setTitle(e.target.value)} onKeyDown={(e) => e.key === "Enter" && void begin()} />
      </Row>
    </Win>
  );
}

export const CHECK_PANELS = {
  "check.designations": DesignationsPanel,
  "check.standard.rules": StandardRulesPanel,
  "sim.panel": SimPanel,
  "rev.view": RevViewPanel,
  "rev.compare": RevComparePanel,
  "rev.ask": RevAskPanel,
};
