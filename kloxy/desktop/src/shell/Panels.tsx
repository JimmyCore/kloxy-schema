// Contents of the tabs (sheets, devices, properties, AI, checks …) and the status bar. Where a tab sits is decided by the
// dock layout (dock/): left, right, bottom or in a detached window. What the core does not deliver yet is said by the
// empty state in one sentence. The row, sort and numbering logic is in `panelsLogic.ts`.

import { CaretRight, DownloadSimple, Info, Warning, WarningOctagon } from "@phosphor-icons/react";
import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useMemo, useState } from "react";
import { applyPages } from "../commands/open";
import { execKernel } from "../commands/registry";
import { core, type Problem } from "../ipc";
import { settingsIpc, type FolderNode, type FolderTree } from "../settings/ipc";
import { structure, type SheetChoice } from "../plant/ipc_structure";
import { store, useUi, view } from "../state";
import { ChatPanel } from "../ai/Chat";
import { DeviceTree, ObjectList } from "../plant/DeviceTree";
import { ProjectTree, STATE_LABEL, StateIcon } from "../project/ProjectTree";
import { Inspector } from "./Inspector";
import { SymbolExplorer } from "../symbols/SymbolExplorer";
import { PlcAssignTable, PlcCatalog, PlcDemands, PlcFindings, PlcStations } from "../plc/PlcPanels";
import { CheckTabBody, CheckTabCount, isCheckTab } from "../check/CheckTabs";
import { Leitstand } from "../ai/Leitstand";
import { VersionsTab } from "../project/Versions";
import { ArticlesTab } from "../catalog/Articles";
import { ListsTab } from "../lists/Lists";
import { needsYou } from "../ai/TaskList";
import { openPanel } from "./panels/index";
import { openPageProps, RecentList, savePageTemplate } from "../plant/StructurePanels";
import { openSheetTab, openWindowAtCursor } from "./sheetTabs";
import { autoScroll, controllerCounts, countsLabel, dragSlot, dropLine, dropNumber, groupByPlant, ioRows, kindCounts, menuPosition, navKey, navRows, navTarget, nextSort, openCount, pagesLabel, parseCollapsed, startsChain, type Sort, type SortKey } from "./panelsLogic";

function Empty({ text }: { text: string }) {
  return <div className="sg-muted" style={{ padding: "12px", lineHeight: "18px" }}>{text}</div>;
}

function jump(page: number) {
  if (page > 0) view.sheet?.scrollToPage(page);
}

/** Device rows of the project. `mode` "elektro" = to place (open ones first), "prinzip" = aggregates with principle sheets. */
function NavList({ mode }: { mode: "elektro" | "prinzip" }) {
  const nav = useUi((s) => s.nav);
  const devices = useUi((s) => s.fieldDevices);
  const tool = useUi((s) => s.tool);
  const rows = navRows(nav, mode);
  const open = openCount(nav);
  return (
    <>
      {rows.length === 0 ? (
        <Empty text={mode === "elektro" ? "Keine Geräte mit AKS und kein Anlagenmodell in diesem Schema. Zeilen entstehen, sobald Aggregate im Prinzipschema stehen oder Geräte ein AKS tragen." : "Dieses Schema hat noch kein Anlagenmodell. Aggregate entstehen im Prinzipschema oder mit der KI."} />
      ) : (
        <>
          <div className="sg-group"><span>{mode === "elektro" ? "Geräte" : "Aggregate"}</span><span>{mode === "elektro" ? `${open} offen` : rows.length}</span></div>
          {rows.map((r) => {
            // open in the principle schematic: a click starts the chain (click terminals, cable, device on the electrical sheet)
            const chain = startsChain(r, mode);
            return (
            <div key={r.key} role="button" className="sg-row" title={chain ? `${r.key}: im Stromlaufplan zeichnen, dann auf dem Elektroblatt klicken` : `${r.key}, ${STATE_LABEL[r.state]}`} onClick={() => (chain ? void execKernel("pr.chain", `aks=${r.aks}`) : jump(navTarget(r, mode)))}>
              <StateIcon state={r.state} />
              <span className="key">{navKey(r)}</span>
              <span className="label">{r.title}</span>
              <span className="end">{pagesLabel(mode === "elektro" ? r.electrical_pages : r.principle_pages)}</span>
            </div>
            );
          })}
        </>
      )}
      {mode === "elektro" && (
        <>
          <div className="sg-group" style={{ marginTop: 8 }}><span>Feldabgang setzen</span><span>{devices.length}</span></div>
          {devices.length === 0 && <Empty text="Keine Feldgeräte in den Bibliotheken." />}
          {devices.map((d) => (
            <div key={d.name} role="button" className={`sg-row${tool === "feeder" ? " is-hover" : ""}`} title={`${d.name}: Klemmen, Kabel und Gerät auf einer Klemmenlinie setzen`} onClick={() => void execKernel("tool.feeder", d.name)}>
              <span className="label">{d.name}</span>
              <span className="end">{d.pins} Anschl.</span>
            </div>
          ))}
        </>
      )}
    </>
  );
}

