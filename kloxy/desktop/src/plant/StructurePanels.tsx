// Fenster für Anlage und Blatt: Neue Anlage, Anlage/Ort ändern, Ebenen (== ++), Blatt-Eigenschaften, zuletzt geöffnete
// Projekte. Die Fachlogik liegt im Kern (`kxcore::structure`); hier stehen nur Eingaben und Anzeige.

import { Buildings, ClockCounterClockwise, FileArrowDown, Sliders, TreeStructure } from "@phosphor-icons/react";
import { useEffect, useMemo, useState } from "react";
import { applyPages, guardUnsaved, showWorkspace } from "../commands/open";
import { core } from "../ipc";
import { structure, type LevelsInfo, type PageProps, type Recent, type SheetChoice, type StructOut, type StructureInfo } from "./ipc_structure";
import { store, useUi } from "../state";
import { Row } from "../project/PageDialogs";
import { ICONS } from "../shell/icons";
import { closePanel } from "../shell/panels/index";
import { Btn, Note, RowAuto, Section, syncPage, useAction, Win } from "../project/projectUi";

// Symbole der neuen Befehle (die Tabelle in icons.tsx kennt sie nicht)
Object.assign(ICONS, { "proj.plant.new": Buildings, "proj.plant.change": Buildings, "proj.levels": TreeStructure, "sheet.props": Sliders, "sheet.template": FileArrowDown, "file.recent": ClockCounterClockwise });

/** Blattliste und Meldung nach einer Änderung übernehmen (neue Blätter, geänderte Titel, Blattart). */
function applyOut(o: StructOut, goto = 0) {
  applyPages(o.info, goto, o.message);
}

/** Eigenschaften des Blatts `page` öffnen (aus Blattliste, Inspektor, Befehl). */
export function openPageProps(page: number) {
  store.set({ dialogPage: page, panel: "sheet.props" });
}

/** Blatt als Vorlage in den Firmenordner `Vorlagen` (Ordner und Name im Dialog). */
export async function savePageTemplate(page: number) {
  store.set({ dialog: "template-save", dialogPage: page });
}

/** Ein zuletzt geöffnetes Projekt öffnen (fragt bei Ungespeichertem nach). */
function openRecent(path: string, then?: () => void) {
  guardUnsaved(async (discard) => {
    try {
      showWorkspace(await core.openProject(path, discard));
      then?.();
    } catch (e) {
      store.set({ message: String(e) });
    }
  });
}

const sel = (v: string, onChange: (v: string) => void, options: { value: string; label: string }[], label: string) => (
  <select className="sg-input" value={v} aria-label={label} onChange={(e) => onChange(e.target.value)}>
    {options.length === 0 && <option value="">Keine gefunden</option>}
    {options.map((o) => (
      <option key={o.value} value={o.value}>{o.label}</option>
    ))}
  </select>
);

const Plants = ({ info }: { info: StructureInfo }) => {
  const list = info.groups.filter((g) => g.anl || g.ort);
  if (list.length === 0) return null;
  return (
    <Note>
      Vorhanden: {list.map((g) => `${g.anl ? "=" + g.anl : ""}${g.ort ? " +" + g.ort : ""} (${g.pages.length} Bl.)`).join(", ")}
    </Note>
  );
};

// ================================================================== Neue Anlage

