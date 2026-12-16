// Dock-Oberfläche: Seitenspalten (je bis zu zwei Gruppen übereinander), unterer Bereich und die Gruppe eines gelösten Fensters.
// Eine Gruppe = Reiterleiste + Inhalt. Die Leiste bleibt eine Zeile und kürzt keine Beschriftung (13 px): passen nicht alle Reiter,
// erscheinen am Rand Pfeile zum Schieben, das Mausrad schiebt auch, und der gewählte Reiter rückt immer ins Bild.
// Reiter ziehen (drag.tsx) oder per Rechtsklick versetzen, lösen, ausblenden. Breiten und Höhen per Ziehen am Rand, gemerkt.

import { ArrowSquareIn, ArrowSquareOut, CaretDown, CaretLeft, CaretRight, Check, DotsThree } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import { ChoicePicker } from "../design/ChoicePicker";
import { HScroll } from "../shell/HScroll";
import { runCommand } from "../commands/registry";
import { CommandLine } from "../shell/CommandLine";
import { TabBody, TabCount } from "../shell/Panels";
import { useUi } from "../state";
import { activateTab, attachTab, attachWindow, detachTabs, hideTabAction, moveTabTo, resetLayout, setDockSizes, showTab } from "./actions";
import { tabPointerDown } from "./drag";
import { activeTab, DOCK_ZONES, isDockZone, isFloat, sideOf, SIZE_LIMITS, TABS, isDockTab, tabLabel, tabMeta, zoneOfTab, ZONE_NAME, type DockZone } from "./model";
import { dock, useDock } from "./store";

const MOVE_LABEL: Record<DockZone, string> = {
  left: "Nach links",
  left2: "Nach links unten",
  right: "Nach rechts",
  right2: "Nach rechts unten",
  bottom: "Nach unten",
};

/** Reiter, die gewählt bleiben, auch wenn ein anderer Reiter der Gruppe vorne ist (Entwurf in der Eingabe der KI). */
const KEEP_MOUNTED = new Set(["chat"]);

function Empty({ text }: { text: string }) {
  return <div className="sg-muted" style={{ padding: "12px", lineHeight: "18px" }}>{text}</div>;
}

// ------------------------------------------------------------------ Menü am Reiter

interface MenuAt {
  x: number;
  y: number;
  tab: string | null;
}

function LeftViewList() {
  const layout = useDock(s => s);
  return (
    <div role="group" aria-label="Ansichten links">
      <div className="sg-group">Ansichten links</div>
      {TABS.filter(t => isDockTab(t.id)).map(t => {
        const zone = zoneOfTab(layout, t.id);
        const home = zone && isDockZone(zone) ? zone : layout.home[t.id]?.zone ?? t.zone;
        if (sideOf(home) !== "left") return null;
        return (
          <button key={t.id} type="button" role="menuitemcheckbox" aria-checked={!!zone} className="sg-mi dk-view-option"
            onClick={() => zone ? hideTabAction(t.id) : showTab(t.id)}>
            {zone ? <Check size={15} aria-hidden="true" /> : <span />}
            <span>{t.label}</span>
          </button>
        );
      })}
    </div>
  );
}

