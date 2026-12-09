// Windows of the project group: project data, company profile, translate, project settings.
// The domain logic is in the core (`kxcore::projdata`) and in `projectLogic.ts`; this file holds inputs and display.

import { open, save } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { core } from "../ipc";
import { proj, type Attribute, type CompanyInfo, type CompanyProfile, type FieldChoice, type ProjectData, type ProjectSettings, type Target, type TransAction, type TransOut, type TransTable } from "./ipc";
import { companyHint, dataHint, dataRows, effectivePattern, exampleTag, fileLabel, isPathMode, labelsOk, missingCsvName, modePattern, needsTarget, newAttribute, OPTION_LABELS, parseLogoSize, parseMaxPages, removeAt, replaceAt, settingsChanges, TAG_MODES, tableLabel, tagMode, targetFrom, targetKey, textRows, toggleOption, TRANS_ACTIONS, translatedPdfName, withMode, type AttrRow } from "./projectLogic";
import { useUi } from "../state";
import { Row, PathPick } from "./PageDialogs";
import { closePanel } from "../shell/panels/index";
import { afterChange, Btn, Note, RowAuto, Section, sameRect, saveCompanyDir, savedCompanyDir, syncPage, useAction, Win } from "./projectUi";

// The company folder is kept in the UI settings and handed to the core at start.
{
  const dir = savedCompanyDir();
  if (dir) void proj.companySetDir(dir).catch(() => undefined);
}

// ================================================================== Target of an attribute

function TargetSelect({ row, fields, headers, onChange }: { row: AttrRow; fields: FieldChoice[]; headers: string[]; onChange: (t: Target) => void }) {
  const key = targetKey(row.a.target, fields, sameRect);
  return (
    <select className="sg-input" value={key} aria-label={`Ziel von ${row.a.label}`} onChange={(e) => onChange(targetFrom(e.target.value, row, fields))}>
      <option value="none">Nur im Projekt</option>
      {headers.map((h, i) => (
        <option key={h} value={`h${i}`}>{h}</option>
      ))}
      {key === "cur" && <option value="cur">{row.text || "Feld im Schriftfeld"}</option>}
      {fields.map((f, i) => (
        <option key={i} value={`f${i}`}>{f.describe}</option>
      ))}
    </select>
  );
}

function AttrTable({ rows, fields, headers, onChange, onRemove }: { rows: AttrRow[]; fields: FieldChoice[]; headers: string[]; onChange: (i: number, a: Attribute) => void; onRemove: (i: number) => void }) {
  return (
    <table className="sg-table" style={{ tableLayout: "fixed" }}>
      <colgroup>
        <col style={{ width: 156 }} />
        <col />
        <col style={{ width: 230 }} />
        <col style={{ width: 48 }} />
      </colgroup>
      <thead>
        <tr><th style={{ paddingLeft: "var(--form-pad)" }}>Bezeichnung</th><th>Wert</th><th>Ziel im Schriftfeld</th><th /></tr>
      </thead>
      <tbody>
        {rows.map((r, i) => (
          <tr key={i}>
            <td style={{ paddingLeft: "var(--form-pad)" }}><input className="sg-input" value={r.a.label} aria-label="Bezeichnung" onChange={(e) => onChange(i, { ...r.a, label: e.target.value })} /></td>
            <td><input className="sg-input" value={r.a.value} aria-label={`Wert ${r.a.label}`} onChange={(e) => onChange(i, { ...r.a, value: e.target.value })} /></td>
            <td><TargetSelect row={r} fields={fields} headers={headers} onChange={(t) => onChange(i, { ...r.a, target: t })} /></td>
            <td style={{ paddingRight: "var(--form-pad)" }}><button type="button" className="sg-btn sg-btn--icon" title="Attribut entfernen" aria-label={`${r.a.label} entfernen`} onClick={() => onRemove(i)}>×</button></td>
          </tr>
        ))}
        {rows.length === 0 && <tr><td colSpan={4} className="sg-muted" style={{ paddingLeft: "var(--form-pad)" }}>Keine Attribute.</td></tr>}
      </tbody>
    </table>
  );
}

