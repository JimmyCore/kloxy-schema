// Symbol explorer: the "Symbole" tab in the left column. On top favorites and recently used, then the subject groups
// (motors and drives, protection …, `kxsdk::symgroups`): own libraries' symbols first, foreign ones (basic symbols …)
// collapsed per library. At the bottom "Bibliotheken": the store (library > group > subgroup) for export and import.
// The search field asks the core's search (`symbols_find`, the same as Insert, the picker and the AI): hits by subject
// group, own first, foreign ones and other sheet kinds collapsed at the end.
// Click or Enter arms the symbol tool (like the symbol picker); dragging onto the sheet places the symbol there, using the
// plan of the symbol tool (`tool.place`, `place_plan`), so the preview under the pointer is what gets placed.
// The list is virtual (fixed row height); thumbnails are made only for visible rows and cached.
// The funnel shows only symbols that fit the workspace (principle or electrical). Right click on a symbol: place, favorite,
// edit, copy, export as package; on a library or group: export as package or folder, import symbols (also from the project).

import { ArrowsInLineVertical, CaretDown, CaretRight, Funnel, MagnifyingGlass, Package, Star, X } from "@phosphor-icons/react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { execKernel, runCommand } from "../commands/registry";
import { sym as symEdit, type RoleUse } from "../catalog/ipc";
import { symbolsIpc, type ArtHit, type SymFound, type SymLists, type SymTree } from "./ipc";
import { openLocalMenu } from "../shell/ContextMenu";
import { showSymbol } from "../plant/DeviceTree";
import { editSymbolInEditor } from "./SymbolEditPanel";
import { exportSymbols, openSymbolImport, pickImportSource } from "./SymbolIoPanels";
import { showTab } from "../dock/actions";
import { isFloat } from "../dock/model";
import { store, useUi, view } from "../state";
import { loadSymbol } from "./SymbolPicker";
import { addToBar, disarmPart, dropIndexAt, overBar, setFavs } from "./parts";
import { onSymbolsChanged } from "./symbolCache";
import { blit, symbolBitmap, symbolBitmapNow } from "./symbolThumb";
import { EDITABLE, SymEntry, Row, sections, scopeOfKey, fitsWorkspace, searchRows, words, buildRows } from "./explorerRows";
import { articleTip, clampIndex, collapseOpen, collapseSearch, countHits, firstPick, flip, infoText, keyAction, markSegments, nodeDefault, pageRows, previewTop, scrollFor, openTo, toggleTo, visibleRange } from "./explorerState";
import "./symbolExplorer.css";

export { articleTip };

/** Row height (px), the same for all rows so the list never jumps */
const ROW = 32;
/** Edge length of the thumbnail in a row */
const THUMB = 28;
/** Edge length of the large preview on hover */
const PREVIEW = 176;
/** Pointer movement in px after which a click becomes a drag */
const DRAG_PX = 6;
const OPEN_KEY = "sg.symbols.open";
const FIT_KEY = "sg.symbols.fit";
/** Most hits the search fetches */
const FIND_MAX = 400;
/** Most articles the search shows */
const ART_MAX = 40;

// ------------------------------------------------------------------ State that survives switching tabs

let treeCache: SymTree | null = null;
let treeLoad: Promise<SymTree> | null = null;
let listsCache: SymLists = { favs: [], recent: [], rev: 0 };
let lastQuery = "";
let lastScroll = 0;
let lastSel = "";
let focusWanted = false;
const focusHooks = new Set<() => void>();

function readOpen(): Set<string> | null {
  try {
    const raw = localStorage.getItem(OPEN_KEY);
    return raw ? new Set(JSON.parse(raw) as string[]) : null;
  } catch {
    return null;
  }
}

function writeOpen(s: Set<string>) {
  try {
    localStorage.setItem(OPEN_KEY, JSON.stringify([...s]));
  } catch {
    // without browser storage the expanded state lasts for this session only
  }
}

let openSet: Set<string> | null = readOpen();

// libraries changed: the tree is fetched again on next use
onSymbolsChanged(() => {
  treeCache = null;
  treeLoad = null;
});