export function NewPlantPanel() {
  const [info, setInfo] = useState<StructureInfo | null>(null);
  const [trade, setTrade] = useState(0);
  const [anl, setAnl] = useState("");
  const [name, setName] = useState("");
  const [ort, setOrt] = useState("");
  const [first, setFirst] = useState("");
  const [titles, setTitles] = useState("");
  const [form, setForm] = useState("");
  const { err, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      const x = await structure.info();
      setInfo(x);
      setAnl(x.suggest_anl);
      setFirst(String(x.suggest_first));
      setTitles(x.trades[0]?.sheets.join("\n") ?? "");
      setForm(x.default_form || x.forms[0]?.path || "");
    });
  }, []);
  const pickTrade = (i: number) => {
    if (!info) return;
    setTrade(i);
    const t = info.trades[i];
    setTitles(t.sheets.join("\n"));
    // der Anfangsbuchstabe folgt dem Gewerk, solange das Kennzeichen kurz ist (H12 → L12)
    if (anl.length <= 3) setAnl(`${t.letter}${anl.replace(/^[A-Za-z]+/, "")}`);
  };
  const rows = titles.split("\n").map((t) => t.trim()).filter(Boolean);
  const firstN = /^\d+$/.test(first.trim()) ? parseInt(first, 10) : NaN;
  const ok = !!anl.trim() && !isNaN(firstN) && rows.length > 0 && !!form && !!info?.is_project;
  const go = () =>
    run(async () => {
      const o = await structure.plantNew({ anl, ort, name, first: firstN, titles: rows, form });
      applyOut(o, o.pages[0] ?? 0);
      closePanel();
    });
  return (
    <Win
      title="Neue Anlage"
      width={560}
      hint="Geräte auf diesen Blättern erhalten =Anlage +Ort."
      error={err || (info && !info.is_project ? "Anlagen gibt es nur in Projekten (.ewf), nicht im Einzelblatt." : "")}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Abbrechen</Btn>
          <Btn primary disabled={busy || !ok} onClick={() => void go()}>Anlegen</Btn>
        </>
      }
    >
      {!info ? (
        <Note>Wird geladen …</Note>
      ) : (
        <>
          <Section>Anlage</Section>
          <Row label="Gewerk">{sel(String(trade), (v) => pickTrade(parseInt(v, 10)), info.trades.map((t, i) => ({ value: String(i), label: `${t.letter} – ${t.name}` })), "Gewerk")}</Row>
          <Row label="Anlage (=)"><input className="sg-input sg-mono" autoFocus value={anl} placeholder="z. B. H12" onChange={(e) => setAnl(e.target.value)} aria-label="Anlage" /></Row>
          <Row label="Bezeichnung"><input className="sg-input" value={name} placeholder="z. B. Heizgruppe Nord" onChange={(e) => setName(e.target.value)} aria-label="Bezeichnung" /></Row>
          <Row label="Ort (+)"><input className="sg-input sg-mono" value={ort} placeholder="z. B. SGK01" onChange={(e) => setOrt(e.target.value)} aria-label="Ort" /></Row>
          <Section>Blätter</Section>
          <Row label="Erstes Blatt"><input className="sg-input sg-mono" value={first} onChange={(e) => setFirst(e.target.value)} aria-label="Erstes Blatt" /></Row>
          <RowAuto label="Titel">
            <textarea className="sg-input" style={{ height: 112, padding: "4px 6px", resize: "none", display: "block", font: "inherit" }} value={titles} onChange={(e) => setTitles(e.target.value)} aria-label="Titel der Blätter" spellCheck={false} />
          </RowAuto>
          <Note under>Ein Blatt je Zeile: {rows.length} Blatt{rows.length === 1 ? "" : "er"}.</Note>
          <Row label="Formular">{sel(form, setForm, info.forms.map((f) => ({ value: f.path, label: f.name })), "Formular")}</Row>
          <Plants info={info} />
        </>
      )}
    </Win>
  );
}

// ================================================================== Anlage/Ort ändern

