// Fenster für Einstellungen (Strg+,), die Tastenübersicht (F1), Typical einfügen, Aggregat umbenennen und den Ordnerbaum der
// Blätter. Die Fachlogik liegt im Kern (`mscore::{settings, plantcmd}`); hier stehen Eingaben und Anzeige.
//
// Einstellungen gelten sofort (kein Speichern-Knopf) und stehen in `%APPDATA%\SchemaGPT\einstellungen.json`.

import { open } from "@tauri-apps/plugin-dialog";
import { FolderSimple, GearSix, Keyboard, PencilSimpleLine, Stack } from "@phosphor-icons/react";
import { createContext, useContext, useEffect, useMemo, useState } from "react";
import { setPaperChoice } from "../../commands/settings";
import { chooseScheme, SCHEMES, type SchemeId } from "../../commands/scheme";
import { COMMANDS, execKernel } from "../../commands/registry";
import { settingsIpc, type FolderNode, type FolderRule, type FolderTree, type RenameInfo, type RenamePreview, type Resolved, type TypicalList } from "../../ipc_settings";
import { effectiveTheme, setSheetPref, useSheetPref } from "../../sheet";
import { store, useUi, view } from "../../state";
import { Row } from "../PageDialogs";
import { ICONS } from "../icons";
import { closePanel } from "./index";
import { Check, Seg, useSettings } from "./controls";
import { GridControls } from "./GridControls";
import { ProviderList } from "../../ai/ProviderList";
import { VoiceDialog } from "../../ai/VoiceDialog";
import { SheetThemePicker } from "./SheetThemePicker";
import { Btn, Note, RowAuto, Section, useAction, Win } from "./projectUi";

// Symbole der neuen Befehle (die Tabelle in icons.tsx kennt sie nicht)
Object.assign(ICONS, { "app.settings": GearSix, "app.keys": Keyboard, "pr.typical": Stack, "pr.rename": PencilSimpleLine, "proj.folders": FolderSimple });

// ================================================================== Bausteine

// ================================================================== Tastenübersicht

/** Zeile der Tastenübersicht: Gruppe, Tasten, Wirkung. */
interface KeyRow {
  group: string;
  keys: string;
  what: string;
  tip?: string;
}

/** Tasten, die nicht an einem Befehl des Registers hängen (sie stehen in `App.tsx` und in den Werkzeugen). */
const EXTRA_KEYS: KeyRow[] = [
  { group: "Allgemein", keys: "Strg+K", what: "Befehlszeile (Buchstaben tippen genügt)" },
  { group: "Allgemein", keys: "Enter, Leertaste", what: "Letzten Befehl wiederholen" },
  { group: "Allgemein", keys: "Esc", what: "Vorgang abbrechen, Werkzeug beenden" },
  { group: "Zeichnen", keys: "Tab (Leitung)", what: "Knick wechseln" },
  { group: "Zeichnen", keys: "Ziffern, Enter (Leitung)", what: "Länge tippen und zeichnen" },
  { group: "Zeichnen", keys: "Rechtsklick (Werkzeug)", what: "Vorgang abbrechen, Vieleck beenden" },
  { group: "Bearbeiten", keys: "Pfeiltasten", what: "Auswahl um einen Rasterschritt verschieben (Umschalt: fünf)" },
  { group: "Bearbeiten", keys: "Rechtsklick (Auswahl)", what: "Kontextmenü: Einträge zu Gerät, Leitung, Text und leerer Fläche" },
  { group: "Bearbeiten", keys: "Strg+Klick", what: "Verweis des Geräts folgen" },
  { group: "Navigation", keys: "Maus-Seitentasten", what: "Zurück und vor im Verlauf (wie Alt+←/→)" },
  { group: "Navigation", keys: "Strg+Mausrad", what: "Zoomen" },
  { group: "Navigation", keys: "Mittlere Maustaste ziehen", what: "Ansicht verschieben (läuft beim Loslassen kurz aus)" },
  { group: "Navigation", keys: "Umschalt+Mausrad", what: "Ansicht seitwärts verschieben (breite Blätter)" },
];

const GROUPS: [RegExp, string][] = [
  [/^file\./, "Datei"],
  [/^(edit|nav|xlink)\./, "Bearbeiten"],
  [/^(tool|mod|arr|align|insert)\./, "Zeichnen und Ändern"],
  [/^(view|ws|sheet)\./, "Ansicht und Blätter"],
  [/^(check|sim|rev|out)\./, "Prüfen"],
];