// ================================================================== Project data

export function ProjectDataPanel() {
  const [d, setD] = useState<ProjectData | null>(null);
  const [rows, setRows] = useState<AttrRow[]>([]);
  const [note, setNote] = useState("");
  const { err, setErr, busy, run } = useAction();
  const load = async () => {
    await syncPage();
    const x = await proj.data();
    setD(x);
    setRows(dataRows(x));
  };
  useEffect(() => {
    void run(load);
  }, []);
  const bad = labelsOk(rows);
  const go = (apply: boolean) =>
    run(async () => {
      const r = await proj.dataSet(rows.map((x) => x.a), apply);
      if (!r.ok) return setErr(r.message);
      await afterChange(r);
      setNote(r.message);
      await load();
    });
  return (
    <Win
      title="Projektdaten"
      width={760}
      height={380}
      hint={dataHint(note, d)}
      error={err || bad || d?.warnings.join(" ")}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn disabled={busy || !d || !!bad} onClick={() => void go(false)} title="Nur im Projekt speichern, das Schema bleibt wie es ist">Speichern</Btn>
          <Btn primary disabled={busy || !d || !!bad} onClick={() => void go(true)} title="Speichern und in die Schriftfelder des Schemas schreiben">Anwenden</Btn>
        </>
      }
    >
      {!d ? (
        <Note>Projektdaten werden geladen …</Note>
      ) : (
        <>
          <AttrTable
            rows={rows}
            fields={d.fields}
            headers={d.is_project ? d.header_names : []}
            onChange={(i, a) => setRows(replaceAt(rows, i, { ...rows[i], a }))}
            onRemove={(i) => setRows(removeAt(rows, i))}
          />
          <div style={{ padding: "0 var(--form-pad)" }}>
            <Btn onClick={() => setRows([...rows, { a: newAttribute(), text: "" }])}>Attribut hinzufügen</Btn>
          </div>
          {!d.is_project && <Note>Einzelblatt: der Projektkopf steht nur in Projekten (.ewf) zur Wahl.</Note>}
        </>
      )}
    </Win>
  );
}

// ================================================================== Company profile

