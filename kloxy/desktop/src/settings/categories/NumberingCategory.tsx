import { useEffect, useState } from "react";
import { afterChange, Note, Section } from "../../project/projectUi";
import { useUi } from "../../state";
import { InheritedChoice } from "../InheritedChoice";
import { settingsIpc, type ChoiceSetting, type TerminalInsert, type TerminalNumbering } from "../ipc";

const ORIGIN = { default: "Programmvorgabe", user: "Benutzer", company: "Firmenstandard", project: "Projekt" };

export function NumberingCategory({ setting }: { setting: ChoiceSetting<TerminalInsert> }) {
  const [state, setState] = useState<TerminalNumbering | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [revision, setRevision] = useState(0);
  const path = useUi((s) => s.docPath);

  useEffect(() => {
    const refresh = () => setRevision((n) => n + 1);
    window.addEventListener("kloxy-project", refresh);
    return () => window.removeEventListener("kloxy-project", refresh);
  }, []);

  useEffect(() => {
    let active = true;
    void settingsIpc.terminalNumbering().then((view) => {
      if (active) setState(view);
    }, (e) => {
      if (active) { setState(null); setError(String(e)); }
    });
    return () => { active = false; };
  }, [path, revision]);

  const change = async (value: TerminalInsert | null) => {
    if (!state?.project || busy) return;
    setBusy(true);
    setError("");
    try {
      const result = await settingsIpc.setTerminalNumbering(state.project, value);
      if (!result.ok) throw new Error(result.message);
      await afterChange(result);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setRevision((n) => n + 1);
      setBusy(false);
    }
  };

  const effective = state?.effective;
  const label = setting.options.find((option) => option.value === effective?.value)?.label;
  return (
    <>
      <Section>Klemmen im Projekt</Section>
      {effective && <>
        <InheritedChoice setting={setting} value={effective.origin === "project" ? effective.value : null} inherited="Vorgabe übernehmen"
          disabled={busy || effective.locked || !state?.project} onChange={(value) => void change(value)} />
        <Note>{label} · {ORIGIN[effective.origin]}{effective.locked ? " (gesperrt)" : ""}</Note>
        {!state?.project && <Note>Für eine eigene Nummerierung das Schema einem Projekt zuordnen.</Note>}
      </>}
      {!state && !error && <Note>Lädt …</Note>}
      {error && <div className="sg-dlg-err" role="alert">{error}</div>}
    </>
  );
}