function keyRows(): KeyRow[] {
  const rows: KeyRow[] = [];
  for (const c of COMMANDS) {
    if (!c.keys) continue;
    rows.push({ group: GROUPS.find(([re]) => re.test(c.id))?.[1] ?? "Allgemein", keys: c.keys, what: c.label, tip: c.desc });
  }
  return [...rows, ...EXTRA_KEYS];
}

/** Alle Tastenkürzel, nach Bereich, mit Suchfeld. */
function KeysList({ height }: { height: number }) {
  const [q, setQ] = useState("");
  const rows = useMemo(keyRows, []);
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = rows.filter((r) => words.every((w) => `${r.keys} ${r.what} ${r.group}`.toLowerCase().includes(w)));
  const groups = [...new Set(shown.map((r) => r.group))];
  return (
    <>
      <div style={{ padding: "0 var(--form-pad) 6px" }}>
        <input className="sg-input" autoFocus placeholder="Suchen: Taste oder Befehl" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Tastenkürzel suchen" />
      </div>
      <div style={{ height, overflow: "auto" }}>
        {groups.map((g) => (
          <div key={g}>
            <div className="sg-section" style={{ marginTop: 10 }}>{g}</div>
            {shown.filter((r) => r.group === g).map((r, i) => (
              <div key={i} title={r.tip} style={{ display: "grid", gridTemplateColumns: "1fr auto", gap: 12, alignItems: "center", minHeight: 26, padding: "0 var(--form-pad)" }}>
                <span>{r.what}</span>
                <span className="sg-key" style={{ whiteSpace: "nowrap" }}>{r.keys}</span>
              </div>
            ))}
          </div>
        ))}
        {!groups.length && <Note>Nichts gefunden.</Note>}
      </div>
    </>
  );
}

export function KeysPanel() {
  return (
    <Win title="Tastenkürzel" width={620} onClose={closePanel} footer={<Btn onClick={closePanel}>Schliessen</Btn>}>
      <KeysList height={380} />
    </Win>
  );
}

// ================================================================== Einstellungen

type Cat = "look" | "draw" | "ki" | "folders" | "keys";
const CATS: { id: Cat; label: string }[] = [
  { id: "look", label: "Darstellung" },
  { id: "draw", label: "Zeichnen" },
  { id: "ki", label: "KI" },
  { id: "folders", label: "Ordner" },
  { id: "keys", label: "Tastenkürzel" },
];


/** Gewählte Ordner, die es nicht gibt (`Resolved.missing`): die Zeile zeigt sie rot, es gilt die Vorgabe. */
const MissingDirs = createContext<string[]>([]);

function PathRow({ label, value, shown, onPick, onReset, hint }: { label: string; value: string; shown: string; onPick: (dir: string) => void; onReset: () => void; hint?: string }) {
  const gone = useContext(MissingDirs).includes(value) && !!value;
  const pick = async () => {
    const dir = await open({ directory: true, multiple: false, title: label, defaultPath: value || shown || undefined });
    if (dir && !Array.isArray(dir)) onPick(dir);
  };
  return (
    <RowAuto label={label}>
      <div style={{ display: "grid", gap: 4, minWidth: 0 }}>
        <div style={{ display: "flex", gap: 6, alignItems: "center", minWidth: 0 }}>
          <div className="sg-input is-readonly sg-mono" title={gone ? `Ordner fehlt, es gilt die Vorgabe: ${value}` : value || shown} style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", display: "block", lineHeight: "24px", color: gone ? "var(--danger)" : value ? "var(--ink)" : "var(--ink-muted)" }}>
            {gone ? `fehlt: ${value}` : value || (shown ? `Vorgabe: ${shown}` : "Vorgabe")}
          </div>
          <Btn onClick={() => void pick()}>Ändern …</Btn>
          <Btn disabled={!value} onClick={onReset} title="Wieder die Vorgabe nehmen">Vorgabe</Btn>
        </div>
        {hint && <div className="sg-muted" style={{ fontSize: 11 }}>{hint}</div>}
      </div>
    </RowAuto>
  );
}