/** Controllers with their channels per kind. A click filters the I/O table. */
function ControllerList() {
  const io = useUi((s) => s.io);
  const cur = useUi((s) => s.ioController);
  const list = useMemo(() => controllerCounts(io), [io]);
  if (list.length === 0) return <Empty text="Keine Steuergeräte" />;
  return (
    <>
      <div className="sg-group"><span>Steuergeräte</span><span>{list.length}</span></div>
      {list.map(([name, c]) => (
        <div key={name} role="button" className={`sg-row${cur === name ? " is-selected is-focus" : ""}`} onClick={() => store.set({ ioController: cur === name ? "" : name })} title={`${name}: Tabelle filtern`}>
          <span className="label sg-mono">{name}</span>
          <span className="end">{countsLabel(c)}</span>
        </div>
      ))}
    </>
  );
}

/** Devices by AKS (navigator): per plant the devices and aggregates with state and sheets. */
function AksList() {
  const nav = useUi((s) => s.nav);
  const groups = useMemo(() => groupByPlant(nav), [nav]);
  if (nav.length === 0) return <Empty text="Keine Geräte mit AKS" />;
  return (
    <>
      {groups.map(([anl, rows]) => (
        <div key={anl}>
          <div className="sg-group"><span>{anl ? `=${anl}` : "Ohne Anlage"}</span><span>{rows.length}</span></div>
          {rows.map((r) => (
            <div key={r.key} role="button" className="sg-row" title={`${r.key}, ${STATE_LABEL[r.state]}`} onClick={() => jump(r.electrical_pages[0] ?? r.principle_pages[0] ?? 0)}>
              <StateIcon state={r.state} />
              <span className="key">{navKey(r)}</span>
              <span className="label">{r.title}</span>
              <span className="end">{pagesLabel([...r.principle_pages, ...r.electrical_pages])}</span>
            </div>
          ))}
        </div>
      ))}
    </>
  );
}

type DevView = "kennzeichen" | "aks" | "objekte";
const DEV_VIEWS: { id: DevView; label: string; tip: string }[] = [
  { id: "kennzeichen", label: "Kennzeichen", tip: "Gerätebaum nach Kennzeichen" },
  { id: "aks", label: "AKS", tip: "Navigator nach Anlage und AKS" },
  { id: "objekte", label: "Objekte", tip: "Objekte des Blatts nach Typ" },
];
let lastDevView: DevView = "kennzeichen";

/** The "Geräte" tab: device tree, AKS navigator and object list of the sheet. */
function DevicesTab() {
  const [v, setV] = useState<DevView>(lastDevView);
  const pick = (x: DevView) => {
    lastDevView = x;
    setV(x);
  };
  return (
    <>
      <div style={{ padding: "6px 12px 0" }}>
        <span className="sg-seg" role="group" aria-label="Ansicht">
          {DEV_VIEWS.map((x) => (
            <span key={x.id} role="button" aria-pressed={x.id === v} title={x.tip} className={`sg-toggle${x.id === v ? " is-on" : ""}`} onClick={() => pick(x.id)}>
              {x.label}
            </span>
          ))}
        </span>
      </div>
      {v === "kennzeichen" ? <DeviceTree /> : v === "aks" ? <AksList /> : <ObjectList />}
    </>
  );
}

const KIND_CHOICES: { id: SheetChoice; label: string }[] = [
  { id: "auto", label: "Blattart: Automatisch" },
  { id: "elektro", label: "Blattart: Elektro" },
  { id: "prinzip", label: "Blattart: Prinzip" },
];

