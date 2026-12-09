// Schnelleinfügen am Zeiger: Rechtsklick auf leere Fläche › «Symbol hier einfügen …» oder Einfg über dem Blatt. Ein
// Suchfeld am Cursor findet Symbole (auf Prinzip-Blättern auch Typicals); Enter oder Klick stellt das Gewählte scharf, die
// Vorschau hängt am Zeiger und der nächste Klick setzt. Ohne Suchwort: Favoriten und zuletzt verwendet. Gesucht wird im Kern
// (`symbols_find`, dieselbe Suche wie Explorer, Wähler und KI): eigene Symbole zuerst, fremde Bibliotheken danach.

import { useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { MagnifyingGlass, Package, SquaresFour } from "@phosphor-icons/react";
import { execKernel } from "../commands/registry";
import { settingsIpc, type TypicalList } from "../settings/ipc";
import { symbolsIpc, type ArtHit, type SymFound, type SymLists } from "./ipc";
import { store, view } from "../state";
import { openTypical } from "../settings/SettingsPanels";
import { Thumb } from "../shell/Ribbon";
import { onSymbolsChanged } from "./symbolCache";
import { armArticle, armSymbol, articleTip, Marked, openSymbolExplorer, symbolIndex } from "./SymbolExplorer";
import { words, type SymEntry } from "./explorerRows";

// ---------------------------------------------------------------- Zustand

interface Open {
  /** Bildschirmpunkt (Ecke des Fensters) */
  x: number;
  y: number;
  page: number;
  /** Blattpunkt des Rechtsklicks (für ein Typical ohne Anlage) */
  sheet?: { x: number; y: number };
}

let state: Open | null = null;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
const subscribe = (f: () => void) => {
  subs.add(f);
  return () => subs.delete(f);
};

// letzter Zeigerpunkt (Einfg öffnet dort)
let pointer = { x: 200, y: 200 };
window.addEventListener("pointermove", (e) => (pointer = { x: e.clientX, y: e.clientY }), { passive: true, capture: true });

/** Suchfenster am Bildschirmpunkt öffnen (ohne Punkt: am Zeiger). */
export function openQuickInsert(at?: { x: number; y: number }, sheet?: { page: number; x: number; y: number }) {
  const p = at ?? pointer;
  state = { x: p.x, y: p.y, page: sheet?.page ?? store.get().page, sheet: sheet ? { x: sheet.x, y: sheet.y } : undefined };
  emit();
}

/** Befehl `tool.symbol` (Einfg): über dem Blatt das Suchfenster am Zeiger, sonst der Symbol-Explorer. */
export function quickInsertOrExplorer() {
  if (view.sheet?.inside && store.get().pages.length > 0) openQuickInsert();
  else openSymbolExplorer();
}

function close() {
  if (state) {
    state = null;
    emit();
  }
}

// ---------------------------------------------------------------- Treffer

type Hit =
  | { t: "head"; key: string; label: string }
  | { t: "sym"; key: string; e: SymEntry; via?: string; variants?: number }
  | { t: "typ"; key: string; id: string; name: string; count: number; tip: string }
  | { t: "art"; key: string; a: ArtHit };

let index: Promise<{ all: SymEntry[]; byId: Map<string, SymEntry> }> | null = null;
const loadIndex = () => {
  if (!index) {
    index = symbolIndex();
    index.catch(() => (index = null));
  }
  return index;
};

onSymbolsChanged(() => (index = null));

const MAX = 60;

function build(q: string, idx: { all: SymEntry[]; byId: Map<string, SymEntry> } | null, lists: SymLists | null, typ: TypicalList | null, principle: boolean, found: SymFound[] | null, arts: ArtHit[]): Hit[] {
  const ws = words(q);
  const out: Hit[] = [];
  const typs = (typ?.is_project ? typ.typicals : []).filter((t) => ws.every((w) => `${t.name} ${t.id} ${t.description} ${t.aggregates.join(" ")}`.toLowerCase().includes(w)));
  if (ws.length === 0) {
    const group = (key: string, label: string, ids: string[]) => {
      const es = ids.map((id) => idx?.byId.get(id.toUpperCase())).filter((e): e is SymEntry => !!e);
      if (!es.length) return;
      out.push({ t: "head", key: `h:${key}`, label });
      for (const e of es) out.push({ t: "sym", key: `${key}:${e.sym.id}`, e });
    };
    group("fav", "Favoriten", lists?.favs ?? []);
    group("recent", "Zuletzt verwendet", lists?.recent ?? []);
  }
  if (principle && typs.length) {
    out.push({ t: "head", key: "h:typ", label: "Typicals" });
    for (const t of typs.slice(0, ws.length ? 8 : 20)) out.push({ t: "typ", key: `typ:${t.id}`, id: t.id, name: t.name, count: t.aggregates.length, tip: [t.name, t.description, t.aggregates.join(", ")].filter(Boolean).join("\n") });
  }
  if (ws.length && idx && found) {
    // Reihenfolge des Kerns: eigene, fremde je Bibliothek, andere Blattart; höchstens MAX Zeilen
    const hits = found.filter((h) => idx.byId.has(h.id.toUpperCase())).slice(0, MAX);
    const parts: [string, SymFound[]][] = [];
    const part = (label: string) => {
      let p = parts.find((x) => x[0] === label);
      if (!p) parts.push((p = [label, []]));
      return p[1];
    };
    for (const h of hits) part(h.aside ? "Andere Blattart" : h.own ? "Symbole" : `Aus ${h.library}`).push(h);
    for (const [label, hs] of parts) {
      out.push({ t: "head", key: `h:${label}`, label: `${label} (${hs.length})` });
      for (const h of hs) out.push({ t: "sym", key: `s:${h.id}`, e: idx.byId.get(h.id.toUpperCase())!, via: h.via, variants: h.variants.length });
    }
  }
  // Artikel: «3RV2», «Grundfos»; Enter setzt das Symbol mit Typ und Anschlussnamen
  if (ws.length && arts.length) {
    out.push({ t: "head", key: "h:art", label: `Artikel (${arts.length})` });
    for (const a of arts) out.push({ t: "art", key: `a:${a.source}:${a.typ}`, a });
  }
  return out;
}

// ---------------------------------------------------------------- Fenster

const W = 380;

function Popup({ open }: { open: Open }) {
  const [q, setQ] = useState("");
  const [idx, setIdx] = useState<{ all: SymEntry[]; byId: Map<string, SymEntry> } | null>(null);
  const [lists, setLists] = useState<SymLists | null>(null);
  const [typ, setTyp] = useState<TypicalList | null>(null);
  const [found, setFound] = useState<SymFound[] | null>(null);
  const [arts, setArts] = useState<ArtHit[]>([]);
  const seq = useRef(0);
  const [cur, setCur] = useState(0);
  const [pos, setPos] = useState({ left: open.x, top: open.y });
  const box = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const principle = useMemo(() => (store.get().pages.find((p) => p.num === open.page)?.kind || "elektro") === "prinzip", [open.page]);

  useEffect(() => {
    let alive = true;
    void loadIndex().then((i) => alive && setIdx(i)).catch(() => undefined);
    void symbolsIpc.lists().then((l) => alive && setLists(l)).catch(() => undefined);
    if (principle) void settingsIpc.typicalList().then((t) => alive && setTyp(t)).catch(() => undefined);
    const off = () => close();
    window.addEventListener("blur", off);
    window.addEventListener("resize", off);
    return () => {
      alive = false;
      window.removeEventListener("blur", off);
      window.removeEventListener("resize", off);
    };
  }, [principle]);

  // Suche im Kern; nur die Antwort auf die letzte Frage zählt
  useEffect(() => {
    if (!words(q).length) {
      setArts([]);
      return setFound(null);
    }
    const my = ++seq.current;
    void symbolsIpc
      .find(q, principle, 200)
      .then((r) => my === seq.current && setFound(r))
      .catch(() => undefined);
    if (q.trim().length < 2) setArts([]);
    else
      void symbolsIpc
        .articles(q, 12)
        .then((r) => my === seq.current && setArts(r))
        .catch(() => my === seq.current && setArts([]));
  }, [q, principle]);

  const hits = useMemo(() => build(q, idx, lists, typ, principle, found, arts), [q, idx, lists, typ, principle, found, arts]);
  const pickable = hits.map((h, i) => (h.t === "head" ? -1 : i)).filter((i) => i >= 0);
  const at = pickable.includes(cur) ? cur : (pickable[0] ?? -1);

  // ins Fenster schieben (rechts/unten nicht hinaus)
  useLayoutEffect(() => {
    const r = box.current?.getBoundingClientRect();
    if (!r) return;
    setPos({ left: Math.max(4, Math.min(open.x, window.innerWidth - W - 4)), top: Math.max(4, Math.min(open.y, window.innerHeight - r.height - 4)) });
  }, [open, hits.length]);
  useEffect(() => {
    list.current?.querySelector<HTMLElement>(`[data-qi="${at}"]`)?.scrollIntoView({ block: "nearest" });
  }, [at]);

  const choose = (h: Hit | undefined) => {
    if (!h || h.t === "head") return;
    close();
    if (h.t === "sym") void armSymbol(h.e.sym.id);
    else if (h.t === "art") void armArticle(h.a);
    else {
      const plant = typ?.default_plant?.trim() ?? "";
      if (plant) void execKernel("tool.typical", `typ=${h.id};anlage=${plant}`);
      else openTypical(open.sheet ? { page: open.page, ...open.sheet } : undefined);
    }
  };
  const move = (d: number) => {
    if (!pickable.length) return;
    const i = pickable.indexOf(at);
    setCur(pickable[Math.max(0, Math.min(pickable.length - 1, (i < 0 ? 0 : i) + d))]);
  };

  return (
    <div style={{ position: "fixed", inset: 0, zIndex: 61 }} onMouseDown={close} onContextMenu={(e) => { e.preventDefault(); close(); }}>
      <div ref={box} className="sg-qi" role="dialog" aria-label="Symbol einfügen" style={{ left: pos.left, top: pos.top, width: W }} onMouseDown={(e) => e.stopPropagation()}>
        <div className="sg-qi-search">
          <MagnifyingGlass size={14} aria-hidden="true" />
          <input
            autoFocus
            value={q}
            spellCheck={false}
            placeholder={principle ? "Symbol oder Typical suchen" : "Symbol suchen"}
            aria-label="Symbol suchen"
            onChange={(e) => {
              setQ(e.target.value);
              setCur(0);
            }}
            onKeyDown={(e) => {
              const stop = () => {
                e.preventDefault();
                e.stopPropagation();
              };
              if (e.key === "Escape") (stop(), close());
              else if (e.key === "ArrowDown") (stop(), move(1));
              else if (e.key === "ArrowUp") (stop(), move(-1));
              else if (e.key === "PageDown") (stop(), move(8));
              else if (e.key === "PageUp") (stop(), move(-8));
              else if (e.key === "Enter") (stop(), choose(hits[at]));
            }}
          />
        </div>
        <div ref={list} className="sg-qi-list" role="listbox" aria-label="Treffer">
          {hits.length === 0 && <div className="sg-qi-empty">{!idx ? "Symbole werden geladen …" : q.trim() ? (found ? "Keine Treffer" : "Suche …") : "Suchwort eingeben"}</div>}
          {hits.map((h, i) =>
            h.t === "head" ? (
              <div key={h.key} className="sg-qi-head">{h.label}</div>
            ) : (
              h.t === "art" ? (
              <div key={h.key} data-qi={i} role="option" aria-selected={i === at} className={`sg-qi-row${i === at ? " is-cur" : ""}`} onMouseMove={() => i !== at && setCur(i)} onClick={() => choose(h)} title={articleTip(h.a)}>
                <span className="pic">{h.a.symbol ? <Thumb id={h.a.symbol} size={24} /> : <Package size={18} aria-hidden="true" />}</span>
                <span className="name"><Marked text={h.a.typ} q={q} /></span>
                <span className="tag">{h.a.maker || h.a.group}</span>
              </div>
            ) : (
              <div key={h.key} data-qi={i} role="option" aria-selected={i === at} className={`sg-qi-row${i === at ? " is-cur" : ""}`} onMouseMove={() => i !== at && setCur(i)} onClick={() => choose(h)} title={h.t === "sym" ? `${h.e.sym.name}\n${h.e.where}${h.via ? `\ngefunden über «${h.via}»` : ""}${h.variants && h.variants > 1 ? `\n${h.variants} Varianten: beim Setzen wechselt Tab` : ""}` : h.tip}>
                <span className="pic">{h.t === "sym" ? <Thumb id={h.e.sym.id} size={24} /> : <SquaresFour size={18} aria-hidden="true" />}</span>
                <span className="name"><Marked text={h.t === "sym" ? h.e.sym.name : h.name} q={q} /></span>
                <span className="tag">{h.t === "sym" ? h.e.sym.id : `${h.count} Aggregate`}</span>
              </div>
            )
            ),
          )}
        </div>
      </div>
    </div>
  );
}

/** Einhängen in `App`. */
export function QuickInsertHost() {
  const open = useSyncExternalStore(subscribe, () => state);
  useEffect(() => {
    const off = store.subscribe(() => {
      if (store.get().dialog || store.get().panel) close();
    });
    return () => {
      off();
    };
  }, []);
  return open ? <Popup key={`${open.x},${open.y},${open.page}`} open={open} /> : null;
}