export function SettingsPanel() {
  const [s, change, err] = useSettings();
  const [cat, setCat] = useState<Cat>("look");
  const [res, setRes] = useState<Resolved | null>(null);
  const [voiceDlg, setVoiceDlg] = useState(false);
  const pref = useSheetPref();
  const autoDark = useUi((u) => u.paperDark);
  const theme = effectiveTheme(pref, autoDark);
  // die Ordner, die wirklich gelten, nach jeder Änderung neu holen
  useEffect(() => {
    void settingsIpc.resolved().then(setRes).catch(() => undefined);
  }, [s?.paths]);
  if (!s) {
    return (
      <Win title="Einstellungen" width={640} onClose={closePanel} footer={<Btn onClick={closePanel}>Schliessen</Btn>}>
        <Note>Lädt …</Note>
      </Win>
    );
  }
  return (
    <Win title="Einstellungen" width={820} height={560} error={err} onClose={closePanel} footer={<Btn onClick={closePanel}>Schliessen</Btn>} bare>
      <div className="sg-split">
      <div className="sg-split-nav" role="tablist" aria-orientation="vertical" aria-label="Kategorien">
        {CATS.map((c) => (
          <div key={c.id} role="tab" tabIndex={0} aria-selected={c.id === cat} onClick={() => setCat(c.id)} onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && setCat(c.id)}>{c.label}</div>
        ))}
      </div>
      <div className="sg-split-main sg-dlg-body">
        {cat === "look" && (
          <>
            <Section>Farben</Section>
            <Row label="Farbschema">
              <select className="sg-input" aria-label="Farbschema" value={s.ui.scheme || "standard"} onChange={(e) => void chooseScheme(e.target.value as SchemeId)}>
                {SCHEMES.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}
              </select>
            </Row>
            <Row label="Thema">
              <Seg label="Thema" value={s.ui.theme_mode} onChange={(v) => change({ ui: { theme_mode: v } })} options={[{ value: 0, label: "System" }, { value: 1, label: "Hell" }, { value: 2, label: "Dunkel" }]} />
            </Row>
            <Row label="Blatt">
              <Seg label="Blattfarbe" value={s.ui.paper} onChange={(v) => void setPaperChoice(v)} options={[{ value: 0, label: "Hell" }, { value: 1, label: "Dunkel" }, { value: 2, label: "Wie Oberfläche" }]} />
            </Row>
            <Section>Blatt-Vorlage</Section>
            <SheetThemePicker />
            <Check checked={pref.glow ?? theme.glow.on} onChange={(v) => setSheetPref({ glow: v })} hint="Leichter Schein um Auswahl, Fang-Spur und Fangmarke; nur über dem Blatt, nicht im Druck">Schein (Glow)</Check>
            <Section>Blatt</Section>
            <Row label="Scrollen">
              <Seg label="Scrollen" value={s.ui.scroll} onChange={(v) => change({ ui: { scroll: v } })} options={[{ value: "fliessend", label: "Fliessend" }, { value: "seite", label: "Seite" }]} />
            </Row>
          </>
        )}
        {cat === "draw" && (
          <>
            <Section>Leitungen</Section>
            <Check checked={s.sheet.auto_dots} onChange={(v) => change({ sheet: { auto_dots: v } })} hint="Endet eine neue Leitung auf einer anderen, wird der Punkt gesetzt">Verbindungspunkte automatisch</Check>
            <Check checked={s.sheet.retag} onChange={(v) => change({ sheet: { retag: v } })} hint="Kopierte Geräte bekommen die nächste freie Nummer (K1 → K2)">Neue Kennzeichen beim Einfügen</Check>
            <GridControls />
          </>
        )}
        {cat === "ki" && (
          <>
            <Section>Zugang</Section>
            <div className="pv-embed"><ProviderList /></div>
            <Section>Sprache</Section>
            <Row label="Sprachassistent">
              <Btn onClick={() => setVoiceDlg(true)}>Sprache einrichten …</Btn>
            </Row>
            <Section>Neue Aufträge</Section>
            <Row label="Modus">
            <Seg
              label="Modus"
              value={s.tasks.mode}
              onChange={(v) => change({ tasks: { mode: v } })}
              options={[
                { value: "fragen", label: "Fragen" },
                { value: "planen", label: "Planen" },
                { value: "freigabe", label: "Mit Freigabe" },
                ...(s.tasks.allow_auto ? [{ value: "automatisch" as const, label: "Automatisch" }] : []),
              ]}
            />
            </Row>
            <Check checked={s.tasks.plan_multi} onChange={(v) => change({ tasks: { plan_multi: v } })} hint="Auch im Modus Mit Freigabe">Plan ab mehr als einem Blatt freigeben</Check>
            <Check checked={s.tasks.allow_auto} onChange={(v) => change({ tasks: { allow_auto: v, ...(v ? {} : s.tasks.mode === "automatisch" ? { mode: "freigabe" } : {}) } })} hint="Übernimmt Vorschläge selbst, wenn das Prüf-Tor nichts meldet">Modus „Automatisch“ erlauben</Check>
            <Section>Kosten</Section>
            <Row label="Grenze je Auftrag">
              <div className="sg-inline">
                <input className="sg-input sg-mono" type="number" min={0} step={0.5} value={s.tasks.cost_limit} title="0 = keine Grenze" aria-label="Kostengrenze je Auftrag in Dollar" style={{ width: 80 }} onChange={(e) => change({ tasks: { cost_limit: Math.max(0, parseFloat(e.target.value) || 0) } })} />
                <span className="sg-unit">$</span>
              </div>
            </Row>
            <Row label="Grenze je Tag">
              <div className="sg-inline">
                <input className="sg-input sg-mono" type="number" min={0} step={1} value={s.tasks.day_limit} title="Über alle Aufträge; 0 = keine Grenze" aria-label="Tagesgrenze über alle Aufträge in Dollar" style={{ width: 80 }} onChange={(e) => change({ tasks: { day_limit: Math.max(0, parseFloat(e.target.value) || 0) } })} />
                <span className="sg-unit">$</span>
              </div>
            </Row>
            <Section>Melden</Section>
            <Check checked={s.tasks.notify} onChange={(v) => change({ tasks: { notify: v } })} hint="Wenn ein Auftrag fertig ist oder dich braucht und kloxy.ai nicht im Vordergrund ist">Windows-Benachrichtigung</Check>
          </>
        )}
        {cat === "folders" && (
          <MissingDirs.Provider value={res?.missing ?? []}>
            <Section>Symbolbibliotheken</Section>
            {s.paths.libraries.length === 0 && <PathRow label="Standard" value="" shown={res?.libraries[0] ?? ""} onPick={(d) => change({ paths: { libraries: [d] } })} onReset={() => undefined} />}
            {s.paths.libraries.map((l, i) => (
              <PathRow key={l} label={i === 0 ? "Standard" : "Weitere"} value={l} shown="" onPick={(d) => change({ paths: { libraries: s.paths.libraries.map((x, k) => (k === i ? d : x)) } })} onReset={() => change({ paths: { libraries: s.paths.libraries.filter((_, k) => k !== i) } })} />
            ))}
            <div className="sg-note is-under">
              <Btn onClick={() => void open({ directory: true, multiple: false, title: "Symbolbibliothek (Ordner .ewl)" }).then((d) => d && !Array.isArray(d) && !s.paths.libraries.includes(d) && change({ paths: { libraries: [...s.paths.libraries, d] } }))}>Bibliothek hinzufügen …</Btn>
            </div>
            <Section>Vorlagen und Daten</Section>
            <PathRow label="Formulare" value={s.paths.forms_dir} shown={res?.forms ?? ""} onPick={(d) => change({ paths: { forms_dir: d } })} onReset={() => change({ paths: { forms_dir: "" } })} />
            <PathRow label="Artikeldaten" value={s.paths.articles_dir} shown={res?.articles ?? ""} onPick={(d) => change({ paths: { articles_dir: d } })} onReset={() => change({ paths: { articles_dir: "" } })} />
            <PathRow label="Neues Projekt" value={s.paths.template_project} shown="" onPick={(d) => change({ paths: { template_project: d } })} onReset={() => change({ paths: { template_project: "" } })} hint="Vorlage für neue Projekte (Ordner .ewf)" />
            <Section>Firma</Section>
            <PathRow label="Firmenordner" value={s.paths.company_dir} shown={res?.company ?? ""} onPick={(d) => change({ paths: { company_dir: d } })} onReset={() => change({ paths: { company_dir: "" } })} hint="Firmenprofil, Makros, Netze und Standard; kann eine Netzfreigabe sein" />
            <PathRow label="Katalog" value={s.paths.catalog_dir} shown={res?.catalog ?? ""} onPick={(d) => change({ paths: { catalog_dir: d } })} onReset={() => change({ paths: { catalog_dir: "" } })} hint="Aggregattypen und Produkte" />
            <PathRow label="Medien" value={s.paths.media_dir} shown={res?.media ?? ""} onPick={(d) => change({ paths: { media_dir: d } })} onReset={() => change({ paths: { media_dir: "" } })} hint="Ordner mit der Medientabelle (Medien.json)" />
            <Check checked={s.paths.catalog_manager} onChange={(v) => change({ paths: { catalog_manager: v } })}>Ich pflege den Firmenkatalog</Check>
            <Check checked={s.paths.standard_manager} onChange={(v) => change({ paths: { standard_manager: v } })}>Ich pflege den Firmenstandard</Check>
            <Note check>Wer in den Ordner schreiben darf, regeln die Rechte des Laufwerks.</Note>
          </MissingDirs.Provider>
        )}
        {cat === "keys" && <KeysList height={440} />}
      </div>
      </div>
      {voiceDlg && <VoiceDialog onClose={() => setVoiceDlg(false)} />}
    </Win>
  );
}