/** Small menu for a row of the sheet list (right click): open in a new tab, properties, sheet kind, move, template, remove. */
function PageMenu({ at, onClose }: { at: { x: number; y: number; num: number }; onClose: () => void }) {
  const [kind, setKind] = useState<SheetChoice | null>(null);
  useEffect(() => {
    let alive = true;
    void structure.pageProps(at.num).then((p) => alive && setKind(p?.kind ?? null)).catch(() => undefined);
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    return () => {
      alive = false;
      window.removeEventListener("keydown", key);
    };
  }, [at.num]);
  const item = (label: string, onClick: () => void, opts?: { checked?: boolean; danger?: boolean }) => (
    <div key={label} role="menuitem" className={`sg-mi${opts?.checked ? " is-checked" : ""}`} style={{ gridTemplateColumns: "16px 1fr", color: opts?.danger ? "var(--danger)" : undefined }} onClick={() => { onClose(); onClick(); }}>
      <span aria-hidden="true">{opts?.checked ? "✓" : ""}</span>
      <span>{label}</span>
    </div>
  );
  const setKindTo = (k: SheetChoice) =>
    void structure
      .sheetKindSet(at.num, k)
      .then((o) => applyPages(o.info, 0, o.message))
      .catch((e) => store.set({ message: String(e) }));
  const { left, top } = menuPosition(at.x, at.y, { w: window.innerWidth, h: window.innerHeight });
  return (
    <div style={{ position: "fixed", inset: 0, zIndex: 40 }} onMouseDown={onClose} onContextMenu={(e) => { e.preventDefault(); onClose(); }}>
      <div className="sg-menu" role="menu" aria-label={`Blatt ${at.num}`} style={{ position: "fixed", left, top, width: 236 }} onMouseDown={(e) => e.stopPropagation()}>
        <div className="sg-group"><span>Blatt {at.num}</span></div>
        {item("In neuem Tab öffnen", () => openSheetTab(at.num))}
        {item("In neuem Fenster öffnen", () => void openWindowAtCursor(at.num))}
        {item("Eigenschaften und Umbenennen …", () => openPageProps(at.num))}
        {KIND_CHOICES.map((k) => item(k.label, () => setKindTo(k.id), { checked: kind === k.id }))}
        {item("Verschieben …", () => store.set({ dialog: "page-move", dialogPage: at.num }))}
        {item("Als Vorlage sichern …", () => void savePageTemplate(at.num))}
        {item("Entfernen …", () => store.set({ dialog: "page-remove", dialogPage: at.num }), { danger: true })}
      </div>
    </div>
  );
}

// ---------------------------------------------------------------- Sheet list: in sheet order or by folders

type MenuAt = { x: number; y: number; num: number };

/** A row of the sheet list. `depth` indents sheets in folders (like `.sg-tree`). */
function PageRow({ num, title, depth = 0, missing, onMenu, drag }: { num: number; title: string; depth?: number; missing?: boolean; onMenu: (m: MenuAt) => void; drag?: { idx: number; line: "top" | "bottom" | ""; moving: boolean; down: (e: React.PointerEvent) => void } }) {
  const cur = useUi((s) => s.page === num);
  const line = drag?.line === "top" ? "inset 0 2px 0 var(--ink)" : drag?.line === "bottom" ? "inset 0 -2px 0 var(--ink)" : undefined;
  return (
    <div
      role="button"
      data-page-idx={drag?.idx}
      className={`sg-row${cur ? " is-selected is-focus" : ""}`}
      style={{ ...(depth ? ({ "--depth": depth } as React.CSSProperties) : null), ...(missing || drag?.moving ? { opacity: 0.55 } : null), ...(line ? { boxShadow: line } : null) }}
      onPointerDown={drag?.down}
      onClick={() => !missing && !dragged && view.sheet?.scrollToPage(num)}
      onContextMenu={(e) => {
        e.preventDefault();
        if (!missing) onMenu({ x: e.clientX, y: e.clientY, num });
      }}
      title={missing ? `${num} ${title}\nDas Blatt gibt es nicht mehr (Ordner pflegen › fehlende Einträge entfernen)` : `${num} ${title}`}
    >
      <span className="key">{num}</span>
      <span className="label">{title}</span>
    </div>
  );
}