export function CompanyPanel() {
  const [info, setInfo] = useState<CompanyInfo | null>(null);
  const [p, setP] = useState<CompanyProfile | null>(null);
  const [note, setNote] = useState("");
  const docOpen = useUi((s) => !!s.docName);
  const { err, setErr, busy, run } = useAction();
  const load = async (dir?: string) => {
    const x = await proj.companyInfo(dir);
    setInfo(x);
    setP(x.profile);
  };
  useEffect(() => {
    void run(() => load());
  }, []);
  const rows = textRows(p?.attributes ?? []);
  const set = (patch: Partial<CompanyProfile>) => p && setP({ ...p, ...patch });
  const persist = async () => {
    if (!p || !info) return;
    await proj.companySave(p, info.dir);
  };
  const go = (apply: boolean) =>
    run(async () => {
      await persist();
      setNote(`Firmenprofil gespeichert in ${info?.dir}.`);
      if (apply) {
        const r = await proj.companyApply(info?.dir);
        if (!r.ok) return setErr(r.message);
        await afterChange(r);
        setNote(r.message);
      }
      await load(info?.dir);
    });
  const pickDir = (reset: boolean) =>
    run(async () => {
      let dir: string | null = null;
      if (!reset) {
        const picked = await open({ directory: true, multiple: false, title: "Firmenordner wählen" });
        if (!picked || Array.isArray(picked)) return;
        dir = picked;
      }
      await proj.companySetDir(dir);
      saveCompanyDir(dir ?? "");
      setNote("");
      await load();
    });
  const pickLogo = () =>
    run(async () => {
      const png = await open({ multiple: false, title: "Logo wählen (PNG)", filters: [{ name: "PNG-Bild", extensions: ["png"] }] });
      if (!png || Array.isArray(png)) return;
      await persist();
      await proj.companySetLogo(png, info?.dir);
      setNote("Logo in den Firmenordner kopiert.");
      await load(info?.dir);
    });
  const headers = info?.header_names ?? [];
  const forms = info?.forms ?? [];
  const bad = labelsOk(rows);
  return (
    <Win
      title="Firmenprofil"
      width={680}
      height={470}
      hint={companyHint(note, info?.exists)}
      error={err || bad}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn disabled={busy || !p || !!bad} onClick={() => void go(false)} title="Im Firmenordner speichern">Speichern</Btn>
          <Btn primary disabled={busy || !p || !!bad || !docOpen} onClick={() => void go(true)} title={docOpen ? "Speichern und Logo und Firmentexte ins offene Schema schreiben" : "Kein Schema geöffnet"}>Anwenden</Btn>
        </>
      }
    >
      {!info || !p ? (
        <Note>Firmenprofil wird geladen …</Note>
      ) : (
        <>
          <Row label="Firmenordner">
            <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
              <div style={{ flex: 1, minWidth: 0 }}><PathPick value={info.dir} onPick={() => void pickDir(false)} /></div>
              <Btn onClick={() => void pickDir(true)} title="Wieder den Standardordner nehmen">Standard</Btn>
            </div>
          </Row>
          <Section>Firmentexte</Section>
          <AttrTable
            rows={rows}
            fields={[]}
            headers={headers}
            onChange={(i, a) => set({ attributes: replaceAt(p.attributes, i, a) })}
            onRemove={(i) => set({ attributes: removeAt(p.attributes, i) })}
          />
          <div style={{ padding: "0 var(--form-pad)" }}>
            <Btn onClick={() => set({ attributes: [...p.attributes, newAttribute()] })}>Text hinzufügen</Btn>
          </div>
          <Section>Logo</Section>
          <Row label="Bild (PNG)">
            <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
              <div style={{ flex: 1, minWidth: 0 }}><PathPick value={info.logo_path ?? ""} onPick={() => void pickLogo()} /></div>
              <Btn disabled={!p.logo_image} onClick={() => set({ logo_image: null })} title="Bild aus dem Profil nehmen">Entfernen</Btn>
            </div>
          </Row>
          <RowAuto label="Text-Logo">
            <textarea
              className="sg-input"
              rows={2}
              style={{ height: "auto", resize: "none", padding: "4px 8px" }}
              value={p.logo_lines.join("\n")}
              aria-label="Text-Logo"
              placeholder="Eine Zeile je Zeile des Logos; leer: das Logo des Schemas bleibt"
              onChange={(e) => set({ logo_lines: e.target.value.split("\n") })}
              onKeyDown={(e) => {
                if (e.key === "Enter") e.stopPropagation();
              }}
            />
          </RowAuto>
          <Row label="Grösse (pt)">
            <div style={{ display: "flex", gap: 16, alignItems: "center" }}>
              <input className="sg-input sg-mono" style={{ width: 80 }} value={String(p.logo_size)} aria-label="Logo-Grösse" onChange={(e) => {
                const v = parseLogoSize(e.target.value);
                if (v !== null) set({ logo_size: v });
              }} />
              <label className="sg-cb"><input type="checkbox" checked={p.logo_bold} onChange={(e) => set({ logo_bold: e.target.checked })} />fett</label>
            </div>
          </Row>
          <Note under>Ein Bild hat Vorrang vor dem Text-Logo.</Note>
          <Section>Vorgaben</Section>
          <Row label="Formular">
            <select className="sg-input" value={p.form ?? ""} aria-label="Standardformular" onChange={(e) => set({ form: e.target.value || null })}>
              <option value="">aus dem Formular-Ordner</option>
              {p.form && !forms.some((f) => f.path === p.form) && <option value={p.form}>{p.form}</option>}
              {forms.map((f) => (
                <option key={f.path} value={f.path}>{f.name}</option>
              ))}
            </select>
          </Row>
          <Row label="Automatisch">
            <label className="sg-cb"><input type="checkbox" checked={p.auto_apply} onChange={(e) => set({ auto_apply: e.target.checked })} />Beim Speichern eines Schemas anwenden</label>
          </Row>
          {info.macros.length > 0 && <Note under>Firmenmakros: {info.macros.join(", ")}</Note>}
        </>
      )}
    </Win>
  );
}