// ================================================================== Typical einfügen

/** Stelle, an der das Typical sitzen soll: der Zeiger war dort (Kontextmenü), sonst unten links. */
let typicalAt: { page: number; x: number; y: number } | null = null;

/** Fenster „Typical einfügen“ öffnen, mit der Stelle des Rechtsklicks (die Mitte des Typicals). */
export function openTypical(at?: { page: number; x: number; y: number }) {
  typicalAt = at && [at.page, at.x, at.y].every(Number.isFinite) ? at : null;
  store.set({ panel: "pr.typical" });
}

export function TypicalPanel() {
  const [info, setInfo] = useState<TypicalList | null>(null);
  const [sel, setSel] = useState(0);
  const [anl, setAnl] = useState("");
  const { err, busy, run } = useAction();
  const at = typicalAt;
  useEffect(() => {
    void run(async () => {
      const l = await settingsIpc.typicalList();
      setInfo(l);
      setAnl(l.default_plant);
    });
  }, []);
  const t = info?.typicals[sel];
  const page = at?.page ?? info?.page ?? 0;
  const ok = !!t && !!anl.trim() && !!info?.is_project;
  const go = () =>
    run(async () => {
      if (!t) return;
      const place = at ? `;mitte=${at.x},${at.y}` : "";
      const r = await execKernel("pr.typical", `typ=${t.id};anlage=${anl.trim()};blatt=${page}${place}`);
      if (!r.ok) throw new Error(r.message);
      closePanel();
    });
  const pick = () =>
    run(async () => {
      if (!t) return;
      const r = await execKernel("tool.typical", `typ=${t.id};anlage=${anl.trim()}`);
      if (!r.ok) throw new Error(r.message);
      closePanel();
    });
  return (
    <Win
      title="Typical einfügen"
      width={580}
      hint="Fertige Gruppe mit Symbolen, Rohren und Datenpunkten; ein Rückgängig-Schritt."
      error={err || (info && !info.is_project ? "Typicals gibt es nur in Projekten (.ewf)." : info && !(at ? true : info.page_is_principle) ? `Blatt ${info.page} ist kein Prinzipschema: Typicals gehören auf ein Prinzip-Blatt.` : "")}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Abbrechen</Btn>
          {!at && <Btn disabled={busy || !ok} onClick={() => void pick()}>Mit Maus setzen</Btn>}
          <Btn primary disabled={busy || !ok} onClick={() => void go()}>Einfügen</Btn>
        </>
      }
    >
      {!info ? (
        <Note>Wird geladen …</Note>
      ) : (
        <>
          <Section>Typical</Section>
          <div style={{ display: "grid", gap: 2, padding: "0 var(--form-pad)" }}>
            {info.typicals.map((x, i) => (
              <div key={x.id} role="button" tabIndex={0} className={`sg-mi${i === sel ? " is-hover" : ""}`} style={{ gridTemplateColumns: "1fr", fontWeight: i === sel ? 600 : 400, borderRadius: 2 }} onClick={() => setSel(i)} onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && setSel(i)}>
                {x.name}
              </div>
            ))}
          </div>
          {t && (
            <>
              <Note>{t.description}</Note>
              <Note>Aggregate: {t.aggregates.join(", ") || "keine"}, {t.pipes} Rohre, etwa {Math.round(t.size[0])} × {Math.round(t.size[1])} pt</Note>
            </>
          )}
          <Section>Ziel</Section>
          <Row label="Anlage">
            <div style={{ display: "flex", gap: 6 }}>
              <input className="sg-input sg-mono" value={anl} placeholder="z. B. H12" onChange={(e) => setAnl(e.target.value)} aria-label="Anlage" />
              {info.plants.length > 0 && (
                <select className="sg-input" style={{ width: 140 }} value="" aria-label="Anlage aus dem Projekt" onChange={(e) => e.target.value && setAnl(e.target.value)}>
                  <option value="">aus Projekt …</option>
                  {info.plants.map((p) => <option key={p} value={p}>{p}</option>)}
                </select>
              )}
            </div>
          </Row>
          <Note under>Blatt {page}: {at ? `Mitte bei ${Math.round(at.x)} / ${Math.round(at.y)}` : "unten links"}</Note>
        </>
      )}
    </Win>
  );
}