/** After a drag the browser still fires a click: that one must not jump to the sheet. */
let dragged = false;

/** Nearest ancestor with its own scroll bar (the tab content). */
function scrollParent(el: HTMLElement | null): HTMLElement | null {
  for (let p = el?.parentElement; p; p = p.parentElement) {
    const o = getComputedStyle(p).overflowY;
    if ((o === "auto" || o === "scroll") && p.scrollHeight > p.clientHeight) return p;
  }
  return null;
}

/** All sheets by number. Dragging reorders: the sheet gets the first free number at the new place. */
function ListPages({ onMenu }: { onMenu: (m: MenuAt) => void }) {
  const pages = useUi((s) => s.pages);
  const [drag, setDrag] = useState<{ num: number; slot: number } | null>(null);
  const drop = async (num: number, slot: number) => {
    const to = dropNumber(pages.map((p) => p.num), num, slot);
    if (to === null) return;
    if (typeof to === "string") return store.set({ message: to });
    try {
      const r = await core.pageMove(num, to);
      applyPages(r.info, to, r.message);
    } catch (e) {
      store.set({ message: String(e) });
    }
  };
  const down = (e: React.PointerEvent, num: number) => {
    if (e.button !== 0) return;
    const y0 = e.clientY;
    const sc = scrollParent(e.currentTarget as HTMLElement);
    let active = false;
    let slot = -1;
    const move = (ev: PointerEvent) => {
      if (!active && Math.abs(ev.clientY - y0) < 5) return;
      active = true;
      document.body.style.cursor = "grabbing";
      if (sc) {
        const r = sc.getBoundingClientRect();
        sc.scrollTop += autoScroll(ev.clientY, r.top, r.bottom);
      }
      const el = (document.elementFromPoint(ev.clientX, ev.clientY) as HTMLElement | null)?.closest<HTMLElement>("[data-page-idx]");
      if (!el) return;
      const i = Number(el.dataset.pageIdx);
      const r = el.getBoundingClientRect();
      slot = dragSlot(i, ev.clientY, r.top, r.height);
      setDrag({ num, slot });
    };
    const up = () => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerup", up, true);
      document.body.style.cursor = "";
      setDrag(null);
      if (!active) return;
      dragged = true;
      window.setTimeout(() => (dragged = false), 0);
      if (slot >= 0) void drop(num, slot);
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", up, true);
  };
  const last = pages.length - 1;
  return (
    <>
      {pages.map((p, i) => (
        <PageRow
          key={p.num}
          num={p.num}
          title={p.title}
          onMenu={onMenu}
          drag={{
            idx: i,
            moving: drag?.num === p.num,
            line: dropLine(drag, i, last),
            down: (e) => down(e, p.num),
          }}
        />
      ))}
    </>
  );
}

type PagesView = "liste" | "ordner";
const VIEW_KEY = "sg.pages.view";
const COLLAPSED_KEY = "sg.pages.collapsed";
const lsGet = (k: string): string | null => {
  try {
    return window.localStorage.getItem(k);
  } catch {
    return null;
  }
};
const lsSet = (k: string, v: string) => {
  try {
    window.localStorage.setItem(k, v);
  } catch {
    /* without storage the view lasts for this session only */
  }
};
/** Remembered across sessions: the view and the collapsed folders (folder id). */
let pagesView: PagesView = lsGet(VIEW_KEY) === "ordner" ? "ordner" : "liste";
const collapsed = new Set<number>(parseCollapsed(lsGet(COLLAPSED_KEY)));

/** Last folder tree read: the folder view does not flash empty when the tab switches. */
let lastTree: FolderTree | null = null;
/** Sheet numbers `lastTree` belongs to: another project does not briefly show the old one's tree */
let lastTreeSig = "";

