// The recently opened projects: the list (start area of the left column) and its window.

import { useEffect, useState } from "react";
import { guardUnsaved, showWorkspace } from "../../commands/open";
import { core } from "../../ipc";
import { Btn, Note, Win } from "../../project/projectUi";
import { closePanel } from "../../shell/panels/index";
import { store, useUi } from "../../state";
import { structure, type Recent } from "../ipc_structure";
import { recentGoneMessage, recentTitle, when } from "../structureLogic";

/** Open a recently opened project (asks about unsaved work). */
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

/** List of the recently opened projects (start area of the left column and window). */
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
          title={recentTitle(r)}
          onClick={() => (r.exists ? openRecent(r.path, onOpened) : store.set({ message: recentGoneMessage(r) }))}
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
