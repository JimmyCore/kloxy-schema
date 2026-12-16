// Linke Spalte, Reiter „Projekt“: ein Baum über das ganze Projekt, wie der Projektbaum einer IDE.
//
//   Prinzipschema › Blätter
//   Stromlaufplan › Blätter
//   Listen › Blätter (nur wenn es welche gibt)
//   Anlagen › Anlage › Aggregat/Gerät mit AKS (Zustand: offen, platziert, abweichend)
//   Projekt › Art › Objekt › Verknüpfungen (→ verweist auf, ← wird verwiesen von); Klick öffnet das Fenster des Objekts
//   Geräte › Art › Kennzeichen › Symbole
//
// Bedienung wie ein Baum: Klick wählt und springt, Pfeil links/rechts klappt zu/auf, hoch/runter wandert, Enter springt,
// Rechtsklick auf ein Blatt öffnet sein Menü. Das Suchfeld filtert alle Ebenen und klappt die Treffer auf. Aufgeklappte
// Knoten bleiben über Sitzungen gemerkt. Die Geräte lädt der Baum erst, wenn sie aufgeklappt oder gesucht werden.

import { CaretRight, CheckCircle, Circle, Warning } from "@phosphor-icons/react";
import { useEffect, useMemo, useRef, useState } from "react";
import type { NavInfo } from "../ipc";
import { structure, type DevTree } from "../plant/ipc_structure";
import { openPanel } from "../shell/panels/open";
import { store, useUi, view } from "../state";
import { showSymbol } from "../plant/DeviceTree";
import { focusObject, panelOf } from "./focus";
import { proj } from "./ipc";
import { filterTree, linkRows, plainLabel, type ObjectLinks, type ProjectTreeOut } from "./objectTree";

export const STATE_LABEL: Record<NavInfo["state"], string> = {
  offen: "offen: im Prinzipschema, noch nicht im Stromlaufplan",
  platziert: "platziert",
  abweichend: "abweichend: im Stromlaufplan, aber nicht im Prinzipschema",
};

/** Zustand nur über die Form: Kreis offen, Haken platziert, Dreieck abweichend. */
export function StateIcon({ state }: { state: NavInfo["state"] }) {
  const p = { size: 14, "aria-label": STATE_LABEL[state] } as const;
  if (state === "platziert") return <CheckCircle {...p} style={{ color: "var(--ink-muted)", flex: "none" }} />;
  if (state === "abweichend") return <Warning {...p} weight="bold" style={{ flex: "none" }} />;
  return <Circle {...p} style={{ flex: "none" }} />;
}

/** Ein sichtbarer Knoten des Baums (schon nach Aufklappen und Suche ausgewählt). */
interface Row {
  id: string;
  level: number;
  label: string;
  /** Nummer, AKS oder Kennzeichen vor der Beschriftung (Festbreitenschrift) */
  key?: string;
  /** rechts: Zahl, Blätter, Lage */
  end?: string;
  title?: string;
  /** hat Kinder (aufklappbar) */
  parent: boolean;
  open: boolean;
  /** gezeigtes Blatt */
  current?: boolean;
  /** Gruppe (fett) */
  strong?: boolean;
  state?: NavInfo["state"];
  run?: () => void;
  page?: number;
}

const OPEN_KEY = "sg.projecttree.open";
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
    /* ohne Speicher bleibt der Baum nur für diese Sitzung aufgeklappt */
  }
};
/** Aufgeklappte Knoten; anfangs die Blätter beider Schemaarten. */
const opened = new Set<string>(
  (() => {
    try {
      const v = JSON.parse(lsGet(OPEN_KEY) ?? "null") as unknown;
      return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : ["s:prinzip", "s:elektro"];
    } catch {
      return ["s:prinzip", "s:elektro"];
    }
  })(),
);

const SHEETS: { kind: string; label: string }[] = [
  { kind: "prinzip", label: "Prinzipschema" },
  { kind: "elektro", label: "Stromlaufplan" },
  { kind: "liste", label: "Listen" },
];

const jump = (page: number) => {
  if (page > 0) view.sheet?.scrollToPage(page);
};

/** Das Fenster eines Projektobjekts öffnen, auf dem Objekt. */
const openObject = (id: string) => {
  const panel = panelOf(id);
  if (!panel) return;
  focusObject(id);
  openPanel(panel);
};