// ================================================================== Aggregat umbenennen

export function RenamePanel() {
  const [info, setInfo] = useState<RenameInfo | null>(null);
  const [id, setId] = useState<number | null>(null);
  const [num, setNum] = useState("");
  const [name, setName] = useState("");
  const [prev, setPrev] = useState<RenamePreview | null>(null);
  const { err, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      const i = await settingsIpc.renameInfo();
      setInfo(i);
      pick(i, i.selected);
    });
  }, []);
  const pick = (i: RenameInfo, to: number | null) => {
    const a = i.rows.find((r) => r.id === to);
    setId(to);
    setNum(a ? String(parseInt(a.num, 10)) : "");
    setName(a?.name ?? "");
  };
  // Vorschau nach jeder Eingabe (der Kern ändert dabei nichts)
  useEffect(() => {
    if (id === null) return;
    let alive = true;
    const t = setTimeout(() => void settingsIpc.renamePreview(id, num.trim() || null, name).then((p) => alive && setPrev(p)).catch(() => undefined), 120);
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, [id, num, name]);
  const a = info?.rows.find((r) => r.id === id);
  const go = () =>
    run(async () => {
      if (id === null) return;
      // ein Semikolon würde das Argument zerschneiden
      const r = await execKernel("pr.rename", `id=${id};nummer=${num.trim()};name=${name.replace(/;/g, ",")}`);
      if (!r.ok) throw new Error(r.message);
      closePanel();
    });
  return (
    <Win
      title="Aggregat umbenennen"
      width={560}
      hint="Ändert Anlagenmodell und Spaltentitel; Kennzeichen und freie Texte bleiben."
      error={err || (info && !info.is_project ? "Umbenennen geht nur in einem Projekt." : info && info.rows.length === 0 ? "Im Projekt sind noch keine Aggregate." : "")}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Abbrechen</Btn>
          <Btn primary disabled={busy || !prev?.ok} onClick={() => void go()}>Umbenennen</Btn>
        </>
      }
    >
      {!info ? (
        <Note>Wird geladen …</Note>
      ) : (
        <>
          <Row label="Aggregat">
            <select className="sg-input" value={id ?? ""} aria-label="Aggregat" onChange={(e) => pick(info, parseInt(e.target.value, 10))}>
              {info.rows.map((r) => <option key={r.id} value={r.id}>{`=${r.anl}  ${r.tag}  ${r.name}`}</option>)}
            </select>
          </Row>
          <Row label="Nummer">
            <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
              <span className="sg-mono" style={{ color: "var(--ink-muted)" }}>{a?.code}</span>
              <input className="sg-input sg-mono" style={{ width: 96 }} value={num} placeholder="z. B. 5" onChange={(e) => setNum(e.target.value)} aria-label="Nummer" />
            </div>
          </Row>
          <Row label="Bezeichnung"><input className="sg-input" value={name} placeholder="z. B. Umwälzpumpe" onChange={(e) => setName(e.target.value)} aria-label="Bezeichnung" /></Row>
          <Section>Was sich ändert</Section>
          <div style={{ minHeight: 120, display: "grid", gap: 2, alignContent: "start", padding: "0 var(--form-pad)" }}>
            {!prev ? null : prev.ok ? (
              <>
                <div className="sg-mono">{prev.old_tag} {prev.old_name}  →  {prev.new_tag} {prev.new_name}</div>
                {prev.edits.length === 0 && <div className="sg-muted">Im Schema steht das Aggregat nirgends, nur das Modell ändert sich.</div>}
                {prev.edits.slice(0, 5).map((e, i) => (
                  <div key={i} className="sg-muted" style={{ fontSize: 11 }}>Blatt {e.page}: {e.old} → {e.new}</div>
                ))}
                {prev.edits.length > 5 && <div className="sg-muted" style={{ fontSize: 11 }}>… und {prev.edits.length - 5} weitere</div>}
              </>
            ) : (
              <div style={{ color: prev.message.startsWith("Nummer und Bezeichnung") ? "var(--ink-muted)" : "var(--danger)" }}>{prev.message}</div>
            )}
          </div>
        </>
      )}
    </Win>
  );
}

