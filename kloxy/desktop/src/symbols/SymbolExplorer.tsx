// Symbol-Explorer: linke Spalte, Reiter „Symbole“. Oben Favoriten und Zuletzt verwendet, dann die Fachgruppen (Motoren und
// Antriebe, Schutz …, `kxsdk::symgroups`, Plan S8.1): darin zuerst die Symbole der eigenen Bibliotheken, die fremden
// (Grundsymbole …) zugeklappt je Bibliothek. Ganz unten „Bibliotheken“: die Ablage (Bibliothek › Gruppe › Untergruppe) zum
// Ausgeben und Einlesen. Das Suchfeld fragt die Suche des Kerns (`symbols_find`, dieselbe wie Einfg, Wähler und KI):
// Treffer nach Fachgruppe, eigene zuerst, fremde und andere Blattart zugeklappt am Ende.
// Klick oder Enter stellt das Symbol-Werkzeug scharf (wie der Symbol-Wähler), Ziehen aufs Blatt setzt das Symbol dort: dabei
// gilt der Plan des Symbol-Werkzeugs (`tool.place`, `place_plan`), die Vorschau unter dem Zeiger ist also das, was gesetzt wird.
// Die Liste ist virtuell (feste Zeilenhöhe), Vorschaubilder entstehen nur für sichtbare Zeilen und bleiben im Zwischenspeicher.
// Der Trichter zeigt nur Symbole, die zum Arbeitsbereich passen (Prinzip oder Elektro). Rechtsklick auf ein Symbol: Setzen, Favorit, Bearbeiten, Kopie,
// als Paket ausgeben; auf Bibliothek oder Gruppe: als Paket oder Ordner ausgeben, Symbole einlesen (auch aus dem Projekt).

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
import "./symbolExplorer.css";

/** Zeilenhöhe (px), für alle Zeilen gleich: die Liste springt nie */
const ROW = 32;
/** Kantenlänge des Vorschaubilds in der Zeile */
const THUMB = 28;
/** Kantenlänge der grossen Vorschau beim Verweilen */
const PREVIEW = 176;
/** ab so vielen Pixeln Bewegung wird aus dem Klick ein Ziehen */
const DRAG_PX = 6;
const OPEN_KEY = "sg.symbols.open";
const FIT_KEY = "sg.symbols.fit";
/** so viele Treffer holt die Suche höchstens */
const FIND_MAX = 400;
/** so viele Artikel zeigt die Suche höchstens */
const ART_MAX = 40;

// ------------------------------------------------------------------ Zustand über das Umschalten der Reiter hinaus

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
    // ohne Browserspeicher gilt die Aufklappung nur für diese Sitzung
  }
}

let openSet: Set<string> | null = readOpen();

// neuer Stand der Bibliotheken: der Baum wird beim nächsten Gebrauch neu geholt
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

/** Den Explorer zeigen (Reiter „Symbole“, wo immer er steht, auch gelöst) und das Suchfeld fokussieren: Befehl `tool.symbol` (Einfg, Band „Symbol“). */
export function openSymbolExplorer() {
  store.set({ message: "SYMBOL" });
  const z = showTab("symbole", { focus: true });
  // gelöst: das Fenster des Explorers fokussiert sein Suchfeld selbst (Bitte über die Brücke)
  if (!z || !isFloat(z)) focusSymbolSearch();
}

/** Suchfeld des Explorers in diesem Fenster fokussieren (sofort oder sobald der Explorer erscheint). */
export function focusSymbolSearch() {
  focusWanted = true;
  focusHooks.forEach((f) => f());
}

/** Symbol-Werkzeug mit dem Symbol scharf stellen; das Schattenbild erscheint sofort, der Plan des Kerns folgt. */
async function arm(id: string) {
  disarmPart();
  await execKernel("tool.place", id);
  // Schattenbild nur, solange das Symbol-Werkzeug noch läuft (Ziehen in die Bauteil-Leiste bricht es ab)
  void loadSymbol(id).then((d) => store.get().tool === "place" && view.sheet?.seedGhost(id, d?.items ?? null));
}

/** Artikel setzen: sein Symbol hängt am Zeiger, das Gerät bekommt Typ und Anschlussnamen
 * (`tool.place.article`, wie «Setzen» im Reiter Artikel). Ohne Symbol sagt die Statuszeile warum. */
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

/** Artikel in Worten für Zeile und Tooltip: Hersteller, Bezeichnung, Nummer, Gruppe, Herkunft, Symbol. */
export function articleTip(a: ArtHit): string {
  const lines = [`${a.maker} ${a.typ}`.trim(), a.name, a.article_no && `Artikelnummer ${a.article_no}`, a.group && `Artikelgruppe ${a.group}`, a.source === "katalog" ? "Artikelstamm" : "Artikeldaten (EWF)"];
  lines.push(a.symbol ? `Setzen: Symbol ${a.symbol} mit Typ und Anschlussnamen` : a.missing);
  return lines.filter(Boolean).join("\n");
}