export function ChangePlantPanel() {
  const cur = useUi((s) => s.page);
  const [info, setInfo] = useState<StructureInfo | null>(null);
  const [from, setFrom] = useState(String(cur || ""));
  const [to, setTo] = useState(String(cur || ""));
  const [doAnl, setDoAnl] = useState(true);
  const [doOrt, setDoOrt] = useState(false);
  const [anl, setAnl] = useState("");
  const [ort, setOrt] = useState("");
  const { err, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      const x = await structure.info();
      setInfo(x);
      if (!cur) {
        setFrom(String(x.first_page));
        setTo(String(x.last_page));
      }
    });
  }, []);
  const f = /^\d+$/.test(from.trim()) ? parseInt(from, 10) : NaN;
  const t = /^\d+$/.test(to.trim()) ? parseInt(to, 10) : NaN;
  const ok = !isNaN(f) && !isNaN(t) && f <= t && (doAnl || doOrt) && !!info?.is_project;
  const go = () =>
    run(async () => {
      const o = await structure.plantChange(f, t, doAnl ? anl : undefined, doOrt ? ort : undefined);
      applyOut(o);
      closePanel();
    });
  return (
    <Win
      title="Anlage / Ort ändern"
      width={520}
      hint="Gerätekennzeichen folgen; leer entfernt den Wert."
      error={err || (info && !info.is_project ? "Anlagen und Orte gibt es nur in Projekten (.ewf)." : "")}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Abbrechen</Btn>
          <Btn primary disabled={busy || !ok} onClick={() => void go()}>Ändern</Btn>
        </>
      }
    >
      {!info ? (
        <Note>Wird geladen …</Note>
      ) : (
        <>
          <Section>Blätter</Section>
          <Row label="Von Blatt"><input className="sg-input sg-mono" autoFocus value={from} onChange={(e) => setFrom(e.target.value)} aria-label="Von Blatt" /></Row>
          <Row label="Bis Blatt"><input className="sg-input sg-mono" value={to} onChange={(e) => setTo(e.target.value)} aria-label="Bis Blatt" /></Row>
          {info.groups.length > 0 && (
            <RowAuto label="Aus Anlage">
              {sel(
                "",
                (v) => {
                  const g = info.groups[parseInt(v, 10)];
                  if (!g) return;
                  setFrom(String(Math.min(...g.pages.map((p) => p.num))));
                  setTo(String(Math.max(...g.pages.map((p) => p.num))));
                },
                [{ value: "", label: "Blattbereich übernehmen …" }, ...info.groups.map((g, i) => ({ value: String(i), label: `${g.anl ? "=" + g.anl : "ohne Anlage"}${g.ort ? " +" + g.ort : ""}, Blatt ${g.pages[0].num}–${g.pages[g.pages.length - 1].num}` }))],
                "Blattbereich aus einer Anlage",
              )}
            </RowAuto>
          )}
          <Section>Neue Werte</Section>
          <label className="sg-check">
            <input type="checkbox" checked={doAnl} onChange={(e) => setDoAnl(e.target.checked)} /> =Anlage ändern
          </label>
          {doAnl && <Row label="=Anlage"><input className="sg-input sg-mono" value={anl} onChange={(e) => setAnl(e.target.value)} aria-label="Neue Anlage" placeholder="z. B. H13" /></Row>}
          <label className="sg-check">
            <input type="checkbox" checked={doOrt} onChange={(e) => setDoOrt(e.target.checked)} /> +Ort ändern
          </label>
          {doOrt && <Row label="+Ort"><input className="sg-input sg-mono" value={ort} onChange={(e) => setOrt(e.target.value)} aria-label="Neuer Ort" placeholder="z. B. SGK02" /></Row>}
          <Plants info={info} />
        </>
      )}
    </Win>
  );
}

// ================================================================== Ebenen == ++

/** Vollständige Bezeichnung nach IEC 81346 wie im Kern (`KProject::full_designation`). */
function designation(anl: string, ort: string, fn: string, parent: string): string {
  const c = (s: string) => s.trim().replace(/^[=+-]+|[=+-]+$/g, "");
  return `${c(fn) ? "==" + c(fn) : ""}${c(anl) ? "=" + c(anl) : ""}${c(parent) ? "++" + c(parent) : ""}${c(ort) ? "+" + c(ort) : ""}-K1`;
}

