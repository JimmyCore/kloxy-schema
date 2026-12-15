// The project of the open schematic in the status bar: its name or «ohne Projekt», and a popover with the schematics,
// the deviations to settle (into the project, take the project value, later), the parties, and making or joining a
// project.

import { open as openFile } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import type { CommandOut } from "../ipc";
import { store, useUi } from "../state";
import { proj } from "./ipc";
import { Parties } from "./Parties";
import { afterChange } from "./projectUi";
import { bothChanged, openChoices, projectValue, takenMessage, type Choice, type ProjectState } from "./solutionLogic";
import { changeHooks } from "./sync";

/** The project state of the open schematic, fetched when a schematic opens and after every change. */
export function useProjectState(): [ProjectState | null, () => Promise<void>] {
  const path = useUi((s) => s.docPath);
  const [st, setSt] = useState<ProjectState | null>(null);
  const load = async () => {
    try {
      setSt(await proj.state());
    } catch {
      setSt(null);
    }
  };
  useEffect(() => {
    // a newly opened schematic: say what came in from the project
    void proj
      .state()
      .then((x) => {
        setSt(x);
        const m = takenMessage(x);
        if (m) store.set({ message: m });
      })
      .catch(() => setSt(null));
    const hook = () => void load();
    changeHooks.push(hook);
    return () => {
      const i = changeHooks.indexOf(hook);
      if (i >= 0) changeHooks.splice(i, 1);
    };
  }, [path]);
  return [st, load];
}

const CHOICES: { id: Choice; label: string; tip: string }[] = [
  { id: "into_project", label: "Ins Projekt", tip: "Der Wert des Schemas gilt im Projekt und damit für alle Schemas" },
  { id: "use_project", label: "Projektwert", tip: "Das Schema übernimmt den Wert des Projekts" },
  { id: "later", label: "Später", tip: "Bleibt als Abweichung stehen" },
];

/** One value to settle: what the schematic and the project file say. */
function Deviation({ label, schematic, project, both, busy, onChoose }: { label: string; schematic: string; project: string; both: boolean; busy: boolean; onChoose: (c: Choice) => void }) {
  return (
    <div className="sg-prjdev">
      <div className="sg-prjdev-label">{label}</div>
      <div className="sg-prjdev-vals">
        <span className="sg-muted">Schema</span>
        <span className="sg-mono">{schematic || "–"}</span>
        <span className="sg-muted">Projekt</span>
        <span className="sg-mono">
          {project}
          {both && <span className="sg-muted"> (auch im Projekt geändert)</span>}
        </span>
      </div>
      <div className="sg-prjdev-acts">
        {CHOICES.map((c) => (
          <button key={c.id} type="button" className={`sg-btn ${c.id === "into_project" ? "sg-btn--primary" : "sg-btn--secondary"}`} disabled={busy} title={c.tip} onClick={() => onChoose(c.id)}>
            {c.label}
          </button>
        ))}
      </div>
    </div>
  );
}

/** Content of the popover. */
export function ProjectControls({ st, reload }: { st: ProjectState | null; reload: () => Promise<void> }) {
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const run = async (f: () => Promise<CommandOut>) => {
    setBusy(true);
    setErr("");
    try {
      const r = await f();
      if (!r.ok) setErr(r.message);
      await afterChange(r);
      await reload();
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };
  const join = async () => {
    const file = await openFile({ title: "Projekt wählen", filters: [{ name: "KXP-Projekt", extensions: ["kxp"] }] });
    if (typeof file === "string") await run(() => proj.addTo(file));
  };
  if (!st?.open) return <div className="sg-note">Kein Schema geöffnet.</div>;
  return (
    <div className="sg-prj">
      {st.error && <div className="sg-note sg-prj-err">{st.error}</div>}
      {err && <div className="sg-note sg-prj-err">{err}</div>}
      {st.file ? (
        <>
          <div className="sg-prj-file sg-mono sg-muted" title={st.file}>
            {st.file}
          </div>
          <div className="sg-section">Schemas</div>
          {st.schematics.map((s) => (
            <div key={s.path} className={`sg-prj-row${s.this ? " is-this" : ""}`} title={s.path}>
              <span>{s.name}</span>
              <span className="sg-mono sg-muted">{s.found ? s.path : `${s.path} fehlt`}</span>
            </div>
          ))}
          {openChoices(st) > 0 && <div className="sg-section">Abweichungen</div>}
          {st.deviations.map((d) => (
            <Deviation key={JSON.stringify(d.fact)} label={d.label} schematic={d.schematic} project={projectValue(d)} both={bothChanged(d)} busy={busy} onChoose={(c) => void run(() => proj.resolve(d.fact, c))} />
          ))}
          {st.own_points.map((o) => (
            <Deviation key={o.key} label={`Datenpunkt ${o.key}`} schematic={o.schematic} project={projectValue(o)} both={false} busy={busy} onChoose={(c) => void run(() => proj.ownResolve(o.key, c))} />
          ))}
          <Parties busy={busy} run={run} />
        </>
      ) : (
        <>
          {st.was_in_project && <div className="sg-note">Das Projekt dieses Schemas wurde nicht gefunden.</div>}
          <div className="sg-prj-acts">
            <button type="button" className="sg-btn sg-btn--primary" disabled={busy} title="Projektdatei .kxp neben dem Schema anlegen, aus seinen Projektdaten" onClick={() => void run(() => proj.create())}>
              Projekt anlegen
            </button>
            <button type="button" className="sg-btn sg-btn--secondary" disabled={busy} title="Das Schema in ein bestehendes Projekt aufnehmen" onClick={() => void join()}>
              Zu Projekt hinzufügen …
            </button>
          </div>
        </>
      )}
    </div>
  );
}