/** Alle sichtbaren Zeilen. `needle`: Suche (klein geschrieben), klappt Treffer auf. */
function buildRows(pages: { num: number; title: string; kind: string }[], cur: number, nav: NavInfo[], dev: DevTree | null, needle: string, objs: ProjectTreeOut | null, links: Record<string, ObjectLinks>): Row[] {
  const rows: Row[] = [];
  const hit = (...s: (string | number | undefined)[]) => !needle || s.some((x) => x !== undefined && String(x).toLowerCase().includes(needle));
  const isOpen = (id: string) => !!needle || opened.has(id);
  // Blätter je Art
  for (const s of SHEETS) {
    const list = pages.filter((p) => (p.kind || "elektro") === s.kind && hit(p.num, p.title));
    if (list.length === 0 && (needle || s.kind === "liste" || !pages.some((p) => (p.kind || "elektro") === s.kind))) continue;
    const id = `s:${s.kind}`;
    const open = isOpen(id);
    rows.push({ id, level: 1, label: s.label, end: String(list.length), parent: true, open, strong: true });
    if (open) for (const p of list) rows.push({ id: `p:${p.num}`, level: 2, key: String(p.num), label: p.title, title: `${p.num} ${p.title}`, parent: false, open: false, current: p.num === cur, page: p.num, run: () => jump(p.num) });
  }
  // Anlagen mit AKS
  if (nav.length > 0) {
    const groups = new Map<string, NavInfo[]>();
    for (const r of nav) if (hit(r.aks, r.suggest, r.title, r.anlage)) groups.set(r.anlage || "", [...(groups.get(r.anlage || "") ?? []), r]);
    if (groups.size > 0 || !needle) {
      const open = isOpen("a");
      rows.push({ id: "a", level: 1, label: "Anlagen", end: String(nav.length), parent: true, open, strong: true });
      if (open)
        for (const [anl, list] of [...groups.entries()].sort((a, b) => a[0].localeCompare(b[0], "de", { numeric: true }))) {
          const gid = `a:${anl}`;
          const gopen = isOpen(gid);
          const offen = list.filter((r) => r.state === "offen").length;
          rows.push({ id: gid, level: 2, label: anl ? `=${anl}` : "Ohne Anlage", end: offen ? `${offen} offen` : String(list.length), parent: true, open: gopen });
          if (gopen)
            for (const r of list) {
              const pages2 = [...r.principle_pages, ...r.electrical_pages];
              rows.push({ id: `n:${r.key}`, level: 3, key: r.aks || r.suggest || "–", label: r.title, end: pages2.map((p) => `B${p}`).join(" "), title: `${r.key}: ${STATE_LABEL[r.state]}`, parent: false, open: false, state: r.state, run: () => jump(r.electrical_pages[0] ?? r.principle_pages[0] ?? 0) });
            }
        }
    }
  }
  // Projektobjekte mit ihren Verknüpfungen
  if (objs?.has_project) {
    const groups = filterTree(objs, needle);
    if (groups.length > 0 || !needle) {
      const open = isOpen("o");
      rows.push({ id: "o", level: 1, label: "Projekt", end: String(groups.reduce((n, g) => n + g.items.length, 0)), parent: true, open, strong: true });
      if (open)
        for (const g of groups) {
          const gid = `o:${g.kind}`;
          const gopen = isOpen(gid);
          rows.push({ id: gid, level: 2, label: g.label, end: String(g.items.length), parent: true, open: gopen });
          if (gopen)
            for (const it of g.items) {
              const oid = `o:${it.id}`;
              const oopen = !needle && opened.has(oid);
              rows.push({ id: oid, level: 3, label: plainLabel(it), title: `${it.label}: Fenster öffnen`, parent: true, open: oopen, run: () => openObject(it.id) });
              if (oopen)
                for (const { arrow, link } of linkRows(links[it.id] ?? { to: [], from: [] }))
                  rows.push({ id: `ol:${it.id}:${arrow}:${link.id}`, level: 4, key: arrow, label: `${link.kind_label} ${plainLabel(link)}`, title: `${arrow === "→" ? "verweist auf" : "wird verwiesen von"} ${link.label}`, parent: false, open: false, run: () => openObject(link.id) });
            }
        }
    }
  }
  // Geräte nach Kennzeichen
  const dopen = isOpen("d");
  if (!needle || dev) {
    const groups = (dev?.groups ?? []).map((g) => ({ ...g, tags: g.tags.filter((t) => hit(t.label, t.place, ...t.rows.map((r) => `${r.name} ${r.sign} ${r.typ}`))) })).filter((g) => g.tags.length > 0);
    if (!needle || groups.length > 0) {
      rows.push({ id: "d", level: 1, label: "Geräte", end: dev ? String(dev.total) : undefined, parent: true, open: dopen, strong: true });
      if (dopen && dev)
        for (const g of groups) {
          const gid = `d:${g.title}`;
          const gopen = isOpen(gid);
          rows.push({ id: gid, level: 2, label: g.title, end: String(g.tags.length), parent: true, open: gopen });
          if (gopen)
            g.tags.forEach((t, ti) => {
              const tid = `t:${g.title}|${t.label}|${ti}`;
              const topen = needle ? false : opened.has(tid);
              const first = t.rows.find((r) => r.page);
              const tp = [...new Set(t.rows.map((r) => r.page).filter((p): p is number => !!p))];
              rows.push({ id: tid, level: 3, key: t.label, label: t.place, end: tp.slice(0, 3).map((p) => `B${p}`).join(" ") + (tp.length > 3 ? " …" : ""), title: `${t.label}${t.place ? " " + t.place : ""}: ${t.rows.length} Symbol${t.rows.length === 1 ? "" : "e"}`, parent: t.rows.length > 1, open: topen, run: first?.page ? () => void showSymbol(first.page!, first.sym) : undefined });
              if (topen && t.rows.length > 1)
                for (const r of t.rows) rows.push({ id: `y:${r.sym}`, level: 4, label: r.name || r.sign || `Symbol ${r.sym}`, end: r.lage, title: `${r.name || r.sign}, Lage ${r.lage}${r.typ ? ", " + r.typ : ""}`, parent: false, open: false, run: r.page ? () => void showSymbol(r.page!, r.sym) : undefined });
            });
        }
    }
  }
  return rows;
}

