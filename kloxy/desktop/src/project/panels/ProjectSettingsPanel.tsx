// Window "Projekt-Einstellungen": norm, numbering of the tags, page limit and options of the project.

import { useEffect, useState } from "react";
import { closePanel } from "../../shell/panels/index";
import { Row } from "../PageDialogs";
import { proj, type ProjectSettings } from "../ipc";
import { effectivePattern, exampleTag, isPathMode, modePattern, OPTION_LABELS, parseMaxPages, settingsChanges, TAG_MODES, tagMode, toggleOption, withMode } from "../projectLogic";
import { afterChange, Btn, Note, RowAuto, useAction, Win } from "../projectUi";

export function ProjectSettingsPanel() {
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