function TabMenu({ at, zone, tabs, onClose, viewsOnly = false }: { at: MenuAt; zone: string; tabs: string[]; onClose: () => void; viewsOnly?: boolean }) {
  const hidden = useDock((s) => s.hidden).filter(isDockTab);
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: at.x, top: at.y });
  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);
  // im Fenster halten (auch im kleinen gelösten Fenster)
  useEffect(() => {
    const r = ref.current?.getBoundingClientRect();
    if (!r) return;
    setPos({ left: Math.max(4, Math.min(at.x, window.innerWidth - r.width - 4)), top: Math.max(4, Math.min(at.y, window.innerHeight - r.height - 4)) });
    ref.current?.querySelector<HTMLButtonElement>("button")?.focus({ preventScroll: true });
  }, [at.x, at.y]);
  const tab = at.tab;
  const float = isFloat(zone);
  const left = zone === "left" || zone === "left2";
  const item = (label: string, run: () => void, opts?: { checked?: boolean; hint?: string }) => (
    <div key={label} role="menuitem" className={`sg-mi${opts?.checked ? " is-checked" : ""}`} style={{ gridTemplateColumns: "16px 1fr" }} onClick={() => { onClose(); run(); }}>
      <span aria-hidden="true">{opts?.checked ? "✓" : ""}</span>
      <span>
        {label}
        {opts?.hint && <small>{opts.hint}</small>}
      </span>
    </div>
  );
  return (
    <div style={{ position: "fixed", inset: 0, zIndex: 45 }} onMouseDown={onClose} onContextMenu={(e) => { e.preventDefault(); onClose(); }}>
      <div ref={ref} className="sg-menu dk-menu" role="menu" aria-label={viewsOnly ? "Ansichten links" : tab ? `Reiter ${tabLabel(tab)}` : "Reiter"} style={{ position: "fixed", ...pos }} onMouseDown={(e) => e.stopPropagation()}>
        {left && <LeftViewList />}
        {!viewsOnly && <>
        {left && <div className="sg-msep" />}
        {tab && (
          <>
            <div className="sg-group"><span>{tabLabel(tab)}</span></div>
            {DOCK_ZONES.map((z) => item(MOVE_LABEL[z], () => moveTabTo(tab, z), { checked: zone === z }))}
            <div className="sg-msep" />
            {float ? item("Andocken", () => attachTab(tab)) : item("Als Fenster lösen", () => detachTabs([tab]))}
            {!left && item("Ausblenden", () => hideTabAction(tab))}
          </>
        )}
        {!float && tabs.length > 1 && item(`Alle ${tabs.length} Reiter lösen`, () => detachTabs(tabs))}
        {float && tabs.length > 1 && item("Fenster andocken", () => attachWindow(zone))}
        {!left && hidden.length > 0 && (
          <>
            <div className="sg-msep" />
            <div className="sg-group"><span>Ausgeblendet</span></div>
            {hidden.map((h) => item(`${tabLabel(h)} einblenden`, () => showTab(h)))}
          </>
        )}
        <div className="sg-msep" />
        {item("Layout zurücksetzen", () => resetLayout())}
        </>}
      </div>
    </div>
  );
}

// ------------------------------------------------------------------ Gruppe

// In the project column the group title doubles as the active tab. The handle remains draggable.
function leftTitle(id: string) {
  if (id === "blaetter") return "Projekt";
  if (id === "projekt") return "Projektstruktur";
  return tabLabel(id);
}

/** A drag can also generate a browser click on release. Only a click-sized gesture opens the menu. */
function ViewHeading({ id, tabs, zone, onMenu }: {
  id: string; tabs: string[]; zone: string; onMenu: (x: number, y: number) => void;
}) {
  const clicked = useRef(false);
  return (
    <div className="dk-heading" data-dk-tab={id}
      onPointerDown={e => {
        if (!e.currentTarget.contains(e.target as Node) || e.button !== 0) return;
        clicked.current = false;
        tabPointerDown(e, id, () => { clicked.current = true; });
      }}
      onClickCapture={e => {
        if (e.detail && !clicked.current && e.currentTarget.contains(e.target as Node)) e.stopPropagation();
      }}
      onContextMenu={e => {
        e.preventDefault();
        e.stopPropagation();
        if (e.currentTarget.contains(e.target as Node)) onMenu(e.clientX, e.clientY);
      }}
      onKeyDown={e => {
        if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
          e.preventDefault();
          const r = e.currentTarget.getBoundingClientRect();
          onMenu(r.left, r.bottom);
        }
      }}>
      <ChoicePicker compact label={zone === "left" ? "Projektansicht" : "Werkzeugansicht"} value={leftTitle(id)}
        items={tabs.map(tab => ({
          id: tab, label: tab === "blaetter" ? "Projekt · Blätter" : leftTitle(tab),
          selected: tab === id, pick: () => activateTab(zone, tab),
        }))}>
        <span>{leftTitle(id)}</span>
        {id !== "blaetter" && <TabCount id={id} />}
      </ChoicePicker>
    </div>
  );
}