function FolderRows({ nodes, depth, onMenu, toggle }: { nodes: FolderNode[]; depth: number; onMenu: (m: MenuAt) => void; toggle: (id: number) => void }) {
  return (
    <>
      {nodes.map((n) => {
        const shut = collapsed.has(n.id);
        const total = n.pages.length;
        return (
          <div key={n.id} role="treeitem" aria-expanded={!shut}>
            <div
              role="button"
              className="sg-row"
              style={{ "--depth": depth } as React.CSSProperties}
              title={n.smart ? `${n.name}, intelligenter Ordner: ${n.rule_text}` : n.name}
              onClick={() => toggle(n.id)}
            >
              <CaretRight size={10} weight="bold" aria-hidden="true" style={{ flex: "none", color: "var(--ink-muted)", transform: shut ? undefined : "rotate(90deg)" }} />
              <span className="label" style={{ fontWeight: 600, fontStyle: n.smart ? "italic" : undefined }}>{n.name}</span>
              <span className="end">{total}</span>
            </div>
            {!shut && (
              <>
                <FolderRows nodes={n.children} depth={depth + 1} onMenu={onMenu} toggle={toggle} />
                {n.pages.map((p) => <PageRow key={p.num} num={p.num} title={p.title} depth={depth + 1} missing={p.missing} onMenu={onMenu} />)}
              </>
            )}
          </div>
        );
      })}
    </>
  );
}

/** The "Blätter" tab: all sheets by number, in projects optionally by own folders (sidecar ordner.json, command `proj.folders`). */
function PageList({ onMenu }: { onMenu: (m: MenuAt) => void }) {
  const pages = useUi((s) => s.pages);
  const panel = useUi((s) => s.panel);
  const sig = pages.map((p) => p.num).join(",");
  const [tree, setTree] = useState<FolderTree | null>(lastTreeSig === sig ? lastTree : null);
  const [mode, setMode] = useState<PagesView>(pagesView);
  const [, bump] = useState(0);
  // read again when the sheets change or a window (maintain folders, plant …) closes
  useEffect(() => {
    if (pages.length === 0 || panel) return;
    let alive = true;
    const set = (t: FolderTree | null) => {
      lastTree = t;
      lastTreeSig = sig;
      if (alive) setTree(t);
    };
    void settingsIpc.foldersTree().then(set).catch(() => set(null));
    return () => {
      alive = false;
    };
  }, [pages, panel]);
  const toggle = (id: number) => {
    if (!collapsed.delete(id)) collapsed.add(id);
    lsSet(COLLAPSED_KEY, JSON.stringify([...collapsed]));
    bump((n) => n + 1);
  };
  const pick = (m: PagesView) => {
    pagesView = m;
    lsSet(VIEW_KEY, m);
    setMode(m);
  };
  // folders exist only in projects (.ewf); a single sheet has the number 0
  if (pages.length === 1 && pages[0].num === 0) return <ListPages onMenu={onMenu} />;
  const hasFolders = !!tree && tree.roots.length > 0;
  return (
    <>
      <div style={{ padding: "6px 12px 0" }}>
        <span className="sg-seg" role="group" aria-label="Ansicht der Blätter">
          {([["liste", "Liste", "Alle Blätter nach Nummer, Ziehen ordnet um"], ["ordner", "Ordner", "Blätter in eigenen Ordnern"]] as const).map(([id, label, tip]) => (
            <span key={id} role="button" aria-pressed={mode === id} title={tip} className={`sg-toggle${mode === id ? " is-on" : ""}`} onClick={() => pick(id)}>
              {label}
            </span>
          ))}
        </span>
      </div>
      {mode === "liste" ? (
        <ListPages onMenu={onMenu} />
      ) : !tree ? null : (
        <div className="sg-tree" role="tree" aria-label="Ordner der Blätter">
          <FolderRows nodes={tree.roots} depth={0} onMenu={onMenu} toggle={toggle} />
          {hasFolders && tree.unsorted.length > 0 && <div className="sg-group"><span>Ohne Ordner</span><span>{tree.unsorted.length}</span></div>}
          {tree.unsorted.map((p) => <PageRow key={p.num} num={p.num} title={p.title} onMenu={onMenu} />)}
          <div role="button" className="sg-row" onClick={() => openPanel("proj.folders")} title="Ordner anlegen, Blätter einordnen">
            <span className="label sg-muted">Ordner bearbeiten …</span>
          </div>
        </div>
      )}
    </>
  );
}

/** The "Blätter" tab with its row menu (right click on a sheet). */
function PagesTab() {
  const pages = useUi((s) => s.pages.length);
  const [menu, setMenu] = useState<MenuAt | null>(null);
  if (pages === 0)
    return (
      <>
        <Empty text="Kein Schema geöffnet." />
        <RecentList />
      </>
    );
  return (
    <>
      <PageList onMenu={setMenu} />
      {menu && <PageMenu at={menu} onClose={() => setMenu(null)} />}
    </>
  );
}