function loadTree(): Promise<SymTree> {
  if (treeCache) return Promise.resolve(treeCache);
  if (!treeLoad) {
    treeLoad = symbolsIpc.tree().then((t) => {
      treeCache = t;
      return t;
    });
    treeLoad.catch(() => (treeLoad = null));
  }
  return treeLoad;
}

/** Shows the explorer (the tab wherever it is, also detached) and focuses the search field: command `tool.symbol`. */
export function openSymbolExplorer() {
  store.set({ message: "SYMBOL" });
  const z = showTab("symbole", { focus: true });
  // detached: the explorer window focuses its own search field (asked over the bridge)
  if (!z || !isFloat(z)) focusSymbolSearch();
}

/** Focuses the explorer's search field in this window (at once or as soon as the explorer appears). */
export function focusSymbolSearch() {
  focusWanted = true;
  focusHooks.forEach((f) => f());
}

/** Arms the symbol tool with the symbol; the ghost appears at once, the core's plan follows. */
async function arm(id: string) {
  disarmPart();
  await execKernel("tool.place", id);
  // ghost only while the symbol tool still runs (dragging into the parts bar cancels it)
  void loadSymbol(id).then((d) => store.get().tool === "place" && view.sheet?.seedGhost(id, d?.items ?? null));
}

/** Places an article: its symbol hangs on the pointer, the device gets type and pin names
 * (`tool.place.article`, like "Setzen" in the article tab). Without a symbol the status line says why. */
export async function armArticle(a: ArtHit) {
  if (!a.symbol) {
    store.set({ message: a.missing || `Kein Symbol für ${a.typ}` });
    return;
  }
  disarmPart();
  const r = await execKernel("tool.place.article", a.typ);
  if (!r.ok) return;
  void loadSymbol(a.symbol).then((d) => store.get().tool === "place" && view.sheet?.seedGhost(a.symbol, d?.items ?? null));
}

/** Takes the focus out of the explorer so R (rotate), Esc and the sheet keys work again. */
function releaseFocus() {
  const a = document.activeElement as HTMLElement | null;
  if (a && a !== document.body) a.blur();
}

/** All symbols with their place and search text (for quick insert at the pointer). */
export async function symbolIndex(): Promise<{ all: SymEntry[]; byId: Map<string, SymEntry> }> {
  const { byId } = sections(await loadTree());
  return { all: [...byId.values()], byId };
}

/** Arms a symbol (preview at the pointer), like a click in the explorer. */
export const armSymbol = (id: string) => arm(id);

/** A name with the search words highlighted. */
export function Marked({ text, q }: { text: string; q: string }) {
  const ws = words(q);
  if (!ws.length) return <>{text}</>;
  let at = 0;
  const out = markSegments(text, ws).map((s) => {
    const key = at;
    at += s.text.length;
    return s.hit ? <mark key={key} className="se-hit">{s.text}</mark> : s.text;
  });
  return <>{out}</>;
}

function Thumb({ id, size }: { id: string; size: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    let alive = true;
    const cv = ref.current;
    if (!cv) return;
    const now = symbolBitmapNow(id, size, size >= 64);
    if (now !== undefined) {
      if (now) blit(cv, now);
      return;
    }
    cv.getContext("2d")?.clearRect(0, 0, cv.width, cv.height);
    void symbolBitmap(id, size, size >= 64).then((b) => {
      if (alive && b && ref.current) blit(ref.current, b);
    });
    return () => {
      alive = false;
    };
  }, [id, size]);
  return <canvas ref={ref} className={size >= 64 ? "se-preview-img" : "se-thumb"} style={{ width: size, height: size }} aria-hidden="true" />;
}

// ------------------------------------------------------------------ Explorer view