function DockTab({ id, zone, active, onMenu }: { id: string; zone: string; active: boolean; onMenu: (x: number, y: number) => void }) {
  const left = zone === "left" || zone === "left2";
  const label = left ? leftTitle(id) : tabLabel(id);
  return (
    <div
      role="tab"
      aria-selected={active}
      tabIndex={active ? 0 : -1}
      data-dk-tab={id}
      className={`dk-tab${active ? " is-active" : ""}`}
      onPointerDown={(e) => tabPointerDown(e, id, () => activateTab(zone, id))}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          activateTab(zone, id);
        } else if (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10")) {
          e.preventDefault();
          const r = e.currentTarget.getBoundingClientRect();
          onMenu(r.left, r.bottom);
        }
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onMenu(e.clientX, e.clientY);
      }}
    >
      <span>{label}</span>
      {(!left || id !== "blaetter") && <TabCount id={id} />}
    </div>
  );
}

/** Reiterleiste und Inhalt eines Bereichs (`zone` = Bereich im Hauptfenster oder Name eines gelösten Fensters). */
export function DockGroup({ zone, tools, style }: { zone: string; tools?: React.ReactNode; style?: React.CSSProperties }) {
  const list = useDock((s) => s.zones[zone]);
  const act = useDock((s) => s.active[zone]);
  const tabs = list ?? [];
  const cur = act && tabs.includes(act) ? act : tabs[0] ?? null;
  const [menu, setMenu] = useState<MenuAt | null>(null);
  const left = zone === "left" || zone === "left2";
  const body = (id: string) => tabMeta(id)?.body ?? "scroll";
  // Reiter, die auch verdeckt bleiben (KI), und der gewählte
  const mounted = tabs.filter((t) => t === cur || KEEP_MOUNTED.has(t));
  return (
    <div className="dk-group" data-dk-group={zone} style={style}>
      <div
        className="dk-strip"
        data-dk-strip={zone}
        onContextMenu={(e) => {
          e.preventDefault();
          setMenu({ x: e.clientX, y: e.clientY, tab: null });
        }}
      >
        {left && cur ? (
          tabs.length > 1 ? (
            <ViewHeading id={cur} tabs={tabs} zone={zone} onMenu={(x, y) => setMenu({ x, y, tab: cur })} />
          ) : (
            <div className="dk-heading" role="tablist" aria-label={ZONE_NAME[zone]}>
              <DockTab id={cur} zone={zone} active onMenu={(x, y) => setMenu({ x, y, tab: cur })} />
            </div>
          )
        ) : (
        <HScroll className="dk-tabs-wrap" trackClassName="dk-tabs" role="tablist" label={isFloat(zone) ? "Reiter des Fensters" : ZONE_NAME[zone as DockZone]} cur={cur ? `[data-dk-tab="${CSS.escape(cur)}"]` : null} watch={tabs.join(",")}>
          {tabs.map((t) => (
            <DockTab key={t} id={t} zone={zone} active={t === cur} onMenu={(x, y) => setMenu({ x, y, tab: t })} />
          ))}
        </HScroll>
        )}
        <div className="dk-tools">
          {cur && !isFloat(zone) && (
            <button type="button" className="sg-btn sg-btn--icon" aria-label={`${tabLabel(cur)} lösen (eigenes Fenster)`} title="Als Fenster lösen" onClick={() => detachTabs([cur])}>
              <ArrowSquareOut size={15} />
            </button>
          )}
          {tools}
        </div>
      </div>
      {tabs.length === 0 && <Empty text="Keine Reiter" />}
      {mounted.map((t) => (
        <div key={t} className={`dk-body dk-body--${body(t)}`} role="tabpanel" aria-label={tabLabel(t)} style={t === cur ? undefined : { display: "none" }}>
          <TabBody id={t} />
        </div>
      ))}
      {menu && <TabMenu at={menu} zone={zone} tabs={tabs} onClose={() => setMenu(null)} />}
    </div>
  );
}

// ------------------------------------------------------------------ Griffe (Breite, Höhe, Teilung)