/** The "Projekt" tab: tree of sheets, plants and devices, with the sheet menu (right click on a sheet). */
function ProjectTab() {
  const pages = useUi((s) => s.pages.length);
  const [menu, setMenu] = useState<MenuAt | null>(null);
  if (pages === 0)
    return (
      <>
        <Empty text="Kein Schema geöffnet." />
        <RecentList />
      </>
    );
  return (
    <>
      <ProjectTree onPageMenu={setMenu} />
      {menu && <PageMenu at={menu} onClose={() => setMenu(null)} />}
    </>
  );
}

function DevicesOrEmpty() {
  const open = useUi((s) => s.pages.length > 0);
  return open ? <DevicesTab /> : <Empty text="Kein Schema geöffnet." />;
}


const SEV_LABEL: Record<Problem["severity"], string> = { fehler: "Fehler", warnung: "Warnung", hinweis: "Hinweis" };

/** Findings with a shape: octagon = error, triangle = warning, i = hint. A click jumps to the place and selects the objects. */
function ProblemList() {
  const problems = useUi((s) => s.problems);
  const ready = useUi((s) => s.pages.length > 0);
  if (!ready) return <Empty text="Kein Schema geöffnet." />;
  if (problems.length === 0) return <Empty text="Keine Befunde" />;
  const go = (p: Problem) => {
    if (p.page > 0) {
      view.sheet?.scrollToPage(p.page);
      if (p.objs.length) view.sheet?.setSelection(p.objs, p.page);
    }
  };
  return (
    <table className="sg-table">
      <thead>
        <tr><th style={{ width: 28 }} /><th>Befund</th><th style={{ width: 90 }}>Quelle</th><th style={{ width: 60 }}>Blatt</th></tr>
      </thead>
      <tbody>
        {problems.map((p, i) => {
          const a = { size: 14, "aria-label": SEV_LABEL[p.severity], style: { flex: "none", color: p.severity === "fehler" ? "var(--danger)" : "var(--ink)" } } as const;
          return (
            <tr key={i} style={{ cursor: p.page > 0 || p.source === "Abgleich" ? "pointer" : "default" }} title={p.source === "Abgleich" ? "Abgleich öffnen" : undefined} onClick={() => (p.source === "Abgleich" ? openPanel("pr.reconcile") : go(p))}>
              <td>{p.severity === "fehler" ? <WarningOctagon {...a} weight="fill" /> : p.severity === "warnung" ? <Warning {...a} /> : <Info {...a} />}</td>
              <td style={{ userSelect: "text" }}>{p.text}</td>
              <td className="sg-muted">{p.source}</td>
              <td className="mono sg-muted">{p.page > 0 ? p.page : "–"}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

const IO_COLS: { key: SortKey; label: string; w?: number; mono?: boolean }[] = [
  { key: "controller", label: "Kanal", w: 100, mono: true },
  { key: "channel", label: "Art", w: 44 },
  { key: "anl", label: "Anlage", w: 80 },
  { key: "aggregate", label: "Aggregat", w: 150 },
  { key: "code", label: "Datenpunkt", w: 90, mono: true },
  { key: "function", label: "Funktion", w: 130 },
  { key: "device", label: "Gerät", w: 80, mono: true },
  { key: "name", label: "Benennung" },
  { key: "terminals", label: "Klemmen", w: 120, mono: true },
  { key: "page", label: "Blatt", w: 52 },
];

/** I/O table: sortable (click the head), filterable (text, controller from the list on the left), a click jumps to the sheet. */
function IoTable() {
  const io = useUi((s) => s.io);
  const ctrl = useUi((s) => s.ioController);
  const [q, setQ] = useState("");
  const [sort, setSort] = useState<Sort>({ key: "controller", dir: 1 });
  const rows = useMemo(() => ioRows(io, ctrl, q, sort), [io, ctrl, q, sort]);
  const doExport = async () => {
    try {
      const path = await save({ title: "E/A-Liste speichern", defaultPath: "E-A-Liste.csv", filters: [{ name: "CSV (Excel)", extensions: ["csv"] }] });
      if (!path) return;
      const n = await core.ioExport(path);
      store.set({ message: `E/A-Liste gespeichert: ${n} Zeilen` });
    } catch (e) {
      store.set({ message: String(e) });
    }
  };
  if (io.length === 0) return <Empty text="Keine Datenpunkte" />;
  const counts = kindCounts(rows);
  return (
    <>
      <div style={{ display: "flex", alignItems: "center", gap: 8, padding: "4px 12px", position: "sticky", top: 0, background: "var(--surface-1)", zIndex: 1 }}>
        <input className="sg-input" style={{ width: 220 }} placeholder="Filtern …" aria-label="E/A-Tabelle filtern" value={q} onChange={(e) => setQ(e.target.value)} />
        {ctrl && <button type="button" className="sg-btn" onClick={() => store.set({ ioController: "" })}>{ctrl} ×</button>}
        <span className="sg-muted" style={{ flex: 1 }}>{rows.length} von {io.length}, {counts}</span>
        <button type="button" className="sg-btn" onClick={() => void doExport()} title="Als CSV für Excel speichern"><DownloadSimple size={14} /> CSV</button>
      </div>
      <table className="sg-table">
        <thead>
          <tr>
            {IO_COLS.map((c) => (
              <th key={c.key} style={{ width: c.w, cursor: "pointer" }} className={sort.key === c.key ? "is-sorted" : ""} onClick={() => setSort(nextSort(sort, c.key))}>{c.label}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((r, i) => (
            <tr key={i} style={{ cursor: "pointer" }} onClick={() => jump(r.page)}>
              {IO_COLS.map((c) => (
                <td key={c.key} className={c.mono ? "mono" : ""}>{String(r[c.key])}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}

/**
 * Content of a tab (ids in `dock/model.ts`). The tab can sit left, right, bottom or in a detached window; the content is
 * the same everywhere.
 */
export function TabBody({ id }: { id: string }) {
  switch (id) {
    case "projekt":
      return <ProjectTab />;
    case "blaetter":
      return <PagesTab />;
    case "geraete":
      return <DevicesOrEmpty />;
    case "platz":
      return <NavList mode="elektro" />;
    case "aggregate":
      return <NavList mode="prinzip" />;
    case "katalog":
      return <Empty text="Noch nicht verfügbar" />;
    case "module":
      return <ControllerList />;
    case "steuerung":
      return <PlcStations />;
    case "sps-katalog":
      return <PlcCatalog />;
    case "sps-belegung":
      return <PlcAssignTable />;
    case "sps-dp":
      return <PlcDemands />;
    case "sps-pruefen":
      return <PlcFindings />;
    case "symbole":
      return <SymbolExplorer />;
    case "inspektor":
      return <Inspector />;
    case "chat":
      return <ChatPanel />;
    case "pruefen":
      return <ProblemList />;
    case "dp":
      return <Empty text="Noch nicht verfügbar" />;
    case "ea":
      return <IoTable />;
    case "auftraege":
      return <Leitstand />;
    case "versionen":
      return <VersionsTab />;
    case "listen":
      return <ListsTab />;
    case "artikel":
      return <ArticlesTab />;
    default:
      return isCheckTab(id) ? <CheckTabBody id={id} /> : <Empty text="Diesen Reiter gibt es nicht mehr." />;
  }
}

function PagesCount() {
  const n = useUi((s) => s.pages.length);
  return <span className="count">{n}</span>;
}

function ProblemsCount() {
  const n = useUi((s) => s.problems.length);
  return n > 0 ? <span className="count">{n}</span> : null;
}

function WaitingCount() {
  const n = useUi((s) => s.ai?.tasks.filter((t) => t.parent == null && needsYou(t)).length ?? 0);
  return n > 0 ? <span className="count" title="Aufträge, die dich brauchen">{n}</span> : null;
}

/** Number behind the label of a tab (sheets, findings, waiting tasks). */
export function TabCount({ id }: { id: string }) {
  if (id === "blaetter") return <PagesCount />;
  if (id === "pruefen") return <ProblemsCount />;
  if (id === "auftraege") return <WaitingCount />;
  if (isCheckTab(id)) return <CheckTabCount id={id} />;
  return null;
}

// Status bar: its own file (hover cards, settings per field)
export { StatusBar } from "./StatusBar";