export function LevelsPanel() {
  const [lv, setLv] = useState<LevelsInfo | null>(null);
  const [note, setNote] = useState("");
  const { err, busy, run } = useAction();
  const load = async () => setLv(await structure.levels());
  useEffect(() => {
    void run(load);
  }, []);
  const set = (f: (x: LevelsInfo) => LevelsInfo) => setLv((x) => (x ? f(x) : x));
  const go = () =>
    run(async () => {
      if (!lv) return;
      setNote(await structure.levelsSet(lv.plants, lv.places));
      await load();
    });
  const example = useMemo(() => (lv && lv.plants[0] ? designation(lv.plants[0].anl, lv.places[0]?.ort ?? "", lv.plants[0].function, lv.places[0]?.parent ?? "") : ""), [lv]);
  return (
    <Win
      title="Kennzeichnung: Anlage und Ort"
      width={640}
      height={400}
      hint={note || "Im Schema: =Anlage und +Ort. Übergeordnete Ebenen (==Funktion, ++Ort) stehen im Projekt und in den Listen."}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || !lv} onClick={() => void go()}>Speichern</Btn>
        </>
      }
    >
      {!lv ? (
        <Note>Wird geladen …</Note>
      ) : lv.plants.length === 0 && lv.places.length === 0 ? (
        <Note>Noch keine Anlage und kein Ort.</Note>
      ) : (
        <>
          <Section>Anlagen</Section>
          <table className="sg-table" style={{ tableLayout: "fixed" }}>
            <colgroup><col style={{ width: 110 }} /><col /><col style={{ width: 190 }} /></colgroup>
            <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Anlage (=)</th><th>Bezeichnung</th><th style={{ paddingRight: "var(--form-pad)" }}>Übergeordnete Funktion (==)</th></tr></thead>
            <tbody>
              {lv.plants.map((p, i) => (
                <tr key={p.anl}>
                  <td className="sg-mono" style={{ paddingLeft: "var(--form-pad)" }}>={p.anl}</td>
                  <td><input className="sg-input" value={p.name} aria-label={`Bezeichnung ${p.anl}`} onChange={(e) => set((x) => ({ ...x, plants: x.plants.map((q, k) => (k === i ? { ...q, name: e.target.value } : q)) }))} /></td>
                  <td style={{ paddingRight: "var(--form-pad)" }}><input className="sg-input sg-mono" value={p.function} placeholder="z. B. 0100" aria-label={`Funktion ${p.anl}`} onChange={(e) => set((x) => ({ ...x, plants: x.plants.map((q, k) => (k === i ? { ...q, function: e.target.value } : q)) }))} /></td>
                </tr>
              ))}
            </tbody>
          </table>
          {lv.places.length > 0 && (
            <>
              <Section>Orte</Section>
              <table className="sg-table" style={{ tableLayout: "fixed" }}>
                <colgroup><col style={{ width: 110 }} /><col /></colgroup>
                <thead><tr><th style={{ paddingLeft: "var(--form-pad)" }}>Ort (+)</th><th style={{ paddingRight: "var(--form-pad)" }}>Übergeordneter Ort (++)</th></tr></thead>
                <tbody>
                  {lv.places.map((o, i) => (
                    <tr key={o.ort}>
                      <td className="sg-mono" style={{ paddingLeft: "var(--form-pad)" }}>+{o.ort}</td>
                      <td style={{ paddingRight: "var(--form-pad)" }}><input className="sg-input sg-mono" value={o.parent} placeholder="z. B. B1.E2" aria-label={`Übergeordneter Ort ${o.ort}`} onChange={(e) => set((x) => ({ ...x, places: x.places.map((q, k) => (k === i ? { ...q, parent: e.target.value } : q)) }))} /></td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </>
          )}
          {example && (
            <>
              <Section>Beispiel</Section>
              <div className="sg-mono" style={{ padding: "0 var(--form-pad)", userSelect: "text" }}>{example}</div>
            </>
          )}
        </>
      )}
    </Win>
  );
}

// ================================================================== Blatt-Eigenschaften

const KINDS: { value: SheetChoice; label: string }[] = [
  { value: "auto", label: "Automatisch" },
  { value: "elektro", label: "Stromlaufplan (Elektro)" },
  { value: "prinzip", label: "Prinzipschema" },
];

export function PagePropsPanel() {
  const dlg = useUi((s) => s.dialogPage);
  const cur = useUi((s) => s.page);
  const num = dlg || cur;
  const [p, setP] = useState<PageProps | null>(null);
  const [title, setTitle] = useState("");
  const [anl, setAnl] = useState("");
  const [ort, setOrt] = useState("");
  const [idx, setIdx] = useState("");
  const [kind, setKind] = useState<SheetChoice>("auto");
  const { err, setErr, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      await syncPage();
      const x = await structure.pageProps(num);
      if (!x) return setErr(`Blatt ${num} gibt es nicht.`);
      setP(x);
      setTitle(x.title);
      setAnl(x.anl);
      setOrt(x.ort);
      setIdx(x.idx);
      setKind(x.kind);
    });
  }, [num]);
  const changed = !!p && (title !== p.title || anl !== p.anl || ort !== p.ort || idx !== p.idx);
  const kindChanged = !!p && kind !== p.kind;
  const go = () =>
    run(async () => {
      let o: StructOut | null = null;
      if (changed) o = await structure.pagePropsSet(num, { title, anl, ort, idx });
      if (kindChanged) o = await structure.sheetKindSet(num, kind);
      if (o) applyOut(o);
      closePanel();
    });
  return (
    <Win
      title={`Blatt ${num}: Eigenschaften`}
      width={520}
      hint={p?.plant_name ? `Anlage =${p.anl}: ${p.plant_name}` : p && !p.is_project ? "Einzeldokument: Anlage, Ort und Index gibt es nur in Projekten." : "Ändert sich Anlage oder Ort, folgen die Kennzeichen der Geräte auf dem Blatt."}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={() => void savePageTemplate(num)} title="Das Blatt als eigenständiges Dokument (.ewd) sichern, z. B. als Vorlage für neue Blätter">Als Vorlage sichern …</Btn>
          <span style={{ flex: 1 }} />
          <Btn onClick={closePanel}>Abbrechen</Btn>
          <Btn primary disabled={busy || !p || !(changed || kindChanged) || !title.trim()} onClick={() => void go()}>Übernehmen</Btn>
        </>
      }
    >
      {!p ? (
        <Note>Wird geladen …</Note>
      ) : (
        <>
          <Row label="Titel"><input className="sg-input" autoFocus value={title} onChange={(e) => setTitle(e.target.value)} aria-label="Titel" disabled={!p.is_project} /></Row>
          <Row label="=Anlage"><input className="sg-input sg-mono" value={anl} onChange={(e) => setAnl(e.target.value)} aria-label="Anlage" disabled={!p.is_project} /></Row>
          <Row label="+Ort"><input className="sg-input sg-mono" value={ort} onChange={(e) => setOrt(e.target.value)} aria-label="Ort" disabled={!p.is_project} /></Row>
          <Row label="Index"><input className="sg-input sg-mono" value={idx} onChange={(e) => setIdx(e.target.value)} aria-label="Index" disabled={!p.is_project} /></Row>
          <Row label="Blattart">{sel(kind, (v) => setKind(v as SheetChoice), KINDS, "Blattart")}</Row>
          <Note under>{kind === "auto" ? `Wird erkannt: ${p.shown === "prinzip" ? "Prinzipschema" : p.shown === "liste" ? "Listenblatt" : "Stromlaufplan"}.` : "Gewählt"}</Note>
          <ReadOnly label="Nummer" value={p.number} />
          <ReadOnly label="Format" value={p.format} />
        </>
      )}
    </Win>
  );
}

