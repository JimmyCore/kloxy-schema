import { useEffect, useState } from "react";
import { settingsIpc, type FolderTree } from "../../settings/ipc";
import { useUi } from "../../state";
import { openPanel } from "../panels/index";
import { useDock } from "../../dock/store";
import { zoneOfTab } from "../../dock/model";
import { PageViewPicker, ProjectNavigator } from "./ProjectNavigator";
import { FolderRows } from "./FolderRows";
import { ListPages } from "./ListPages";
import type { MenuAt } from "./PageMenu";
import { PageRow } from "./PageRow";
import { COLLAPSED_KEY, VIEW_KEY, collapsed, lsSet, pagesMemo, type PagesView } from "./pagesStorage";

/** The "Blätter" tab: all sheets by number, in projects optionally by own folders (sidecar ordner.json, command `proj.folders`). */
export function PageList({ onMenu }: { onMenu: (m: MenuAt) => void }) {
  const integrated = useDock((s) => zoneOfTab(s, "blaetter") === "left");
  const pages = useUi((s) => s.pages);
  const panel = useUi((s) => s.panel);
  const path = useUi((s) => s.docPath);
  const [folders, setFolders] = useState(pagesMemo.folders);
  const tree = folders?.path === path && folders.pages === pages ? folders.tree : null;
  const [mode, setMode] = useState<PagesView>(pagesMemo.view);
  const [, bump] = useState(0);
  // read again when the sheets change or a window (maintain folders, plant …) closes
  useEffect(() => {
    if (mode !== "ordner" || pages.length === 0 || panel) return;
    let alive = true;
    const set = (t: FolderTree | null) => {
      if (!alive) return;
      pagesMemo.folders = t ? { path, pages, tree: t } : undefined;
      setFolders(pagesMemo.folders);
    };
    void settingsIpc.foldersTree().then(set).catch(() => set(null));
    return () => {
      alive = false;
    };
  }, [path, pages, panel, mode]);
  const toggle = (id: number) => {
    if (!collapsed.delete(id)) collapsed.add(id);
    lsSet(COLLAPSED_KEY, JSON.stringify([...collapsed]));
    bump((n) => n + 1);
  };
  const pick = (m: PagesView) => {
    pagesMemo.view = m;
    lsSet(VIEW_KEY, m);
    setMode(m);
  };
  // folders exist only in projects (.ewf); a single sheet has the number 0
  const single = pages.length === 1 && pages[0].num === 0;
  const hasFolders = !!tree && tree.roots.length > 0;
  const content = single || mode === "liste" || !tree?.available ? (
    <ListPages onMenu={onMenu} />
  ) : (
    <div className="sg-tree" role="tree" aria-label="Ordner der Blätter">
      <FolderRows nodes={tree.roots} depth={0} onMenu={onMenu} toggle={toggle} />
      {hasFolders && tree.unsorted.length > 0 && <div className="sg-group"><span>Ohne Ordner</span><span>{tree.unsorted.length}</span></div>}
      {tree.unsorted.map((p) => <PageRow key={p.num} num={p.num} title={p.title} onMenu={onMenu} />)}
      <div role="button" className="sg-row" onClick={() => openPanel("proj.folders")} title="Ordner anlegen, Blätter einordnen">
        <span className="label sg-muted">Ordner bearbeiten …</span>
      </div>
    </div>
  );
  if (integrated) {
    return <ProjectNavigator single={single} mode={mode} pick={pick}>{content}</ProjectNavigator>;
  }
  return (
    <>
      {!single && <PageViewPicker mode={mode} pick={pick} />}
      {content}
    </>
  );
}
