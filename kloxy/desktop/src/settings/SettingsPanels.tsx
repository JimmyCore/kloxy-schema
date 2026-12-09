// Windows for the settings (Ctrl+,), the key list (F1), insert typical, rename aggregate and the folder tree of the
// sheets. The domain logic is in the core (`kxcore::{settings, plantcmd}`) and in `settingsLogic.ts`; this file holds
// inputs and display.
//
// Settings apply at once (no save button) and live in `%APPDATA%\SchemaGPT\einstellungen.json`.

import { open } from "@tauri-apps/plugin-dialog";
import { FolderSimple, GearSix, Keyboard, PencilSimpleLine, Stack } from "@phosphor-icons/react";
import { createContext, useContext, useEffect, useMemo, useState } from "react";
import { setPaperChoice } from "../commands/settings";
import { chooseScheme, SCHEMES, type SchemeId } from "../commands/scheme";
import { COMMANDS, execKernel } from "../commands/registry";
import { settingsIpc, type FolderRule, type FolderTree, type RenameInfo, type RenamePreview, type Resolved, type TypicalList } from "./ipc";
import { addablePages, allowAutoPatch, cleanFolderName, costLimit, EMPTY_RULE, filterKeyRows, flatFolders, folderArg, foldersError, folderTitle, keyRows, aggregateLabel, pathRowText, previewEdits, previewIsHint, renameArg, renameError, renameFields, ruleFields, typicalCanInsert, typicalError, typicalInsertArg, typicalPage, typicalPickArg, typicalPlace, typicalPlaceText, typicalSummary, unsortedText, type RuleFields } from "./settingsLogic";
import { effectiveTheme, setSheetPref, useSheetPref } from "../sheet";
import { store, useUi, view } from "../state";
import { Row } from "../project/PageDialogs";
import { ICONS } from "../shell/icons";
import { closePanel } from "../shell/panels/index";
import { Check, Seg, useSettings } from "./controls";
import { GridControls } from "./GridControls";
import { ProviderList } from "../ai/ProviderList";
import { VoiceDialog } from "../ai/VoiceDialog";
import { SheetThemePicker } from "./SheetThemePicker";
import { LibrariesPane } from "../symbols/LibrariesPane";
import { Btn, Note, RowAuto, Section, useAction, Win } from "../project/projectUi";

// icons of the new commands (the table in icons.tsx does not know them)
Object.assign(ICONS, { "app.settings": GearSix, "app.keys": Keyboard, "pr.typical": Stack, "pr.rename": PencilSimpleLine, "proj.folders": FolderSimple });

// ================================================================== Key list

