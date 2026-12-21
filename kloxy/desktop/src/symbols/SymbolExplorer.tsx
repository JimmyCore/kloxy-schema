// Three views of the same index. Search uses the same ranking as the picker and the agents.
// Click or Enter arms the symbol tool (like the symbol picker); dragging onto the sheet places the symbol there, using the
// plan of the symbol tool (`tool.place`, `place_plan`), so the preview under the pointer is what gets placed.
// The list is virtual (fixed row height); thumbnails are made only for visible rows and cached.
// The funnel shows only symbols that fit the workspace (principle or electrical). Right click on a symbol: place, favorite,
// edit, copy, export as package; on a library or group: export as package or folder, import symbols (also from the project).
// The parts live in `explorer/`; this file holds the state of the view and wires them together.

import { useEffect, useMemo, useRef, useState } from "react";
import { symbolSet, useUi } from "../state";
import { type ExplorerView, SymEntry, sections, fitsWorkspace, searchRows, words, buildRows } from "./explorerRows";
import { articleTip, clampIndex, collapseOpen, collapseSearch, countHits, firstPick, flip, infoText, nodeDefault, scrollFor, openTo, toggleTo, visibleRange } from "./explorerState";
import { arm, armArticle } from "./explorer/arm";
import { FIT_KEY, ROW } from "./explorer/constants";
import { ExplorerList } from "./explorer/ExplorerList";
import { LibrarySelector, useLibraries } from "./explorer/LibrarySelector";
import { personalTree } from "./personalLibraries";
import { toggleFavorite } from "./explorer/favorites";
import { releaseFocus, useFocusRequest } from "./explorer/focus";
import { downOnSym } from "./explorer/dragPlace";
import { onExplorerKey } from "./explorer/keyboard";
import { menuOnNode, menuOnSym } from "./explorer/menus";
import { mem, writeOpen } from "./explorer/memory";
import { Preview } from "./explorer/Preview";
import { SearchBar } from "./explorer/SearchBar";
import { useHoverPreview } from "./explorer/useHoverPreview";
import { useListHeight } from "./explorer/useListHeight";
import { useSymbolData } from "./explorer/useSymbolData";
import { useSymbolSearch } from "./explorer/useSymbolSearch";
import "./symbolExplorer.css";

export { articleTip };
export { armArticle, armSymbol, symbolIndex } from "./explorer/arm";
export { focusSymbolSearch, openSymbolExplorer } from "./explorer/focus";
export { Marked } from "./explorer/Marked";

// ------------------------------------------------------------------ Explorer view