const ReadOnly = ({ label, value }: { label: string; value: string }) => (
  <div className="sg-field" style={{ height: 24 }}>
    <label>{label}</label>
    <span className="sg-mono sg-muted">{value || "–"}</span>
  </div>
);

// ================================================================== Zuletzt geöffnet

const when = (t: number) => (t ? new Date(t * 1000).toLocaleDateString("de-CH", { day: "2-digit", month: "2-digit", year: "numeric" }) : "");

/** Liste der zuletzt geöffneten Projekte (Startbereich der linken Spalte und Fenster). */
export function RecentList({ onOpened }: { onOpened?: () => void }) {
  const doc = useUi((s) => s.docName);
  const [list, setList] = useState<Recent[] | null>(null);
  useEffect(() => {
    let alive = true;
    void structure.recentList().then((l) => alive && setList(l)).catch(() => alive && setList([]));
    return () => {
      alive = false;
    };
  }, [doc]);
  const drop = (path?: string) => void structure.recentRemove(path).then(setList).catch((e) => store.set({ message: String(e) }));
  if (!list) return <Note>Wird geladen …</Note>;
  if (list.length === 0) return <Note>Noch kein Projekt geöffnet. Hier erscheinen die letzten zwölf.</Note>;
  return (
    <>
      <div className="sg-group"><span>Zuletzt geöffnet</span><span role="button" className="sg-toggle" onClick={() => drop(undefined)} title="Liste leeren">Leeren</span></div>
      {list.map((r) => (
        <div
          key={r.path}
          role="button"
          className="sg-row"
          style={{ height: 40, color: r.exists ? undefined : "var(--ink-disabled)" }}
          title={r.exists ? r.path : `${r.path}\nDen Ordner gibt es nicht mehr.`}
          onClick={() => (r.exists ? openRecent(r.path, onOpened) : store.set({ message: `${r.name}: den Ordner gibt es nicht mehr.` }))}
        >
          <span style={{ display: "grid", minWidth: 0, lineHeight: "16px" }}>
            <span className="label">{r.name}</span>
            <span className="sg-muted" style={{ fontSize: 11, overflow: "hidden", textOverflow: "ellipsis" }}>{r.path}</span>
          </span>
          <span className="end">
            {when(r.when)}
            <span role="button" className="sg-toggle" title="Aus der Liste nehmen" aria-label={`${r.name} aus der Liste nehmen`} onClick={(e) => { e.stopPropagation(); drop(r.path); }}>×</span>
          </span>
        </div>
      ))}
    </>
  );
}

export function RecentPanel() {
  return (
    <Win title="Zuletzt geöffnet" width={560} height={420} onClose={closePanel} footer={<Btn onClick={closePanel}>Schliessen</Btn>}>
      <RecentList onOpened={closePanel} />
    </Win>
  );
}

export const STRUCTURE_PANELS = { "proj.plant.new": NewPlantPanel, "proj.plant.change": ChangePlantPanel, "proj.levels": LevelsPanel, "sheet.props": PagePropsPanel, "file.recent": RecentPanel };

/** Fenster zu den Eigenschaften des gezeigten Blatts (Befehl `sheet.props`). */
export const openCurrentPageProps = () => openPageProps(store.get().page || store.get().pages[0]?.num || 0);
