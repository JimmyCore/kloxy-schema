// The recently opened projects: the list (start area of the left column) and its window.

import { useEffect, useLayoutEffect, useRef, useState } from "react";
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
  const [error, setError] = useState("");
  const [attempt, retry] = useState(0);
  const [clearing, setClearing] = useState(false);
  const [pending, setPending] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const restore = useRef<number | null>(null);
  useLayoutEffect(() => {
    if (restore.current === null || !root.current) return;
    const rows = root.current.querySelectorAll<HTMLButtonElement>(".recent-row button:first-child");
    const next = rows[Math.min(restore.current, rows.length - 1)] ?? root.current;
    restore.current = null;
    next.focus();
  }, [list]);
  useEffect(() => {
    let alive = true;
    setError("");
    setClearing(false);
    setList(null);
    void structure.recentList().then(l => { if (alive) setList(l); }).catch(e => {
      if (alive) setError(String(e));
    });
    return () => { alive = false; };
  }, [doc, attempt]);
  const drop = async (path?: string) => {
    if (pending) return;
    const trigger = document.activeElement;
    setPending(true);
    setClearing(false);
    setError("");
    try {
      const updated = await structure.recentRemove(path);
      if (doc !== store.get().docName) return;
      if (root.current?.contains(trigger) && (document.activeElement === trigger || document.activeElement === document.body)) {
        restore.current = Math.max(0, list?.findIndex(r => r.path === path) ?? 0);
      }
      setList(updated);
    } catch (e) {
      if (doc === store.get().docName) setError(String(e));
    } finally {
      setPending(false);
    }
  };
  if (!list && !error) return <Note>Wird geladen …</Note>;
  if (list?.length === 0) return <div ref={root} tabIndex={-1} role="status"><Note>Keine zuletzt geöffneten Schemas.</Note></div>;
  return (
    <div ref={root} className="recent-list" tabIndex={-1} aria-busy={pending}>
      {error && <div role="alert">{error} {!list && <button className="sg-btn" type="button" onClick={() => retry(n => n + 1)}>Erneut laden</button>}</div>}
      {list && <div className="sg-group">
        {clearing ? <>
          <span>Verlauf leeren?</span>
          <button type="button" className="sg-btn" onClick={() => void drop()}>Leeren</button>
          <button type="button" className="sg-btn" autoFocus onClick={() => setClearing(false)}>Abbrechen</button>
        </> : <>
          <span>Zuletzt geöffnet</span>
          <button type="button" className="sg-btn" disabled={pending} onClick={() => setClearing(true)}>Leeren …</button>
        </>}
      </div>}
      {list?.map(r => (
        <div key={r.path} className="recent-row">
          <button type="button" aria-disabled={!r.exists} title={recentTitle(r)}
            onClick={() => r.exists ? openRecent(r.path, onOpened) : store.set({ message: recentGoneMessage(r) })}>
            <span>{r.name}</span>
            <span className={r.exists ? "sg-muted" : "missing"}>{r.exists ? r.path : "Ordner fehlt"}</span>
          </button>
          <time>{when(r.when)}</time>
          <button type="button" disabled={pending} title="Aus der Liste nehmen" aria-label={r.name + " aus der Liste nehmen"} onClick={() => void drop(r.path)}>×</button>
        </div>
      ))}
    </div>
  );
}

export function RecentPanel() {
  return (
    <Win title="Zuletzt geöffnet" width={560} height={420} onClose={closePanel} footer={<Btn onClick={closePanel}>Schliessen</Btn>}>
      <RecentList onOpened={closePanel} />
    </Win>
  );
}