/** All key shortcuts by area, with a search field. */
function KeysList({ height }: { height: number }) {
  const [q, setQ] = useState("");
  const rows = useMemo(() => keyRows(COMMANDS), []);
  const { shown, groups } = filterKeyRows(rows, q);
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

// ================================================================== Settings

type Cat = "look" | "draw" | "ki" | "libs" | "folders" | "keys";
const CATS: { id: Cat; label: string }[] = [
  { id: "look", label: "Darstellung" },
  { id: "draw", label: "Zeichnen" },
  { id: "ki", label: "KI" },
  { id: "libs", label: "Bibliotheken" },
  { id: "folders", label: "Ordner" },
  { id: "keys", label: "Tastenkürzel" },
];

/** Chosen folders that do not exist (`Resolved.missing`): the row shows them red, the default applies. */
const MissingDirs = createContext<string[]>([]);

function PathRow({ label, value, shown, onPick, onReset, hint }: { label: string; value: string; shown: string; onPick: (dir: string) => void; onReset: () => void; hint?: string }) {
  const { gone, title, text } = pathRowText(useContext(MissingDirs), value, shown);
  const pick = async () => {
    const dir = await open({ directory: true, multiple: false, title: label, defaultPath: value || shown || undefined });
    if (dir && !Array.isArray(dir)) onPick(dir);
  };
  return (
    <RowAuto label={label}>
      <div style={{ display: "grid", gap: 4, minWidth: 0 }}>
        <div style={{ display: "flex", gap: 6, alignItems: "center", minWidth: 0 }}>
          <div className="sg-input is-readonly sg-mono" title={title} style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", display: "block", lineHeight: "24px", color: gone ? "var(--danger)" : value ? "var(--ink)" : "var(--ink-muted)" }}>
            {text}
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
  // fetch the folders that really apply after every change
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
            <Check checked={s.tasks.allow_auto} onChange={(v) => change({ tasks: allowAutoPatch(v, s.tasks.mode) })} hint="Übernimmt Vorschläge selbst, wenn das Prüf-Tor nichts meldet">Modus „Automatisch“ erlauben</Check>
            <Section>Kosten</Section>
            <Row label="Grenze je Auftrag">
              <div className="sg-inline">
                <input className="sg-input sg-mono" type="number" min={0} step={0.5} value={s.tasks.cost_limit} title="0 = keine Grenze" aria-label="Kostengrenze je Auftrag in Dollar" style={{ width: 80 }} onChange={(e) => change({ tasks: { cost_limit: costLimit(e.target.value) } })} />
                <span className="sg-unit">$</span>
              </div>
            </Row>
            <Row label="Grenze je Tag">
              <div className="sg-inline">
                <input className="sg-input sg-mono" type="number" min={0} step={1} value={s.tasks.day_limit} title="Über alle Aufträge; 0 = keine Grenze" aria-label="Tagesgrenze über alle Aufträge in Dollar" style={{ width: 80 }} onChange={(e) => change({ tasks: { day_limit: costLimit(e.target.value) } })} />
                <span className="sg-unit">$</span>
              </div>
            </Row>
            <Section>Melden</Section>
            <Check checked={s.tasks.notify} onChange={(v) => change({ tasks: { notify: v } })} hint="Wenn ein Auftrag fertig ist oder dich braucht und kloxy.ai nicht im Vordergrund ist">Windows-Benachrichtigung</Check>
          </>
        )}
        {cat === "folders" && (
          <MissingDirs.Provider value={res?.missing ?? []}>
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
        {cat === "libs" && <LibrariesPane />}
        {cat === "keys" && <KeysList height={440} />}
      </div>
      </div>
      {voiceDlg && <VoiceDialog onClose={() => setVoiceDlg(false)} />}
    </Win>
  );
}

// ================================================================== Insert typical

/** Place where the typical goes: the pointer was there (context menu), else bottom left. */
let typicalAt: { page: number; x: number; y: number } | null = null;

/** Open the "insert typical" window with the place of the right click (the middle of the typical). */
export function openTypical(at?: { page: number; x: number; y: number }) {
  typicalAt = typicalPlace(at);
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
  const page = typicalPage(at, info);
  const ok = typicalCanInsert(t, anl, info);
  const go = () =>
    run(async () => {
      if (!t) return;
      const r = await execKernel("pr.typical", typicalInsertArg(t.id, anl, page, at));
      if (!r.ok) throw new Error(r.message);
      closePanel();
    });
  const pick = () =>
    run(async () => {
      if (!t) return;
      const r = await execKernel("tool.typical", typicalPickArg(t.id, anl));
      if (!r.ok) throw new Error(r.message);
      closePanel();
    });
  return (
    <Win
      title="Typical einfügen"
      width={580}
      hint="Fertige Gruppe mit Symbolen, Rohren und Datenpunkten; ein Rückgängig-Schritt."
      error={err || typicalError(info, !!at)}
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
              <Note>{typicalSummary(t)}</Note>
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
          <Note under>{typicalPlaceText(page, at)}</Note>
        </>
      )}
    </Win>
  );
}

// ================================================================== Rename aggregate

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
    const f = renameFields(i, to);
    setId(to);
    setNum(f.num);
    setName(f.name);
  };
  // preview after every input (the core changes nothing)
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
      const r = await execKernel("pr.rename", renameArg(id, num, name));
      if (!r.ok) throw new Error(r.message);
      closePanel();
    });
  return (
    <Win
      title="Aggregat umbenennen"
      width={560}
      hint="Ändert Anlagenmodell und Spaltentitel; Kennzeichen und freie Texte bleiben."
      error={err || renameError(info)}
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
              {info.rows.map((r) => <option key={r.id} value={r.id}>{aggregateLabel(r)}</option>)}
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
                {previewEdits(prev).shown.map((e, i) => (
                  <div key={i} className="sg-muted" style={{ fontSize: 11 }}>Blatt {e.page}: {e.old} → {e.new}</div>
                ))}
                {previewEdits(prev).more > 0 && <div className="sg-muted" style={{ fontSize: 11 }}>… und {previewEdits(prev).more} weitere</div>}
              </>
            ) : (
              <div style={{ color: previewIsHint(prev) ? "var(--ink-muted)" : "var(--danger)" }}>{prev.message}</div>
            )}
          </div>
        </>
      )}
    </Win>
  );
}

// ================================================================== Sheet folders