export function SymbolExplorer() {
  const workspace = useUi(symbolSet);
  const [fitOn, setFitOn] = useState(() => localStorage.getItem(FIT_KEY) !== "0");
  const [view, setView] = useState<ExplorerView>(() => {
    try {
      const v = localStorage.getItem("sg.symbols.view");
      if (v === "sources" || v === "trades") return v;
    } catch {
      // Use the default when storage is unavailable.
    }
    return "classes";
  });
  const [q, setQ] = useState(mem.query);
  const [open, setOpen] = useState<Set<string>>(() => mem.open ?? new Set());
  const { tree, error, lists, setLists } = useSymbolData(setOpen);
  /** nodes opened or closed against their default while searching */
  const [toggled, setToggled] = useState<Set<string>>(new Set());
  const { found, arts } = useSymbolSearch(q, workspace, tree);
  const [sel, setSel] = useState(mem.sel);
  const [scroll, setScroll] = useState(mem.scroll);
  const list = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const dragging = useRef(false);
  const { hover, hideHover, enterRow, cancelPending } = useHoverPreview(list, dragging);
  useFocusRequest(input);
  const height = useListHeight(list, tree);

  const library = useLibraries((key) => {
    hideHover();
    changeQuery("");
    setSel("");
    if (key) setNode(key, true);
  });
  const active = library.active;
  const model = useMemo(() => (tree ? sections(tree, view) : null), [tree, view]);
  const fachMap = useMemo(() => new Map((tree?.fach ?? []).map((f) => [f.key, f])), [tree]);
  const fit = useMemo(() => (fitOn ? (e: SymEntry) => fitsWorkspace(e, workspace) : null), [fitOn, workspace]);
  const searching = words(q).length > 0;
  const want = fitOn ? workspace === "prinzip" : null;

  const personal = useMemo(() => active && model ? personalTree(active, model.byId, fit, q, found ?? []) : null, [active, model, fit, q, found]);
  const rows = useMemo(() => {
    if (!model) return [];
    if (personal) {
      const expanded = searching ? new Set(personal.keys.filter((key) => !toggled.has(key))) : open;
      return buildRows(personal.roots, model.byId, { favs: [], recent: [], rev: lists.rev }, expanded);
    }
    if (searching) return found ? searchRows(found, model.byId, fachMap, toggled, want, arts, view) : [];
    return buildRows(model.roots, model.byId, lists, open, fit);
  }, [model, personal, fachMap, lists, open, fit, searching, found, toggled, want, arts, view]);
  const hits = useMemo(() => (!searching || !model ? -1 : countHits(found, model.byId, want)), [searching, found, model, want]);

  // new hits: the first one is selected, Enter takes it
  useEffect(() => {
    if (!found) return;
    setSel(firstPick(rows));
  }, [found, arts, view, want, personal]);
  const selIdx = rows.findIndex((r) => r.key === sel);

  mem.query = q;
  mem.sel = sel;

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

  const changeView = (next: ExplorerView) => {
    if (next === view) return;
    hideHover();
    setView(next);
    setSel("");
    setToggled(new Set());
    if (list.current) list.current.scrollTop = 0;
    try {
      localStorage.setItem("sg.symbols.view", next);
    } catch {
      // The current tab still works without persistent storage.
    }
  };

  const setNode = (key: string, to: boolean) => {
    if (searching) {
      setToggled(toggleTo(toggled, key, to, nodeDefault(rows.find((x) => x.key === key))));
      return;
    }
    const n = openTo(open, key, to);
    mem.open = n;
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
    mem.open = n;
    writeOpen(n);
    setOpen(n);
    if (list.current) list.current.scrollTop = 0;
  };

  const toggleFav = (id: string) => toggleFavorite(id, lists, setLists);

  const pick = (e: SymEntry) => {
    hideHover();
    releaseFocus();
    void arm(e.sym.id);
  };

  const placeArticle = (a: Parameters<typeof armArticle>[0]) => {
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

  const favSet = useMemo(() => new Set(lists.favs.map((f) => f.toUpperCase())), [lists]);
  const menuCtx = { hideHover, setSel, pick, toggleFav, favSet };
  const dragCtx = { dragging, hideHover, setSel, pick };

  const [start, end] = visibleRange(scroll, height, ROW, rows.length);
  const info = personal ? `${personal.count} ${searching ? "Treffer" : "Symbole"}` : infoText({ loaded: !!tree, total: tree?.total ?? 0, searching, answered: !!found, hits, arts: arts.length });

  return (
    <div className="se" onKeyDown={(e) => onExplorerKey(e, { rows, selIdx, q, height, input, select, toggleFam, setNode, pick, placeArticle, changeQuery })}>
      <LibrarySelector library={library} tree={tree} />
      <SearchBar view={active ? null : view} onView={changeView} input={input} q={q} info={info} fitOn={fitOn} workspace={workspace} onQuery={changeQuery} onToggleFit={toggleFit} onCollapseAll={collapseAll} />
      {personal && personal.missing > 0 && <div className="se-notice">Fehlende Quellen für {personal.missing} Verweise. Bibliothek bearbeiten oder Quelle aktivieren.</div>}
      {active && !active.children.length && !active.symbols.length && (
        <button type="button" className="sg-btn" onClick={() => library.start(active.key)}>Ordner und Symbole hinzufügen …</button>
      )}
      {error ? (
        <div className="sg-muted se-empty">Die Symbolbibliotheken lassen sich nicht lesen: {error}</div>
      ) : !tree ? (
        <div className="sg-muted se-empty">Symbole werden gelesen …</div>
      ) : tree.total === 0 && !active ? (
        <div className="sg-muted se-empty">Keine Symbolbibliothek gefunden. Einstellungen › Ordner › Symbolbibliotheken.</div>
      ) : (
        <ExplorerList
          list={list}
          rows={rows}
          start={start}
          end={end}
          selIdx={selIdx}
          favSet={favSet}
          q={q}
          onScroll={(e) => {
            mem.scroll = e.currentTarget.scrollTop;
            setScroll(mem.scroll);
            if (hover) hideHover();
          }}
          onPointerLeave={cancelPending}
          setSel={setSel}
          setNode={setNode}
          toggleFam={toggleFam}
          toggleFav={toggleFav}
          placeArticle={placeArticle}
          downOnSym={(e, r) => downOnSym(e, r, dragCtx)}
          menuOnSym={(e, r) => menuOnSym(e, r, menuCtx)}
          menuOnNode={(e, r) => {
            if (!active) return menuOnNode(e, r, tree, menuCtx);
            e.preventDefault();
            hideHover();
            library.start(r.key);
          }}
          enterRow={enterRow}
          hideHover={hideHover}
        />
      )}
      {hover && <Preview hover={hover} />}
    </div>
  );
}