/** Fokus aus dem Explorer nehmen: R (drehen), Esc und die Blatt-Tasten gelten dann wieder. */
function releaseFocus() {
  const a = document.activeElement as HTMLElement | null;
  if (a && a !== document.body) a.blur();
}

/** Alle Symbole mit Fundort und Suchtext (für das Schnelleinfügen am Zeiger). */
export async function symbolIndex(): Promise<{ all: SymEntry[]; byId: Map<string, SymEntry> }> {
  const { byId } = sections(await loadTree());
  return { all: [...byId.values()], byId };
}

/** Symbol scharf stellen (Vorschau am Zeiger), wie ein Klick im Explorer. */
export const armSymbol = (id: string) => arm(id);

/** Name mit hervorgehobenen Suchwörtern. */
export function Marked({ text, q }: { text: string; q: string }) {
  const ws = words(q);
  if (!ws.length) return <>{text}</>;
  const low = text.toLowerCase();
  const mark = new Array<boolean>(text.length).fill(false);
  for (const w of ws) {
    for (let i = low.indexOf(w); i >= 0; i = low.indexOf(w, i + 1)) for (let k = i; k < i + w.length; k++) mark[k] = true;
  }
  const out: React.ReactNode[] = [];
  let i = 0;
  while (i < text.length) {
    let j = i;
    while (j < text.length && mark[j] === mark[i]) j++;
    out.push(mark[i] ? <mark key={i} className="se-hit">{text.slice(i, j)}</mark> : text.slice(i, j));
    i = j;
  }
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

// ------------------------------------------------------------------ Explorer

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
  /** in der Suche gegen die Vorgabe auf- oder zugeklappte Knoten */
  const [toggled, setToggled] = useState<Set<string>>(new Set());
  /** Treffer des Kerns zum Suchtext (`null`: noch keine) */
  const [found, setFound] = useState<SymFound[] | null>(null);
  /** Artikel zum Suchtext */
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
        // erstes Öffnen: Favoriten und Zuletzt aufgeklappt, die Fachgruppen zu (man sieht sie alle auf einen Blick)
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

  // Bibliotheken geändert (Symbol-Editor, KI, SPS-Symbole): den Baum neu holen, Aufklappung und Suche bleiben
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

  // Stern im Menüband (Variantenmenü, Leiste): Favoriten hier übernehmen
  useEffect(() => {
    const f = (e: Event) => {
      const l = (e as CustomEvent<SymLists>).detail;
      listsCache = l;
      setLists(l);
    };
    window.addEventListener("kloxy:symlists", f);
    return () => window.removeEventListener("kloxy:symlists", f);
  }, []);

  // Zuletzt verwendet folgt jedem gesetzten Symbol (das Projekt ändert sich, das Werkzeug wechselt)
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

  // Fokuswunsch von `tool.symbol`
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

  // Suche im Kern; nur die Antwort auf die letzte Frage zählt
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
    // Artikel erst ab zwei Zeichen (sonst passt fast jeder)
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
  const hits = useMemo(() => (!searching || !found || !model ? -1 : found.filter((h) => (want === null || h.principle === want) && model.byId.has(h.id.toUpperCase())).length), [searching, found, model, want]);

  // neue Treffer: der erste ist gewählt, Enter nimmt ihn
  useEffect(() => {
    if (!found) return;
    const first = rows.find((r) => r.t === "sym" || r.t === "article");
    setSel(first ? first.key : "");
  }, [found, arts]);
  const selIdx = rows.findIndex((r) => r.key === sel);

  lastQuery = q;
  lastSel = sel;

  const scrollTo = (i: number) => {
    const el = list.current;
    if (!el || i < 0) return;
    if (i * ROW < el.scrollTop) el.scrollTop = i * ROW;
    else if ((i + 1) * ROW > el.scrollTop + el.clientHeight) el.scrollTop = (i + 1) * ROW - el.clientHeight;
  };
  const select = (i: number) => {
    const r = rows[Math.max(0, Math.min(rows.length - 1, i))];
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
      const r = rows.find((x) => x.key === key);
      const def = r?.t === "node" ? (r.def ?? true) : true;
      const n = new Set(toggled);
      if (to === def) n.delete(key);
      else n.add(key);
      setToggled(n);
      return;
    }
    const n = new Set(open);
    if (to) n.add(key);
    else n.delete(key);
    openSet = n;
    writeOpen(n);
    setOpen(n);
  };

  /** Familie auf- oder zuklappen (in der Suche gegen die Vorgabe «zu»). */
  const toggleFam = (fk: string) => {
    if (searching) {
      const n = new Set(toggled);
      if (n.has(fk)) n.delete(fk);
      else n.add(fk);
      setToggled(n);
      return;
    }
    setNode(fk, !open.has(fk));
  };

  const collapseAll = () => {
    if (searching) {
      // alle zu: wer vorgegeben offen ist, gilt als umgeschaltet
      setToggled(new Set(rows.filter((r) => r.t === "node" && (r.def ?? true)).map((r) => r.key)));
      return;
    }
    // Favoriten und Zuletzt bleiben offen
    const n = new Set([...open].filter((k) => k === "fav" || k === "recent"));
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
      // gilt dann nur für diese Sitzung
    }
  };

  /** Rechtsklick auf ein Symbol: Setzen, Favorit, Im Projekt suchen, Bearbeiten, Kopie in die Firmenbibliothek, für eine
   * Rolle verwenden (nur eine eigene Fassung des Symbols einer Rolle). */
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
    // «Im Projekt suchen»: die Geräte mit diesem Symbol, ein Klick springt hin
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

  /** Rechtsklick auf Bibliothek, Gruppe oder Untergruppe: ausgeben (Paket oder .ewl-Ordner), einlesen. */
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

  // ---------------- Zeiger: Klick stellt scharf, Ziehen aufs Blatt setzt dort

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
      const top = Math.max(8, Math.min(r.top - 8, window.innerHeight - PREVIEW - 120));
      setHover({ e, top, left: (host?.right ?? r.right) + 6 });
    }, 320);
  };

  const downOnSym = (ev: React.PointerEvent, r: Extract<Row, { t: "sym" }>) => {
    if (ev.button !== 0) return;
    // kein Textmarkieren, kein Fokuswechsel; der Explorer bleibt, wie er ist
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
        // ohne Bewegung: ein Klick
        if (u.type === "pointerup") pick(r.e);
        return;
      }
      if (u.type !== "pointerup") return;
      // losgelassen über der Bauteil-Leiste im Menüband: als Favorit an diese Stelle, nichts aufs Blatt
      if (overBar(u.clientX, u.clientY)) {
        const at = dropIndexAt(u.clientX);
        void armed.then(() => {
          if (store.get().tool === "place") runCommand("tool.select");
          void addToBar(store.get().workspace, r.e.sym.id, at);
        });
        return;
      }
      const c = view.sheet;
      // erst klicken, wenn das Werkzeug scharf ist. Esc oder Rechtsklick während des Ziehens haben es beendet: dann nichts setzen.
      // Losgelassen neben dem Blatt (über dem Explorer, einer Leiste): das Werkzeug bleibt scharf, ein Klick ins Blatt setzt.
      void armed.then(() => {
        if (store.get().tool === "place") c?.clickAtClient(u.clientX, u.clientY, u.altKey);
      });
    };
    window.addEventListener("pointermove", onMove, true);
    window.addEventListener("pointerup", end, true);
    window.addEventListener("pointercancel", end, true);
  };

  // ---------------- Tastatur (im Suchfeld und in der Liste)

  const onKey = (e: React.KeyboardEvent) => {
    const inInput = e.target === input.current;
    const r = rows[selIdx];
    const page = Math.max(1, Math.floor(height / ROW) - 1);
    const lr = !inInput || !q;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      select(selIdx < 0 ? 0 : selIdx + 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      select(selIdx < 0 ? 0 : selIdx - 1);
    } else if (e.key === "PageDown") {
      e.preventDefault();
      select(Math.max(0, selIdx) + page);
    } else if (e.key === "PageUp") {
      e.preventDefault();
      select(Math.max(0, selIdx) - page);
    } else if ((e.key === "Home" || e.key === "End") && !inInput) {
      e.preventDefault();
      select(e.key === "Home" ? 0 : rows.length - 1);
    } else if (e.key === "ArrowRight" && lr && r) {
      if (r.t === "sym" && r.fam) {
        e.preventDefault();
        if (!r.fam.open) toggleFam(r.fam.key);
        else select(selIdx + 1);
        return;
      }
      if (r.t !== "node") return;
      e.preventDefault();
      if (!r.open) setNode(r.key, true);
      else select(selIdx + 1);
    } else if (e.key === "ArrowLeft" && lr && r) {
      e.preventDefault();
      if (r.t === "sym" && r.fam?.open) toggleFam(r.fam.key);
      else if (r.t === "node" && r.open) setNode(r.key, false);
      else if (r.parent) select(rows.findIndex((x) => x.key === r.parent));
    } else if (e.key === "Enter" && r) {
      e.preventDefault();
      if (r.t === "sym") pick(r.e);
      else if (r.t === "article") placeArticle(r.a);
      else if (r.t === "node") setNode(r.key, !r.open);
    } else if (e.key === "Escape") {
      e.preventDefault();
      if (q) changeQuery("");
      else releaseFocus();
    } else if (!inInput && e.key.length === 1 && !e.ctrlKey && !e.altKey && !e.metaKey) {
      // in der Liste tippen: weiter im Suchfeld
      input.current?.focus();
    }
  };

  // ---------------- Darstellung

  const start = Math.max(0, Math.floor(scroll / ROW) - 4);
  const end = Math.min(rows.length, Math.ceil((scroll + height) / ROW) + 4);
  const favSet = useMemo(() => new Set(lists.favs.map((f) => f.toUpperCase())), [lists]);
  const artInfo = arts.length ? `, ${arts.length} Artikel` : "";
  const info = !tree ? "" : searching ? (!found ? "Suche …" : hits === 0 ? (arts.length ? `Kein Symbol${artInfo}` : "Kein Symbol passt") : `${hits} Treffer${artInfo}`) : `${tree.total} Symbole`;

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