// ================================================================== Translate

export function TranslatePanel() {
  const [tables, setTables] = useState<TransTable[] | null>(null);
  const [which, setWhich] = useState("");
  const [custom, setCustom] = useState("");
  const [action, setAction] = useState<TransAction>("ersetzen");
  const [res, setRes] = useState<TransOut | null>(null);
  const docOpen = useUi((s) => !!s.docName);
  const { err, busy, run } = useAction();
  useEffect(() => {
    void run(async () => {
      const t = await proj.translationTables();
      setTables(t);
      setWhich(t[0]?.path ?? "");
    });
  }, []);
  const cur = tables?.find((t) => t.path === which);
  const pickFile = () =>
    run(async () => {
      const f = await open({ multiple: false, title: "Übersetzungstabelle wählen (Texte_xx.txt)", filters: [{ name: "Übersetzungstabelle", extensions: ["txt"] }] });
      if (!f || Array.isArray(f)) return;
      setCustom(f);
      setWhich(f);
    });
  const go = () =>
    run(async () => {
      let target: string | undefined;
      const tag = cur?.id ?? "xx";
      if (action === "fehlend") {
        const f = await save({ title: "Fehlende Texte als CSV speichern", defaultPath: missingCsvName(tag), filters: [{ name: "CSV", extensions: ["csv"] }] });
        if (!f) return;
        target = f;
      } else if (action === "pdf") {
        const base = await core.outputName(0, "pdf");
        const f = await save({ title: "PDF mit übersetzten Texten speichern", defaultPath: translatedPdfName(base, tag), filters: [{ name: "PDF", extensions: ["pdf"] }] });
        if (!f) return;
        target = f;
      }
      setRes(null);
      const r = await proj.translate(which, action, target);
      setRes(r);
      await afterChange(r);
    });
  const a = TRANS_ACTIONS.find((x) => x.id === action)!;
  return (
    <Win
      title="Übersetzen"
      width={560}
      height={400}
      hint={a.hint}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || !which || !docOpen} onClick={() => void go()} title={docOpen ? undefined : "Kein Schema geöffnet"}>{needsTarget(action) ? "Speichern unter …" : "Ausführen"}</Btn>
        </>
      }
    >
      {tables === null ? (
        <Note>Tabellen werden gesucht …</Note>
      ) : (
        <>
          <Row label="Sprache">
            <div style={{ display: "flex", gap: 8, minWidth: 0 }}>
              <select className="sg-input" value={which} aria-label="Sprache" onChange={(e) => setWhich(e.target.value)}>
                {tables.length === 0 && !custom && <option value="">Keine Tabelle gefunden</option>}
                {tables.map((t) => (
                  <option key={t.path} value={t.path}>{tableLabel(t)}</option>
                ))}
                {custom && !tables.some((t) => t.path === custom) && <option value={custom}>{fileLabel(custom)}</option>}
              </select>
              <Btn onClick={() => void pickFile()}>Datei …</Btn>
            </div>
          </Row>
          <Row label="Aktion">
            <select className="sg-input" value={action} aria-label="Aktion" onChange={(e) => setAction(e.target.value as TransAction)}>
              {TRANS_ACTIONS.map((x) => (
                <option key={x.id} value={x.id}>{x.label}</option>
              ))}
            </select>
          </Row>
          {tables.length === 0 && <Note>Tabellen heissen Texte_xx.txt und liegen im Firmenordner oder neben der Symbolbibliothek.</Note>}
          {res && (
            <div style={{ padding: "4px var(--form-pad)", display: "grid", gap: 4, userSelect: "text" }}>
              <b>{res.message}</b>
              {(res.replaced > 0 || res.unknown > 0) && action !== "fehlend" && <span className="sg-muted">Ersetzt: {res.replaced}, Unbekannt: {res.unknown}</span>}
              {res.unknown_sample.length > 0 && <span className="sg-muted">Unbekannt, z. B. {res.unknown_sample.join(", ")}</span>}
              {action === "fehlend" && res.missing.length > 0 && (
                <div className="sg-mono" style={{ maxHeight: 140, overflow: "auto", border: "1px solid var(--line)", padding: "4px 8px" }}>
                  {res.missing.slice(0, 200).map((m, i) => (
                    <div key={i}>{m}</div>
                  ))}
                  {res.missing.length > 200 && <div className="sg-muted">… und {res.missing.length - 200} weitere (in der CSV)</div>}
                </div>
              )}
            </div>
          )}
        </>
      )}
    </Win>
  );
}