export function FoldersPanel() {
  const [tree, setTree] = useState<FolderTree | null>(null);
  const [sel, setSel] = useState<number | null>(null);
  const [name, setName] = useState("");
  const [rule, setRule] = useState<RuleFields>(EMPTY_RULE);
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
  const rows = tree ? flatFolders(tree.roots) : [];
  const cur = rows.find((r) => r.n.id === sel)?.n ?? null;
  // rule of the chosen smart folder into the fields
  useEffect(() => {
    const r: FolderRule | null = cur?.rule ?? null;
    if (r) setRule(ruleFields(r));
  }, [sel, cur?.rule_text]);
  const op = (arg: string, after?: (t: FolderTree) => void) =>
    run(async () => {
      const r = await execKernel("proj.folders", arg);
      if (!r.ok) throw new Error(r.message);
      const t = await load();
      after?.(t);
    });
  const clean = cleanFolderName(name);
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
      error={err || foldersError(tree)}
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
              <Btn disabled={busy || !clean} onClick={() => void op(folderArg.create(clean), (t) => setSel(flatFolders(t.roots).at(-1)?.n.id ?? null))}>Neu</Btn>
              <Btn disabled={busy || !clean || sel === null} onClick={() => void op(folderArg.create(clean, sel!))}>Unterordner</Btn>
              <Btn disabled={busy || !clean || sel === null || clean === cur?.name} onClick={() => void op(folderArg.rename(sel!, clean))}>Umbenennen</Btn>
              <Btn danger disabled={busy || sel === null} onClick={() => void op(folderArg.remove(sel!), () => setSel(null))}>Löschen</Btn>
            </div>
            {rows.length === 0 && <Btn disabled={busy} onClick={() => void op(folderArg.standard)}>Standardordner anlegen</Btn>}
            {tree.missing > 0 && <Btn disabled={busy} onClick={() => void op(folderArg.cleanup)}>{tree.missing} fehlende Einträge entfernen</Btn>}
          </div>
          <div style={{ display: "grid", gap: 6, alignContent: "start", minWidth: 0 }}>
            {!cur ? (
              <>
                <Note>Ordner wählen, oder links einen Namen eintippen und „Neu“ wählen.</Note>
                <Section>Intelligenter Ordner</Section>
                <RuleInputs rule={rule} setRule={setRule} />
                <div><Btn disabled={busy || !clean} onClick={() => void op(folderArg.smart(clean, rule))}>Intelligenten Ordner anlegen</Btn></div>
              </>
            ) : (
              <>
                <div className="sg-muted" style={{ fontWeight: 600 }}>{folderTitle(cur)}</div>
                {cur.smart && (
                  <>
                    <RuleInputs rule={rule} setRule={setRule} />
                    <div><Btn disabled={busy} onClick={() => void op(folderArg.rule(cur.id, rule))}>Regel ändern</Btn></div>
                  </>
                )}
                <div role="list" aria-label="Blätter des Ordners" style={{ border: "1px solid var(--line)", borderRadius: 2, height: cur.smart ? 120 : 190, overflow: "auto" }}>
                  {cur.pages.length === 0 && <div className="sg-muted" style={{ padding: 8 }}>{cur.smart ? "Kein Blatt passt zur Regel." : "Noch kein Blatt in diesem Ordner."}</div>}
                  {cur.pages.map((p) => (
                    <div key={p.num} role="listitem" className="sg-mi" style={{ gridTemplateColumns: "1fr auto auto", padding: "3px 8px", opacity: p.missing ? 0.55 : 1 }}>
                      <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{p.missing ? "(fehlt) " : ""}Blatt {p.num}, {p.title}</span>
                      <Btn disabled={p.missing} onClick={() => show(p.num)}>Zeigen</Btn>
                      {!cur.smart && <Btn onClick={() => void op(folderArg.removePage(cur.id, p.num))}>Entfernen</Btn>}
                    </div>
                  ))}
                </div>
                {!cur.smart && (
                  <div style={{ display: "flex", gap: 6 }}>
                    <select className="sg-input" value={add} aria-label="Blatt hinzufügen" onChange={(e) => setAdd(e.target.value)}>
                      <option value="">Blatt hinzufügen …</option>
                      {addablePages(tree, cur).map((p) => <option key={p.num} value={p.num}>{`Blatt ${p.num}, ${p.title}`}</option>)}
                    </select>
                    <Btn disabled={busy || !add} onClick={() => void op(folderArg.addPage(cur.id, add), () => setAdd(""))}>Ablegen</Btn>
                  </div>
                )}
              </>
            )}
            <div className="sg-muted" style={{ fontSize: 11 }}>{unsortedText(tree)}</div>
          </div>
        </div>
      )}
    </Win>
  );
}

function RuleInputs({ rule, setRule }: { rule: RuleFields; setRule: (r: RuleFields) => void }) {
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