function startResize(e: React.PointerEvent<HTMLElement>, onMove: (dx: number, dy: number) => void) {
  if (e.button !== 0) return;
  e.preventDefault();
  const el = e.currentTarget;
  const x0 = e.clientX;
  const y0 = e.clientY;
  el.setPointerCapture(e.pointerId);
  el.classList.add("is-active");
  const move = (m: PointerEvent) => onMove(m.clientX - x0, m.clientY - y0);
  const up = () => {
    el.classList.remove("is-active");
    el.removeEventListener("pointermove", move);
    el.removeEventListener("pointerup", up);
    el.removeEventListener("pointercancel", up);
  };
  el.addEventListener("pointermove", move);
  el.addEventListener("pointerup", up);
  el.addEventListener("pointercancel", up);
}

const sideMax = () => Math.min(SIZE_LIMITS.sideMax, Math.round(window.innerWidth * 0.45));

function WidthHandle({ side }: { side: "left" | "right" }) {
  return (
    <div
      className="dk-resize-x"
      role="separator"
      aria-orientation="vertical"
      aria-label={side === "left" ? "Breite der linken Spalte" : "Breite der rechten Spalte"}
      onPointerDown={(e) => {
        const w0 = dock.get().size[side];
        startResize(e, (dx) => setDockSizes({ [side]: Math.max(SIZE_LIMITS.sideMin, Math.min(sideMax(), w0 + (side === "left" ? dx : -dx))) }));
      }}
    />
  );
}

function SplitHandle({ side }: { side: "left" | "right" }) {
  return (
    <div
      className="dk-split"
      role="separator"
      aria-orientation="horizontal"
      aria-label="Teilung der Spalte"
      onPointerDown={(e) => {
        const aside = e.currentTarget.parentElement!.getBoundingClientRect();
        startResize(e, (_dx, dy) => {
          const y = e.clientY + dy;
          setDockSizes({ [side === "left" ? "leftSplit" : "rightSplit"]: (y - aside.top) / aside.height });
        });
      }}
    />
  );
}

function HeightHandle() {
  return (
    <div
      className="dk-resize-y"
      role="separator"
      aria-orientation="horizontal"
      aria-label="Höhe des unteren Bereichs"
      onPointerDown={(e) => {
        const g = document.querySelector<HTMLElement>('[data-dk-group="bottom"]');
        const h0 = dock.get().size.bottom ?? g?.getBoundingClientRect().height ?? 160;
        const max = Math.min(SIZE_LIMITS.bottomMax, Math.round(window.innerHeight * 0.6));
        startResize(e, (_dx, dy) => setDockSizes({ bottom: Math.max(SIZE_LIMITS.bottomMin, Math.min(max, h0 - dy)) }));
      }}
    />
  );
}

// ------------------------------------------------------------------ Seitenspalten und unterer Bereich

/** Linke oder rechte Spalte: obere Gruppe (`left`/`right`) und untere (`left2`/`right2`). Eine Gruppe, die so hoch wie ihr
 *  Inhalt ist (Eigenschaften), bekommt höchstens die halbe Höhe; zwei andere teilen sich die Spalte nach dem gemerkten Anteil. */