// ================================================================== Project settings

export function SettingsPanel() {
  const [s, setS] = useState<ProjectSettings | null>(null);
  const [v, setV] = useState<ProjectSettings | null>(null);
  const [note, setNote] = useState("");
  const { err, setErr, busy, run } = useAction();
  const load = async () => {
    const x = await proj.settings();
    setS(x);
    setV(x);
  };
  useEffect(() => {
    void run(load);
  }, []);
  const set = (patch: Partial<ProjectSettings>) => v && setV({ ...v, ...patch });
  const diff = settingsChanges(s, v);
  const mode = v ? tagMode(v.tag_format) : "";
  const byPath = isPathMode(mode);
  // another mode resets the own pattern: otherwise mode and pattern would contradict each other
  const setMode = (m: string) => v && set({ tag_format: withMode(v.tag_format, m), tag_pattern: "" });
  const pattern = v ? effectivePattern(v.tag_pattern, mode) : "";
  const apply = () =>
    run(async () => {
      if (diff.length === 0) return;
      const r = await proj.settingsSet(diff);
      if (!r.ok) return setErr(r.message);
      await afterChange(r);
      setNote(r.message);
      await load();
    });
  const off = !v || !v.is_project;
  return (
    <Win
      title="Projekt-Einstellungen"
      width={520}
      hint={note || (v && !v.is_project ? "Die Einstellungen stehen im Projekt (main.ewm); ein Einzelblatt hat keine." : undefined)}
      error={err}
      onClose={closePanel}
      footer={
        <>
          <Btn onClick={closePanel}>Schliessen</Btn>
          <Btn primary disabled={busy || off || diff.length === 0} onClick={() => void apply()}>Übernehmen</Btn>
        </>
      }
    >
      {!v ? (
        <Note>Einstellungen werden geladen …</Note>
      ) : (
        <>
          <Row label="Norm"><input className="sg-input" disabled={off} value={v.norm} aria-label="Norm" placeholder="z. B. DIN 40719-2" onChange={(e) => set({ norm: e.target.value })} /></Row>
          <Row label="Nummerierung">
            <select className="sg-input" disabled={off} value={mode} aria-label="Nummerierung der Kennzeichen" onChange={(e) => setMode(e.target.value)}>
              {!TAG_MODES.some(([m]) => m === mode) && <option value={mode}>{mode || "–"}</option>}
              {TAG_MODES.map(([m, t]) => (
                <option key={m} value={m}>{t}</option>
              ))}
            </select>
          </Row>
          {byPath && (
            <>
              <Row label="Muster">
                <input
                  className="sg-input sg-mono"
                  disabled={off}
                  value={v.tag_pattern}
                  placeholder={modePattern(mode)}
                  aria-label="Muster der Kennzeichnung nach Pfad"
                  title="{blatt} Blattnummer, {bk} Kennbuchstabe, {pfad} Pfad"
                  onChange={(e) => set({ tag_pattern: e.target.value.replace(/\s+/g, "") })}
                />
              </Row>
              <Row label="Beispiel">
                <span className="sg-mono">{`${exampleTag(pattern, "M", 101, 2)}, ${exampleTag(pattern, "X", 101, 2)}, ${exampleTag(pattern, "W", 290, 5)}`}</span>
              </Row>
              <Row label="Index">
                <select className="sg-input" disabled={off} value={v.tag_reorder ? "neu" : "stabil"} aria-label="Index bei mehreren im Pfad" onChange={(e) => set({ tag_reorder: e.target.value === "neu" })}>
                  <option value="stabil">{`bleibt: ${exampleTag(pattern, "W", 714, 4)}, .1, .2`}</option>
                  <option value="neu">{`neu je Pfad: ${exampleTag(pattern, "W", 714, 4)}.1, .2`}</option>
                </select>
              </Row>
              <Row label="Klemmenleisten">
                <select className="sg-input" disabled={off} value={v.tag_split_strips ? "aufteilen" : "ganz"} aria-label="Klemmenleisten" onChange={(e) => set({ tag_split_strips: e.target.value === "aufteilen" })}>
                  <option value="ganz">bleiben ganz</option>
                  <option value="aufteilen">je Pfad aufteilen</option>
                </select>
              </Row>
              <Row label="Kabel">
                <select className="sg-input" disabled={off} value={v.tag_cables_serial ? "fortlaufend" : "pfad"} aria-label="Kabel" onChange={(e) => set({ tag_cables_serial: e.target.value === "fortlaufend" })}>
                  <option value="pfad">{`nach Pfad: ${exampleTag(pattern, "W", 290, 5)}`}</option>
                  <option value="fortlaufend">fortlaufend: -W1</option>
                </select>
              </Row>
            </>
          )}
          <Row label="Kennzeichen"><input className="sg-input sg-mono" disabled={off} value={v.tag_format} aria-label="Kennzeichen-Format" onChange={(e) => set({ tag_format: e.target.value.replace(/\s+/g, "") })} /></Row>
          <Row label="Buchstaben">
            <select className="sg-input" disabled={off} value={v.tag_profile} aria-label="Kennzeichen-Buchstaben" onChange={(e) => set({ tag_profile: e.target.value })}>
              {v.tag_profiles.map(([id, name]) => (
                <option key={id} value={id}>{name}</option>
              ))}
            </select>
          </Row>
          <Row label="Höchstes Blatt"><input className="sg-input sg-mono" disabled={off} value={String(v.max_pages || "")} aria-label="Blattzahl" onChange={(e) => set({ max_pages: parseMaxPages(e.target.value, v.max_pages) })} /></Row>
          <RowAuto label="Optionen">
            <div style={{ display: "flex", flexWrap: "wrap", gap: "2px 14px" }}>
              {v.option_words.map((w) => (
                <label key={w} className="sg-cb">
                  <input type="checkbox" disabled={off} checked={v.options.includes(w)} onChange={(e) => set({ options: toggleOption(v.options, w, e.target.checked) })} />
                  {OPTION_LABELS[w] ?? w}
                </label>
              ))}
            </div>
          </RowAuto>
          <Row label="Ausgeblendet"><input className="sg-input sg-mono" disabled={off} value={v.hide} aria-label="Ausgeblendet" onChange={(e) => set({ hide: e.target.value })} /></Row>
          {v.is_project && <Note>Angelegt {v.created || "–"}, zuletzt geändert {v.modified || "–"}, Logo-Kennung {v.logo || "–"}</Note>}
        </>
      )}
    </Win>
  );
}