export function SymbolExplorer() {
  const nav = useUi((s) => s.nav);
  const tool = useUi((s) => s.tool);
  const workspace = useUi((s) => s.workspace);
  const [fitOn, setFitOn] = useState(() => localStorage.getItem(FIT_KEY) !== "0");
  const [tree, setTree] = useState<SymTree | null>(treeCache);
  const [error, setError] = useState("");
  const [lists, setLists] = useState<SymLists>(listsCache);
  const [q, setQ] = useState(lastQuery);
  const [open, setOpen] = useState<Set<string>>(() => openSet ?? new Set());
  /** nodes opened or closed against their default while searching */
  const [toggled, setToggled] = useState<Set<string>>(new Set());
  /** the core's hits for the search text (`null`: none yet) */
  const [found, setFound] = useState<SymFound[] | null>(null);
  /** articles for the search text */
  const [arts, setArts] = useState<ArtHit[]>([]);
  const seq = useRef(0);
  const [sel, setSel] = useState(lastSel);
  const [scroll, setScroll] = useState(lastScroll);
  const [height, setHeight] = useState(480);
  const [hover, setHover] = useState<{ e: SymEntry; top: number; left: number } | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const hoverTimer = useRef(0);
  const dragging = useRef(false);

  useEffect(() => {
    let alive = true;
    loadTree()
      .then((t) => {
        if (!alive) return;
        setTree(t);
        // first open: favorites and recent expanded, subject groups collapsed (all visible at a glance)
        if (!openSet) {
          openSet = new Set(["fav", "recent"]);
          setOpen(openSet);
        }
      })
      .catch((e) => alive && setError(String(e)));
    return () => {
      alive = false;
    };
  }, []);

  // libraries changed (symbol editor, AI, PLC symbols): fetch the tree again, keep expanded state and search
  useEffect(() => {
    let alive = true;
    const off = onSymbolsChanged(() => {
      void loadTree()
        .then((t) => alive && setTree(t))
        .catch((e) => alive && setError(String(e)));
    });
    return () => {
      alive = false;
      off();
    };
  }, []);

  // star in the ribbon (variant menu, bar): take over the favorites here
  useEffect(() => {
    const f = (e: Event) => {
      const l = (e as CustomEvent<SymLists>).detail;
      listsCache = l;
      setLists(l);
    };
    window.addEventListener("kloxy:symlists", f);
    return () => window.removeEventListener("kloxy:symlists", f);
  }, []);

  // recent follows every placed symbol (the project changes, the tool switches)
  useEffect(() => {
    let alive = true;
    void symbolsIpc
      .lists()
      .then((l) => {
        listsCache = l;
        if (alive) setLists(l);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [nav, tool]);

  // focus request from `tool.symbol`
  useEffect(() => {
    const go = () => {
      if (!focusWanted) return;
      focusWanted = false;
      requestAnimationFrame(() => {
        input.current?.focus();
        input.current?.select();
      });
    };
    focusHooks.add(go);
    go();
    return () => {
      focusHooks.delete(go);
    };
  }, []);

  useLayoutEffect(() => {
    const el = list.current;
    if (!el) return;
    el.scrollTop = lastScroll;
    const ro = new ResizeObserver(() => setHeight(el.clientHeight));
    ro.observe(el);
    setHeight(el.clientHeight);
    return () => ro.disconnect();
  }, [tree]);

  useEffect(() => () => window.clearTimeout(hoverTimer.current), []);

  const model = useMemo(() => (tree ? sections(tree) : null), [tree]);
  const fachMap = useMemo(() => new Map((tree?.fach ?? []).map((f) => [f.key, f])), [tree]);
  const fit = useMemo(() => (fitOn ? (e: SymEntry) => fitsWorkspace(e, workspace) : null), [fitOn, workspace]);
  const searching = words(q).length > 0;
  const want = fitOn ? workspace === "prinzip" : null;

  // search in the core; only the answer to the last question counts
  useEffect(() => {
    if (!words(q).length) {
      setFound(null);
      setArts([]);
      return;
    }
    const my = ++seq.current;
    symbolsIpc
      .find(q, workspace === "prinzip", FIND_MAX)
      .then((r) => my === seq.current && setFound(r))
      .catch((e) => my === seq.current && store.set({ message: String(e) }));
    // articles from two characters on (otherwise almost everything matches)
    if (q.trim().length < 2) setArts([]);
    else
      symbolsIpc
        .articles(q, ART_MAX)
        .then((r) => my === seq.current && setArts(r))
        .catch(() => my === seq.current && setArts([]));
  }, [q, workspace, tree]);

  const rows = useMemo(() => {
    if (!model) return [];
    if (searching) return found ? searchRows(found, model.byId, fachMap, toggled, want, arts) : [];
    return buildRows(model.roots, model.byId, lists, open, fit);
  }, [model, fachMap, lists, open, fit, searching, found, toggled, want, arts]);
  const hits = useMemo(() => (!searching || !model ? -1 : countHits(found, model.byId, want)), [searching, found, model, want]);

  // new hits: the first one is selected, Enter takes it
  useEffect(() => {
    if (!found) return;
    setSel(firstPick(rows));
  }, [found, arts]);
  const selIdx = rows.findIndex((r) => r.key === sel);

  lastQuery = q;
  lastSel = sel;

  const scrollTo = (i: number) => {
    const el = list.current;
    if (!el) return;
    const to = scrollFor(i, ROW, el.scrollTop, el.clientHeight);
    if (to !== null) el.scrollTop = to;
  };
  const select = (i: number) => {
    const r = rows[clampIndex(i, rows.length)];
    if (!r) return;
    setSel(r.key);
    scrollTo(rows.indexOf(r));
  };

  const changeQuery = (v: string) => {
    setQ(v);
    setToggled(new Set());
    if (list.current) list.current.scrollTop = 0;
    if (!words(v).length) setSel("");
  };

  const setNode = (key: string, to: boolean) => {
    if (searching) {
      setToggled(toggleTo(toggled, key, to, nodeDefault(rows.find((x) => x.key === key))));
      return;
    }
    const n = openTo(open, key, to);
    openSet = n;
    writeOpen(n);
    setOpen(n);
  };

  /** Expands or collapses a family (while searching against the default "closed"). */
  const toggleFam = (fk: string) => {
    if (searching) {
      setToggled(flip(toggled, fk));
      return;
    }
    setNode(fk, !open.has(fk));
  };

  const collapseAll = () => {
    if (searching) {
      // all closed: whatever is open by default counts as flipped
      setToggled(collapseSearch(rows));
      return;
    }
    // favorites and recent stay open
    const n = collapseOpen(open);
    openSet = n;
    writeOpen(n);
    setOpen(n);
    if (list.current) list.current.scrollTop = 0;
  };

  const toggleFav = (id: string) => {
    const on = !lists.favs.some((f) => f.toUpperCase() === id.toUpperCase());
    void symbolsIpc
      .fav(id, on)
      .then((l) => {
        listsCache = l;
        setLists(l);
        setFavs(l.favs);
        store.set({ message: on ? `Favorit (auch in der Bauteil-Leiste): ${id}` : `Kein Favorit mehr: ${id}` });
      })
      .catch((e) => store.set({ message: String(e) }));
  };

  const pick = (e: SymEntry) => {
    hideHover();
    releaseFocus();
    void arm(e.sym.id);
  };

  const placeArticle = (a: ArtHit) => {
    hideHover();
    releaseFocus();
    void armArticle(a);
  };

  const toggleFit = () => {
    const on = !fitOn;
    setFitOn(on);
    try {
      localStorage.setItem(FIT_KEY, on ? "1" : "0");
    } catch {
      // then it lasts for this session only
    }
  };

  /** Right click on a symbol: place, favorite, find in project, edit, copy into the company library, use for a role
   * (only an own version of a role's symbol). */
  const menuOnSym = (ev: React.MouseEvent, r: Extract<Row, { t: "sym" }>) => {
    ev.preventDefault();
    hideHover();
    setSel(r.key);
    const e = r.e;
    const at = { x: ev.clientX, y: ev.clientY };
    const title = `${e.sym.name || e.sym.id} (${e.sym.id})`;
    const fav = favSet.has(e.sym.id.toUpperCase());
    const report = (p: Promise<{ message: string } | string>) => void p.then((m) => store.set({ message: typeof m === "string" ? m : m.message })).catch((err) => store.set({ message: String(err) }));
    const copy = () =>
      void symEdit
        .copy(e.sym.id)
        .then((s) => {
          store.set({ message: s.message });
          editSymbolInEditor(s.id, s.library);
        })
        .catch((err) => store.set({ message: String(err) }));
    // "Im Projekt suchen": the devices with this symbol, a click jumps there
    const find = () =>
      void symEdit
        .devices(e.sym.id)
        .then((ds) => {
          if (!ds.length) return store.set({ message: `${e.sym.id} ist im Projekt nicht gesetzt.` });
          const MAX = 30;
          openLocalMenu(
            `${title}: ${ds.length} im Projekt`,
            [
              ...ds.slice(0, MAX).map((d) => ({ label: `${d.tag || "ohne Kennzeichen"}, Blatt ${d.page}`, run: () => void showSymbol(d.page, d.sym) })),
              ...(ds.length > MAX ? [{ label: `${ds.length - MAX} weitere`, enabled: false }] : []),
            ],
            at,
          );
        })
        .catch((err) => store.set({ message: String(err) }));
    void symEdit
      .roleOffers(e.sym.id)
      .catch((): RoleUse[] => [])
      .then((offers) =>
        openLocalMenu(
          title,
          [
            { label: "Setzen", run: () => pick(e) },
            { label: fav ? "Aus den Favoriten" : "Zu den Favoriten", run: () => toggleFav(e.sym.id) },
            { label: "Im Projekt suchen …", run: find },
            { sep: true, label: "" },
            { label: "Bearbeiten …", enabled: e.editable, run: () => editSymbolInEditor(e.sym.id, e.lib) },
            { label: "Kopie in Firmenbibliothek …", run: copy },
            ...offers.map((o) => ({ label: `Für «${o.label}» verwenden`, run: () => report(symEdit.useForRoles(e.sym.id, [o.key])) })),
            { sep: true, label: "" },
            { label: "Als Paket ausgeben …", run: () => void exportSymbols({ library: e.lib, symbol: e.sym.id }, e.sym.id, false) },
          ],
          at,
        ),
      );
  };

  /** Right click on a library, group or subgroup: export (package or .ewl folder), import. */
  const menuOnNode = (ev: React.MouseEvent, r: Extract<Row, { t: "node" }>) => {
    ev.preventDefault();
    hideHover();
    setSel(r.key);
    const scope = scopeOfKey(r.key);
    const lib = scope ? tree?.libs.find((l) => l.path === scope.library) : undefined;
    const own = !!lib && EDITABLE.includes(lib.name.toLowerCase());
    const fromFile = (folder: boolean) =>
      void pickImportSource(folder)
        .then((s) => s && openSymbolImport(s, own && lib ? lib.path : ""))
        .catch((err) => store.set({ message: String(err) }));
    openLocalMenu(
      r.label,
      [
        { label: "Als Paket ausgeben …", enabled: !!scope, run: () => scope && void exportSymbols(scope, r.label, false) },
        { label: "Als Bibliotheksordner ausgeben …", enabled: !!scope, run: () => scope && void exportSymbols(scope, r.label, true) },
        { sep: true, label: "" },
        { label: "Symbole einlesen …", run: () => fromFile(false) },
        { label: "Bibliotheksordner einlesen …", run: () => fromFile(true) },
        { label: "Symbole aus dem Projekt holen …", run: () => openSymbolImport("projekt", own && lib ? lib.path : "") },
      ],
      { x: ev.clientX, y: ev.clientY },
    );
  };

  // ---------------- Pointer: a click arms, dragging onto the sheet places there

  const hideHover = () => {
    window.clearTimeout(hoverTimer.current);
    setHover(null);
  };
  const enterRow = (e: SymEntry, el: HTMLElement) => {
    if (dragging.current) return;
    window.clearTimeout(hoverTimer.current);
    hoverTimer.current = window.setTimeout(() => {
      const r = el.getBoundingClientRect();
      const host = list.current?.getBoundingClientRect();
      const top = previewTop(r.top, window.innerHeight, PREVIEW);
      setHover({ e, top, left: (host?.right ?? r.right) + 6 });
    }, 320);
  };

  const downOnSym = (ev: React.PointerEvent, r: Extract<Row, { t: "sym" }>) => {
    if (ev.button !== 0) return;
    // no text selection, no focus change; the explorer stays as it is
    ev.preventDefault();
    setSel(r.key);
    const [x0, y0] = [ev.clientX, ev.clientY];
    let armed: Promise<void> | null = null;
    const root = document.documentElement;
    const onMove = (m: PointerEvent) => {
      if (!armed && Math.hypot(m.clientX - x0, m.clientY - y0) > DRAG_PX) {
        dragging.current = true;
        hideHover();
        root.classList.add("se-grabbing");
        releaseFocus();
        armed = arm(r.e.sym.id);
      }
    };
    const end = (u: PointerEvent) => {
      window.removeEventListener("pointermove", onMove, true);
      window.removeEventListener("pointerup", end, true);
      window.removeEventListener("pointercancel", end, true);
      root.classList.remove("se-grabbing");
      dragging.current = false;
      if (!armed) {
        // no movement: a click
        if (u.type === "pointerup") pick(r.e);
        return;
      }
      if (u.type !== "pointerup") return;
      // released over the parts bar in the ribbon: as a favorite at that spot, nothing on the sheet
      if (overBar(u.clientX, u.clientY)) {
        const at = dropIndexAt(u.clientX);
        void armed.then(() => {
          if (store.get().tool === "place") runCommand("tool.select");
          void addToBar(store.get().workspace, r.e.sym.id, at);
        });
        return;
      }
      const c = view.sheet;
      // click only once the tool is armed. Esc or right click during the drag ended it: then place nothing.
      // Released beside the sheet (over the explorer, a bar): the tool stays armed, a click into the sheet places.
      void armed.then(() => {
        if (store.get().tool === "place") c?.clickAtClient(u.clientX, u.clientY, u.altKey);
      });
    };
    window.addEventListener("pointermove", onMove, true);
    window.addEventListener("pointerup", end, true);
    window.addEventListener("pointercancel", end, true);
  };

  // ---------------- Keyboard (in the search field and in the list)

  const onKey = (e: React.KeyboardEvent) => {
    const r = rows[selIdx];
    const act = keyAction(e.key, { rows, selIdx, inInput: e.target === input.current, hasQuery: !!q, page: pageRows(height, ROW), plain: !e.ctrlKey && !e.altKey && !e.metaKey });
    if (!act) return;
    if (act.t !== "focus") e.preventDefault();
    switch (act.t) {
      case "select":
        select(act.i);
        break;
      case "family":
        toggleFam(act.key);
        break;
      case "node":
        setNode(act.key, act.open);
        break;
      case "pick":
        if (r?.t === "sym") pick(r.e);
        break;
      case "article":
        if (r?.t === "article") placeArticle(r.a);
        break;
      case "clear":
        changeQuery("");
        break;
      case "release":
        releaseFocus();
        break;
      case "focus":
        // typing in the list continues in the search field
        input.current?.focus();
        break;
    }
  };

  // ---------------- Rendering

  const [start, end] = visibleRange(scroll, height, ROW, rows.length);
  const favSet = useMemo(() => new Set(lists.favs.map((f) => f.toUpperCase())), [lists]);
  const info = infoText({ loaded: !!tree, total: tree?.total ?? 0, searching, answered: !!found, hits, arts: arts.length });

  return (
    <div className="se" onKeyDown={onKey}>
      <div className="se-search">
        <div className="sg-input se-field">
          <MagnifyingGlass size={16} aria-hidden="true" />
          <input ref={input} value={q} onChange={(e) => changeQuery(e.target.value)} placeholder="Symbol suchen" aria-label="Symbole suchen" aria-controls="se-tree" spellCheck={false} />
          {q && (
            <button type="button" className="se-clear" aria-label="Suche leeren (Esc)" title="Suche leeren (Esc)" onClick={() => changeQuery("")}>
              <X size={14} />
            </button>
          )}
        </div>
      </div>
      <div className="se-info">
        <span>{info}</span>
        <button
          type="button"
          className={`sg-btn sg-btn--icon${fitOn ? " is-on" : ""}`}
          aria-pressed={fitOn}
          aria-label={fitOn ? `Nur Symbole für ${workspace === "prinzip" ? "Prinzip" : "Elektro"} (alle zeigen)` : "Alle Symbole (nur passende zeigen)"}
          title={fitOn ? `Nur Symbole für ${workspace === "prinzip" ? "Prinzip" : "Elektro"}` : "Alle Symbole"}
          onClick={toggleFit}
        >
          <Funnel size={14} weight={fitOn ? "fill" : "regular"} />
        </button>
        <button type="button" className="sg-btn sg-btn--icon" aria-label="Gruppen zuklappen" title="Gruppen zuklappen" onClick={collapseAll}>
          <ArrowsInLineVertical size={14} />
        </button>
      </div>
      {error ? (
        <div className="sg-muted se-empty">Die Symbolbibliotheken lassen sich nicht lesen: {error}</div>
      ) : !tree ? (
        <div className="sg-muted se-empty">Symbole werden gelesen …</div>
      ) : tree.total === 0 ? (
        <div className="sg-muted se-empty">Keine Symbolbibliothek gefunden. Einstellungen › Ordner › Symbolbibliotheken.</div>
      ) : (
        <div
          ref={list}
          id="se-tree"
          className="se-list"
          role="tree"
          aria-label="Symbole"
          aria-activedescendant={selIdx >= 0 ? `se-r${selIdx}` : undefined}
          tabIndex={0}
          onScroll={(e) => {
            lastScroll = e.currentTarget.scrollTop;
            setScroll(lastScroll);
            if (hover) hideHover();
          }}
          onPointerLeave={() => window.clearTimeout(hoverTimer.current)}
        >
          <div style={{ height: rows.length * ROW, position: "relative" }}>
            {rows.slice(start, end).map((r, k) => {
              const i = start + k;
              const cls = `se-row se-${r.t}${i === selIdx ? " is-selected" : ""}${r.t === "node" && r.lib ? " is-lib" : ""}`;
              const style = { top: i * ROW, paddingLeft: 6 + r.depth * 14 };
              if (r.t === "info") {
                return (
                  <div key={r.key} id={`se-r${i}`} className={cls} style={style} role="treeitem" aria-level={r.depth + 1} onPointerDown={() => setSel(r.key)}>
                    <span className="se-chev" />
                    <span className="se-note">{r.text}</span>
                  </div>
                );
              }
              if (r.t === "article") {
                const a = r.a;
                return (
                  <div
                    key={r.key}
                    id={`se-r${i}`}
                    className={`${cls}${a.symbol ? "" : " is-off"}`}
                    style={style}
                    role="treeitem"
                    aria-level={r.depth + 1}
                    aria-selected={i === selIdx}
                    aria-label={`Artikel ${a.maker} ${a.typ}`}
                    title={articleTip(a)}
                    onPointerDown={(e) => {
                      if (e.button !== 0) return;
                      e.preventDefault();
                      setSel(r.key);
                      placeArticle(a);
                    }}
                  >
                    <span className="se-chev" />
                    {a.symbol ? <Thumb id={a.symbol} size={THUMB} /> : <Package size={THUMB - 4} aria-hidden="true" className="se-pkg" />}
                    <span className="se-name">
                      <Marked text={a.typ} q={q} /> <span className="se-variant"><Marked text={[a.maker, a.name].filter(Boolean).join(", ")} q={q} /></span>
                    </span>
                  </div>
                );
              }
              if (r.t === "node") {
                return (
                  <div
                    key={r.key}
                    id={`se-r${i}`}
                    className={cls}
                    style={style}
                    role="treeitem"
                    aria-level={r.depth + 1}
                    aria-expanded={r.open}
                    aria-selected={i === selIdx}
                    onPointerDown={(e) => {
                      if (e.button !== 0) return;
                      setSel(r.key);
                      setNode(r.key, !r.open);
                    }}
                    onContextMenu={(e) => menuOnNode(e, r)}
                    title={r.hint}
                  >
                    {r.open ? <CaretDown size={12} className="se-chev" /> : <CaretRight size={12} className="se-chev" />}
                    <span className="se-label">{r.label}</span>
                    <span className="se-count">{r.count}</span>
                  </div>
                );
              }
              const s = r.e.sym;
              const fav = favSet.has(s.id.toUpperCase());
              return (
                <div
                  key={r.key}
                  id={`se-r${i}`}
                  className={cls}
                  style={style}
                  role="treeitem"
                  aria-level={r.depth + 1}
                  aria-selected={i === selIdx}
                  aria-label={r.fam ? `${s.family_title}, ${r.fam.n} Varianten` : `${s.name}, ${s.id}`}
                  aria-expanded={r.fam ? r.fam.open : undefined}
                  onPointerDown={(e) => downOnSym(e, r)}
                  onContextMenu={(e) => menuOnSym(e, r)}
                  onPointerEnter={(e) => enterRow(r.e, e.currentTarget)}
                  onPointerLeave={hideHover}
                >
                  {r.fam ? (
                    <button
                      type="button"
                      className="se-chev se-fam"
                      aria-label={r.fam.open ? "Varianten zuklappen" : "Varianten zeigen"}
                      title={r.fam.open ? "Varianten zuklappen" : `${r.fam.n} Varianten (beim Setzen wechselt Tab)`}
                      onPointerDown={(e) => {
                        e.stopPropagation();
                        e.preventDefault();
                        setSel(r.key);
                        toggleFam(r.fam!.key);
                      }}
                    >
                      {r.fam.open ? <CaretDown size={12} /> : <CaretRight size={12} />}
                    </button>
                  ) : (
                    <span className="se-chev" />
                  )}
                  <Thumb id={s.id} size={THUMB} />
                  <span className="se-name">
                    {r.fam ? (
                      <>
                        <Marked text={s.family_title} q={q} /> <span className="se-variant"><Marked text={s.variant} q={q} /></span>
                      </>
                    ) : r.variant ? (
                      <Marked text={s.variant || s.name || s.id} q={q} />
                    ) : (
                      <Marked text={s.name || s.id} q={q} />
                    )}
                  </span>
                  {r.fam && <span className="se-count" title={`${r.fam.n} Varianten`}>{r.fam.n}</span>}
                  {s.letter ? <span className="se-letter" title={s.art ? `${s.art}, Kennbuchstabe ${s.letter}` : `Kennbuchstabe ${s.letter}`}>{s.letter}</span> : s.art ? <span className="se-art">{s.art}</span> : null}
                  <button
                    type="button"
                    className={`se-star${fav ? " is-on" : ""}`}
                    aria-label={fav ? "Aus den Favoriten" : "Zu den Favoriten"}
                    title={fav ? "Aus den Favoriten" : "Zu den Favoriten"}
                    onPointerDown={(e) => e.stopPropagation()}
                    onClick={(e) => {
                      e.stopPropagation();
                      toggleFav(s.id);
                    }}
                  >
                    <Star size={14} weight={fav ? "fill" : "regular"} />
                  </button>
                </div>
              );
            })}
          </div>
        </div>
      )}
      {hover && (
        <div className="se-preview" style={{ top: hover.top, left: hover.left }} role="tooltip">
          <Thumb id={hover.e.sym.id} size={PREVIEW} />
          <div className="se-pv-name">{hover.e.sym.name || hover.e.sym.id}</div>
          <div className="se-pv-line">
            <span className="sg-mono">{hover.e.sym.id}</span>
            {hover.e.sym.art && <span>{hover.e.sym.art}{hover.e.sym.letter ? ` ${hover.e.sym.letter}` : ""}</span>}
            <span>{hover.e.sym.pins === 1 ? "1 Anschluss" : `${hover.e.sym.pins} Anschlüsse`}</span>
          </div>
          <div className="se-pv-where">{hover.e.where}</div>
        </div>
      )}
    </div>
  );
}