export function DockSide({ side }: { side: "left" | "right" }) {
  const [viewMenu, setViewMenu] = useState<MenuAt | null>(null);
  const open = useUi((s) => (side === "left" ? s.leftOpen : s.rightOpen));
  const low = side === "left" ? "left2" : "right2";
  const hasTop = useDock((s) => (s.zones[side] ?? []).length > 0);
  const hasLow = useDock((s) => (s.zones[low] ?? []).length > 0);
  const topA = useDock((s) => activeTab(s, side));
  const lowA = useDock((s) => activeTab(s, low));
  const split = useDock((s) => (side === "left" ? s.size.leftSplit : s.size.rightSplit));
  const topAuto = !!topA && tabMeta(topA)?.body === "auto";
  const lowAuto = !!lowA && tabMeta(lowA)?.body === "auto";
  // Zwei Gruppen: Teilung immer verstellbar. Eine Gruppe, die so hoch wie ihr Inhalt ist (Eigenschaften), wächst bis zur
  // Teilungslinie und scrollt darüber; die andere füllt den Rest. So bleibt nichts abgeschnitten und kein Platz leer.
  const fill: React.CSSProperties = { flex: "1 1 0" };
  const pct = (f: number) => `${(f * 100).toFixed(2)}%`;
  let topStyle = fill;
  let lowStyle = fill;
  const splitter = hasTop && hasLow;
  if (splitter) {
    // Keep both left selectors at the same height when switching between short and long panels.
    if (side === "left") topStyle = { flex: `0 0 ${pct(split)}` };
    else if (topAuto) topStyle = { flex: "0 1 auto", maxHeight: pct(split) };
    else if (lowAuto) lowStyle = { flex: "0 1 auto", maxHeight: pct(1 - split) };
    else topStyle = { flex: `0 0 ${pct(split)}` };
  }
  const keys = side === "left" ? "Strg+B" : "Strg+Umschalt+B";
  const collapse = (
    <>
    {side === "left" && <button type="button" className="sg-btn sg-btn--icon" aria-label="Ansichten links auswählen" title="Ansichten links auswählen"
      aria-haspopup="menu" aria-expanded={!!viewMenu} onClick={e => {
        const r = e.currentTarget.getBoundingClientRect();
        setViewMenu({ x: r.left, y: r.bottom, tab: null });
      }}><DotsThree size={18} weight="bold" /></button>}
    <button type="button" className="sg-btn sg-btn--icon" aria-label={`${side === "left" ? "Linke" : "Rechte"} Spalte einklappen (${keys})`} title={`${side === "left" ? "Linke" : "Rechte"} Spalte einklappen (${keys})`} onClick={() => runCommand(side === "left" ? "view.left" : "view.right")}>
      {side === "left" ? <CaretLeft size={14} /> : <CaretRight size={14} />}
    </button>
    </>
  );
  return (
    <aside data-dk-side={side} aria-hidden={!open} className={`dk-side dk-side--${side}`} style={{ visibility: open ? "visible" : "hidden", borderWidth: open && (hasTop || hasLow) ? undefined : 0 }}>
      {hasTop && <DockGroup zone={side} tools={collapse} style={topStyle} />}
      {splitter && <SplitHandle side={side} />}
      {hasLow && <DockGroup zone={low} tools={hasTop ? undefined : collapse} style={lowStyle} />}
      {side === "left" && !hasTop && !hasLow && <div className="dk-tools">{collapse}</div>}
      {viewMenu && <TabMenu at={viewMenu} zone="left" tabs={[]} viewsOnly onClose={() => setViewMenu(null)} />}
      {open && (hasTop || hasLow) && <WidthHandle side={side} />}
    </aside>
  );
}

/** Unterer Bereich: Befehlszeile (immer) und darunter die Gruppe `bottom`. */
export function DockBottom() {
  const open = useUi((s) => s.bottomOpen);
  const has = useDock((s) => (s.zones.bottom ?? []).length > 0);
  const show = open && has;
  return (
    <section data-dk-side="bottom" className="dk-bottom">
      {show && <HeightHandle />}
      <CommandLine />
      {show && (
        <DockGroup
          zone="bottom"
          style={{ flex: "1 1 0" }}
          tools={
            <button type="button" className="sg-btn sg-btn--icon" aria-label="Unteren Bereich einklappen (Strg+Umschalt+J)" title="Unteren Bereich einklappen (Strg+Umschalt+J)" onClick={() => runCommand("view.bottom")}>
              <CaretDown size={14} />
            </button>
          }
        />
      )}
    </section>
  );
}

/** Knopf im gelösten Fenster: alle Reiter zurück ins Hauptfenster (wie Schliessen des Fensters). */
export function AttachButton({ label }: { label: string }) {
  return (
    <button type="button" className="sg-btn" title="Alle Reiter zurück ins Hauptfenster" onClick={() => attachWindow(label)}>
      <ArrowSquareIn size={15} />
      Andocken
    </button>
  );
}