// ================================================================== Ordner der Blätter

const flat = (n: FolderNode[], depth = 0): { n: FolderNode; depth: number }[] => n.flatMap((x) => [{ n: x, depth }, ...flat(x.children, depth + 1)]);

export function FoldersPanel() {
  const [tree, setTree] = useState<FolderTree | null>(null);
  const [sel, setSel] = useState<number | null>(null);
  const [name, setName] = useState("");
  const [rule, setRule] = useState({ anl: "", ort: "", from: "", to: "", text: "" });
  const [add, setAdd] = useState("");
  const { err, busy, run } = useAction();
  const load = async () => {
    const t = await settingsIpc.foldersTree();
    setTree(t);
    return t;
  };
  useEffect(() => {
    void run(async () => void (await load()));
  }, []);
  const rows = tree ? flat(tree.roots) : [];
  const cur = rows.find((r) => r.n.id === sel)?.n ?? null;
  // Regel des gewählten intelligenten Ordners in die Felder
  useEffect(() => {
    const r: FolderRule | null = cur?.rule ?? null;
    if (r) setRule({ anl: r.anl, ort: r.ort, from: r.from?.toString() ?? "", to: r.to?.toString() ?? "", text: r.text });
  }, [sel, cur?.rule_text]);
  const ruleArg = `anl=${rule.anl};ort=${rule.ort};von=${rule.from};bis=${rule.to};text=${rule.text.replace(/;/g, ",")}`;
  const op = (arg: string, after?: (t: FolderTree) => void) =>
    run(async () => {
      const r = await execKernel("proj.folders", arg);
      if (!r.ok) throw new Error(r.message);
      const t = await load();
      after?.(t);
    });
  const clean = name.trim().replace(/;/g, ",");
  const show = (num: number) => {
    closePanel();
    view.sheet?.scrollToPage(num);
  };
  return (
    <Win
      title="Ordner der Blätter"
      width={680}
      height={470}
      hint="Eigener Baum über den Blättern; ein Blatt darf in mehreren Ordnern liegen."
      error={err || (tree && !tree.available ? "Ordner für Blätter gibt es nur in Projekten (.ewf)." : "")}
      onClose={closePanel}
      footer={<Btn onClick={closePanel}>Schliessen</Btn>}
    >
      {!tree ? (
        <Note>Wird geladen …</Note>
      ) : (
        <div style={{ display: "grid", gridTemplateColumns: "230px 1fr", gap: 12, padding: "0 var(--form-pad)", minHeight: 0 }}>
          <div style={{ display: "grid", gap: 6, alignContent: "start" }}>
            <div role="tree" aria-label="Ordner" style={{ border: "1px solid var(--line)", borderRadius: 2, height: 250, overflow: "auto" }}>
              {rows.length === 0 && <div className="sg-muted" style={{ padding: 8 }}>Noch keine Ordner.</div>}
              {rows.map(({ n, depth }) => (
                <div key={n.id} role="treeitem" aria-selected={n.id === sel} className={`sg-mi${n.id === sel ? " is-hover" : ""}`} style={{ gridTemplateColumns: "1fr auto", padding: `3px 8px 3px ${8 + depth * 14}px`, cursor: "pointer" }} onClick={() => { setSel(n.id); setName(n.name); }}>
                  <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontWeight: n.smart ? 400 : 600, fontStyle: n.smart ? "italic" : undefined }}>{n.name}</span>
                  <span className="sg-muted" style={{ fontSize: 11 }}>{n.pages.length}</span>
                </div>
              ))}
            </div>
            <input className="sg-input" value={name} placeholder="Name" onChange={(e) => setName(e.target.value)} aria-label="Name des Ordners" />
            <div style={{ display: "flex", flexWrap: "wrap", gap: 4 }}>
              <Btn disabled={busy || !clean} onClick={() => void op(`aktion=neu;name=${clean}`, (t) => setSel(flat(t.roots).at(-1)?.n.id ?? null))}>Neu</Btn>
              <Btn disabled={busy || !clean || sel === null} onClick={() => void op(`aktion=neu;name=${clean};eltern=${sel}`)}>Unterordner</Btn>
              <Btn disabled={busy || !clean || sel === null || clean === cur?.name} onClick={() => void op(`aktion=umbenennen;id=${sel};name=${clean}`)}>Umbenennen</Btn>
              <Btn danger disabled={busy || sel === null} onClick={() => void op(`aktion=loeschen;id=${sel}`, () => setSel(null))}>Löschen</Btn>
            </div>
            {rows.length === 0 && <Btn disabled={busy} onClick={() => void op("aktion=standard")}>Standardordner anlegen</Btn>}
            {tree.missing > 0 && <Btn disabled={busy} onClick={() => void op("aktion=abgleich;fehlende=ja")}>{tree.missing} fehlende Einträge entfernen</Btn>}
          </div>
          <div style={{ display: "grid", gap: 6, alignContent: "start", minWidth: 0 }}>
            {!cur ? (
              <>
                <Note>Ordner wählen, oder links einen Namen eintippen und „Neu“ wählen.</Note>
                <Section>Intelligenter Ordner</Section>
                <RuleFields rule={rule} setRule={setRule} />
                <div><Btn disabled={busy || !clean} onClick={() => void op(`aktion=intelligent;name=${clean};${ruleArg}`)}>Intelligenten Ordner anlegen</Btn></div>
              </>
            ) : (
              <>
                <div className="sg-muted" style={{ fontWeight: 600 }}>{cur.name}{cur.smart ? `, intelligent: ${cur.rule_text}` : ""}</div>
                {cur.smart && (
                  <>
                    <RuleFields rule={rule} setRule={setRule} />
                    <div><Btn disabled={busy} onClick={() => void op(`aktion=regel;id=${cur.id};${ruleArg}`)}>Regel ändern</Btn></div>
                  </>
                )}
                <div role="list" aria-label="Blätter des Ordners" style={{ border: "1px solid var(--line)", borderRadius: 2, height: cur.smart ? 120 : 190, overflow: "auto" }}>
                  {cur.pages.length === 0 && <div className="sg-muted" style={{ padding: 8 }}>{cur.smart ? "Kein Blatt passt zur Regel." : "Noch kein Blatt in diesem Ordner."}</div>}
                  {cur.pages.map((p) => (
                    <div key={p.num} role="listitem" className="sg-mi" style={{ gridTemplateColumns: "1fr auto auto", padding: "3px 8px", opacity: p.missing ? 0.55 : 1 }}>
                      <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{p.missing ? "(fehlt) " : ""}Blatt {p.num}, {p.title}</span>
                      <Btn disabled={p.missing} onClick={() => show(p.num)}>Zeigen</Btn>
                      {!cur.smart && <Btn onClick={() => void op(`aktion=blatt_weg;id=${cur.id};blatt=${p.num}`)}>Entfernen</Btn>}
                    </div>
                  ))}
                </div>
                {!cur.smart && (
                  <div style={{ display: "flex", gap: 6 }}>
                    <select className="sg-input" value={add} aria-label="Blatt hinzufügen" onChange={(e) => setAdd(e.target.value)}>
                      <option value="">Blatt hinzufügen …</option>
                      {tree.pages.filter((p) => !cur.pages.some((x) => x.num === p.num)).map((p) => <option key={p.num} value={p.num}>{`Blatt ${p.num}, ${p.title}`}</option>)}
                    </select>
                    <Btn disabled={busy || !add} onClick={() => void op(`aktion=blatt_dazu;id=${cur.id};blatt=${add}`, () => setAdd(""))}>Ablegen</Btn>
                  </div>
                )}
              </>
            )}
            <div className="sg-muted" style={{ fontSize: 11 }}>{tree.unsorted.length} von {tree.pages.length} Blättern liegen in keinem Ordner.</div>
          </div>
        </div>
      )}
    </Win>
  );
}

function RuleFields({ rule, setRule }: { rule: { anl: string; ort: string; from: string; to: string; text: string }; setRule: (r: { anl: string; ort: string; from: string; to: string; text: string }) => void }) {
  const f = (k: keyof typeof rule, label: string, w?: number) => (
    <label style={{ display: "grid", gap: 2, fontSize: 11, color: "var(--ink-muted)" }}>
      {label}
      <input className="sg-input sg-mono" style={w ? { width: w } : undefined} value={rule[k]} onChange={(e) => setRule({ ...rule, [k]: e.target.value })} aria-label={label} />
    </label>
  );
  return (
    <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
      {f("anl", "Anlage", 80)}
      {f("ort", "Ort", 80)}
      {f("from", "Blatt von", 70)}
      {f("to", "bis", 70)}
      {f("text", "Wort im Titel", 120)}
    </div>
  );
}

export const SETTINGS_PANELS = { "app.settings": SettingsPanel, "app.keys": KeysPanel, "pr.typical": TypicalPanel, "pr.rename": RenamePanel, "proj.folders": FoldersPanel };