/** Projektbaum. `onPageMenu`: Rechtsklick auf ein Blatt. */
export function ProjectTree({ onPageMenu }: { onPageMenu: (m: { x: number; y: number; num: number }) => void }) {
  const pages = useUi((s) => s.pages);
  const cur = useUi((s) => s.page);
  const nav = useUi((s) => s.nav);
  const [q, setQ] = useState("");
  const [ver, bump] = useState(0);
  const [focus, setFocus] = useState<string | null>(null);
  const needle = q.trim().toLowerCase();
  // Geräte erst laden, wenn sie gebraucht werden (aufgeklappt oder Suche); nach jeder Änderung neu
  const wantDev = opened.has("d") || !!needle;
  const [dev, setDev] = useState<DevTree | null>(null);
  useEffect(() => {
    if (!wantDev || pages.length === 0) return;
    let alive = true;
    void structure
      .deviceTree()
      .then((t) => alive && setDev(t.is_project ? t : null))
      .catch(() => alive && setDev(null));
    return () => {
      alive = false;
    };
  }, [wantDev, nav, pages]);
  // Projektobjekte laden (das Projekt hat nur wenige); nach jeder Änderung am Projekt neu (Ereignis aus `afterChange`)
  const wantObjs = true;
  const [objs, setObjs] = useState<ProjectTreeOut | null>(null);
  const [links, setLinks] = useState<Record<string, ObjectLinks>>({});
  const [changed, setChanged] = useState(0);
  useEffect(() => {
    const f = () => setChanged((n) => n + 1);
    window.addEventListener("kloxy-project", f);
    return () => window.removeEventListener("kloxy-project", f);
  }, []);
  const openIds = [...opened].filter((k) => k.startsWith("o:") && k.split(":").length === 3).map((k) => k.slice(2));
  const openKey = openIds.join(",") + `|${ver}`;
  useEffect(() => {
    if (!wantObjs || pages.length === 0) return;
    let alive = true;
    void (async () => {
      try {
        const t = await proj.projectTree();
        const known = new Set(t.groups.flatMap((g) => g.items.map((i) => i.id)));
        const want = openIds.filter((id) => known.has(id));
        const got = await Promise.all(want.map(async (id) => [id, await proj.objectLinks(id)] as const));
        if (alive) {
          setObjs(t.has_project ? t : null);
          setLinks(Object.fromEntries(got));
        }
      } catch {
        if (alive) setObjs(null);
      }
    })();
    return () => {
      alive = false;
    };
  }, [wantObjs, pages, nav, changed, openKey]); // eslint-disable-line react-hooks/exhaustive-deps
  const rows = useMemo(() => buildRows(pages, cur, nav, wantDev ? dev : null, needle, wantObjs ? objs : null, links), [pages, cur, nav, dev, wantDev, needle, ver, objs, links, wantObjs]); // eslint-disable-line react-hooks/exhaustive-deps
  const box = useRef<HTMLDivElement>(null);
  const fi = Math.max(0, rows.findIndex((r) => r.id === focus));
  // der fokussierte Knoten bleibt sichtbar
  useEffect(() => {
    if (!focus) return;
    box.current?.querySelector<HTMLElement>(`[data-tree-id="${CSS.escape(focus)}"]`)?.scrollIntoView({ block: "nearest" });
  }, [focus]);

  const toggle = (id: string, to?: boolean) => {
    const on = to ?? !opened.has(id);
    if (on) opened.add(id);
    else opened.delete(id);
    lsSet(OPEN_KEY, JSON.stringify([...opened]));
    bump((n) => n + 1);
  };
  const activate = (r: Row) => {
    setFocus(r.id);
    if (r.parent && !r.run) toggle(r.id);
    else {
      if (r.parent) toggle(r.id, true);
      r.run?.();
    }
  };
  const key = (e: React.KeyboardEvent) => {
    if (rows.length === 0) return;
    const r = rows[fi];
    const go = (i: number) => {
      e.preventDefault();
      setFocus(rows[Math.max(0, Math.min(rows.length - 1, i))].id);
    };
    switch (e.key) {
      case "ArrowDown":
        return go(fi + 1);
      case "ArrowUp":
        return go(fi - 1);
      case "Home":
        return go(0);
      case "End":
        return go(rows.length - 1);
      case "ArrowRight":
        e.preventDefault();
        if (r.parent && !r.open && !needle) toggle(r.id, true);
        else if (r.parent && rows[fi + 1]?.level > r.level) setFocus(rows[fi + 1].id);
        return;
      case "ArrowLeft": {
        e.preventDefault();
        if (r.parent && r.open && !needle) return toggle(r.id, false);
        for (let i = fi - 1; i >= 0; i--) if (rows[i].level < r.level) return setFocus(rows[i].id);
        return;
      }
      case "Enter":
      case " ":
        e.preventDefault();
        return activate(r);
      case "Delete":
        if (r.page) {
          e.preventDefault();
          store.set({ dialog: "page-remove", dialogPage: r.page });
        }
        return;
      case "ContextMenu":
        if (r.page) {
          e.preventDefault();
          const el = box.current?.querySelector<HTMLElement>(`[data-tree-id="${CSS.escape(r.id)}"]`)?.getBoundingClientRect();
          if (el) onPageMenu({ x: el.left + 24, y: el.bottom, num: r.page });
        }
        return;
    }
  };

  return (
    <>
      <div style={{ padding: "6px 12px", height: 36, position: "sticky", top: 0, background: "var(--surface-1)", zIndex: 2 }}>
        <input className="sg-input" placeholder="Blatt, AKS, Kennzeichen" aria-label="Projektbaum filtern" value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.key === "ArrowDown" && (e.preventDefault(), box.current?.focus())} />
      </div>
      {rows.length === 0 && <div className="sg-muted" style={{ padding: "12px", lineHeight: "18px" }}>Keine Treffer</div>}
      <div ref={box} className="sg-tree pt-tree" role="tree" aria-label="Projekt" tabIndex={0} aria-activedescendant={focus ? `pt-${focus}` : undefined} onKeyDown={key}>
        {rows.map((r, i) => (
          <div
            key={r.id}
            id={`pt-${r.id}`}
            data-tree-id={r.id}
            role="treeitem"
            aria-level={r.level}
            aria-expanded={r.parent ? r.open : undefined}
            aria-selected={r.current || undefined}
            className={`sg-row${r.level === 1 ? " pt-root" : ""}${r.current ? " is-selected" : ""}${i === fi && focus ? " is-focus pt-focus" : ""}`}
            style={{ "--depth": r.level - 1 } as React.CSSProperties}
            title={r.title}
            onClick={() => activate(r)}
            onContextMenu={(e) => {
              if (!r.page) return;
              e.preventDefault();
              setFocus(r.id);
              onPageMenu({ x: e.clientX, y: e.clientY, num: r.page });
            }}
          >
            <span
              className="pt-caret"
              aria-hidden="true"
              onClick={(e) => {
                if (!r.parent || needle) return;
                e.stopPropagation();
                setFocus(r.id);
                toggle(r.id);
              }}
            >
              {r.parent && <CaretRight size={10} weight="bold" style={{ transform: r.open ? "rotate(90deg)" : undefined }} />}
            </span>
            {r.state && <StateIcon state={r.state} />}
            {r.key !== undefined && <span className="key">{r.key}</span>}
            <span className="label" style={r.strong ? { fontWeight: 600 } : undefined}>{r.label}</span>
            {r.end && <span className="end">{r.end}</span>}
          </div>
        ))}
      </div>
    </>
  );
}
