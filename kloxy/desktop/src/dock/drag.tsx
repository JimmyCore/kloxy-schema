// Reiter ziehen: Zeiger am Reiter festhalten, Ziel bestimmen (Reiterleiste mit Einfügestelle, Gruppe, Rand eines
// zugeklappten Bereichs, ausserhalb des Fensters = eigenes Fenster) und beim Loslassen umsetzen. Die Markierung ist ein
// kantiger Rahmen und ein senkrechter Strich an der Einfügestelle, ohne Schatten und ohne Überblenden.

import { cursorPosition, getCurrentWindow } from "@tauri-apps/api/window";
import { useSyncExternalStore } from "react";
import { store } from "../state";
import { detachAtCursor, detachTabs, moveTabTo } from "./actions";
import { remote } from "./bridge";
import { isDockZone, sideHasTabs, tabLabel, ZONE_NAME, type Side } from "./model";
import { dock } from "./store";
import { IS_PANEL, WINDOW_LABEL } from "./win";
import { moveWindowToCursor, rectAtCursor } from "./windows";

interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}
export type Drop = { zone: string; index?: number; box?: Box; bar?: Box; hint: string } | { float: true; hint: string };

interface DragView {
  tab: string;
  x: number;
  y: number;
  drop: Drop | null;
}

let drag: DragView | null = null;
const listeners = new Set<() => void>();
function setDrag(d: DragView | null) {
  drag = d;
  for (const l of listeners) l();
}
const subscribeDrag = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};
const useDrag = () => useSyncExternalStore(subscribeDrag, () => drag);

const inside = (r: DOMRect | Box, x: number, y: number) => x >= r.left && x < r.left + r.width && y >= r.top && y < r.top + r.height;
const box = (r: DOMRect): Box => ({ left: r.left, top: r.top, width: r.width, height: r.height });
const zoneName = (z: string) => (isDockZone(z) ? ZONE_NAME[z] : "Dieses Fenster");

/** Breite eines Rands, auf dem ein zugeklappter oder leerer Bereich ein Ziel ist. */
const EDGE = 48;

/** Ziel unter der Stelle `x`,`y` (Fensterkoordinaten) für den gezogenen Reiter `tab`. */
export function resolveDrop(x: number, y: number, tab: string): Drop | null {
  if (x < 0 || y < 0 || x >= window.innerWidth || y >= window.innerHeight) return { float: true, hint: "Als eigenes Fenster lösen" };
  const s = dock.get();
  // 1. Reiterleiste: Einfügestelle zwischen zwei Reitern (auch in der zweiten Zeile)
  for (const strip of document.querySelectorAll<HTMLElement>("[data-dk-strip]")) {
    const r = strip.getBoundingClientRect();
    if (!inside(r, x, y)) continue;
    const zone = strip.dataset.dkStrip!;
    const full = s.zones[zone] ?? [];
    const els = [...strip.querySelectorAll<HTMLElement>("[data-dk-tab]")].filter((t) => t.dataset.dkTab !== tab);
    const row = els.filter((t) => {
      const b = t.getBoundingClientRect();
      return y >= b.top && y < b.bottom;
    });
    const before = row.find((t) => {
      const b = t.getBoundingClientRect();
      return x < b.left + b.width / 2;
    });
    const after = before ? undefined : row[row.length - 1] ?? els[els.length - 1];
    let index: number;
    let bx: number;
    let b: DOMRect;
    if (before) {
      index = full.indexOf(before.dataset.dkTab!);
      b = before.getBoundingClientRect();
      bx = b.left - 1;
    } else if (after) {
      index = full.indexOf(after.dataset.dkTab!) + 1;
      b = after.getBoundingClientRect();
      bx = b.right - 1;
    } else {
      index = full.length;
      b = r;
      bx = r.left + 6;
    }
    return { zone, index, bar: { left: bx, top: b.top + 4, width: 2, height: Math.max(12, Math.min(b.height, 30) - 8) }, hint: `${zoneName(zone)}: hier einreihen` };
  }
  // 2. Seitenspalte oder unterer Bereich: ans Ende einer Gruppe, in einer Spalte mit nur einer Gruppe oben oder unten eine neue
  for (const el of document.querySelectorAll<HTMLElement>("[data-dk-side]")) {
    const r = el.getBoundingClientRect();
    if (r.width < 8 || r.height < 8 || !inside(r, x, y)) continue;
    const side = el.dataset.dkSide as Side;
    if (side === "bottom") {
      const g = el.querySelector<HTMLElement>('[data-dk-group="bottom"]');
      if (!g) continue;
      const gr = g.getBoundingClientRect();
      if (!inside(gr, x, y)) continue;
      return { zone: "bottom", box: box(gr), hint: "Unten: ans Ende" };
    }
    const low = `${side}2`;
    const hasTop = (s.zones[side] ?? []).length > 0;
    const hasLow = (s.zones[low] ?? []).length > 0;
    if (hasTop && hasLow) {
      for (const g of el.querySelectorAll<HTMLElement>("[data-dk-group]")) {
        const gr = g.getBoundingClientRect();
        if (inside(gr, x, y)) return { zone: g.dataset.dkGroup!, box: box(gr), hint: `${zoneName(g.dataset.dkGroup!)}: ans Ende` };
      }
      continue;
    }
    const f = (y - r.top) / r.height;
    const part = (top: boolean): Box => ({ left: r.left, top: top ? r.top : r.top + r.height * 0.5, width: r.width, height: r.height * 0.5 });
    if (hasTop && f > 0.6) return { zone: low, box: part(false), hint: `${ZONE_NAME[low as "left2"]}: neue Gruppe` };
    if (hasLow && f < 0.4) return { zone: side, box: part(true), hint: `${ZONE_NAME[side as "left"]}: neue Gruppe` };
    const z = hasTop ? side : low;
    return { zone: z, box: box(r), hint: `${zoneName(z)}: ans Ende` };
  }
  // 3. Rand eines zugeklappten oder leeren Bereichs im Hauptfenster
  const wsEl = document.querySelector<HTMLElement>(".workspace");
  if (wsEl) {
    const r = wsEl.getBoundingClientRect();
    const ui = store.get();
    const sz = s.size;
    const cmd = 28;
    const leftOn = ui.leftOpen && sideHasTabs(s, "left");
    const rightOn = ui.rightOpen && sideHasTabs(s, "right");
    const bottomOn = ui.bottomOpen && sideHasTabs(s, "bottom");
    const rightW = rightOn ? sz.right : 0;
    if (inside(r, x, y)) {
      if (!leftOn && x < r.left + EDGE) return { zone: "left", box: { left: r.left, top: r.top, width: sz.left, height: r.height - cmd }, hint: "Linke Spalte" };
      if (!rightOn && x >= r.right - EDGE) return { zone: "right", box: { left: r.right - sz.right, top: r.top, width: sz.right, height: r.height }, hint: "Rechte Spalte" };
      if (!bottomOn && y >= r.bottom - cmd - EDGE && x < r.right - rightW) {
        const h = sz.bottom ?? 160;
        return { zone: "bottom", box: { left: r.left, top: r.bottom - cmd - h, width: r.width - rightW, height: h }, hint: "Unterer Bereich" };
      }
    }
  }
  return null;
}

function applyDrop(tab: string, d: Drop | null) {
  if (!d) return;
  if ("float" in d) {
    if (IS_PANEL) void remote?.call("dock", "drop", tab, WINDOW_LABEL).catch(() => undefined);
    else void detachAtCursor(tab);
    return;
  }
  moveTabTo(tab, d.zone, d.index);
}

/** Reiter: Zeiger gedrückt. Unter 5 px Weg ist es ein Klick (`onClick`), sonst beginnt das Ziehen. */
export function tabPointerDown(e: React.PointerEvent<HTMLElement>, tab: string, onClick: () => void) {
  if (e.button !== 0) return;
  const el = e.currentTarget;
  const pid = e.pointerId;
  const x0 = e.clientX;
  const y0 = e.clientY;
  let dragging = false;
  const cleanup = () => {
    window.removeEventListener("pointermove", move, true);
    window.removeEventListener("pointerup", up, true);
    window.removeEventListener("pointercancel", up, true);
    window.removeEventListener("keydown", key, true);
    document.body.classList.remove("dk-dragging");
    try {
      el.releasePointerCapture(pid);
    } catch {
      /* schon frei */
    }
  };
  const move = (m: PointerEvent) => {
    if (!dragging) {
      if (Math.hypot(m.clientX - x0, m.clientY - y0) < 5) return;
      dragging = true;
      document.body.classList.add("dk-dragging");
      try {
        // ausserhalb des Fensters weiter melden (Lösen durch Herausziehen)
        el.setPointerCapture(pid);
      } catch {
        /* ohne Fang: Ziehen endet am Fensterrand */
      }
    }
    setDrag({ tab, x: m.clientX, y: m.clientY, drop: resolveDrop(m.clientX, m.clientY, tab) });
  };
  const up = (u: PointerEvent) => {
    cleanup();
    if (!dragging) {
      if (u.type === "pointerup") onClick();
      return;
    }
    const d = resolveDrop(u.clientX, u.clientY, tab);
    setDrag(null);
    if (u.type === "pointerup") applyDrop(tab, d);
  };
  const key = (k: KeyboardEvent) => {
    if (k.key !== "Escape") return;
    k.preventDefault();
    k.stopPropagation();
    cleanup();
    setDrag(null);
  };
  window.addEventListener("pointermove", move, true);
  window.addEventListener("pointerup", up, true);
  window.addEventListener("pointercancel", up, true);
  window.addEventListener("keydown", key, true);
}

/** Im Hauptfenster: ein Reiter wurde aus einem gelösten Fenster gezogen und an der Mausstelle losgelassen. Liegt die Stelle
 *  im Hauptfenster, gilt dasselbe Ziel wie beim Ziehen im Hauptfenster; sonst ein neues Fenster (oder das alte wandert). */
export async function dropFromPanel(tab: string, from: string) {
  const w = getCurrentWindow();
  try {
    const [p, pos, size, sf] = await Promise.all([cursorPosition(), w.innerPosition(), w.innerSize(), w.scaleFactor()]);
    const x = (p.x - pos.x) / sf;
    const y = (p.y - pos.y) / sf;
    if (x >= 0 && y >= 0 && x < size.width / sf && y < size.height / sf) {
      const d = resolveDrop(x, y, tab);
      if (d && !("float" in d)) return moveTabTo(tab, d.zone, d.index);
      if (d === null) {
        store.set({ message: `${tabLabel(tab)}: hier nicht ablegen. Auf eine Reiterleiste, eine Spalte oder den unteren Bereich ziehen.` });
        return;
      }
    }
  } catch {
    // ohne Fensterangaben: wie ausserhalb
  }
  if ((dock.get().zones[from] ?? []).length > 1) detachTabs([tab], await rectAtCursor(tab));
  else await moveWindowToCursor(from);
}

/** Markierung und Begleiter am Zeiger, solange ein Reiter gezogen wird. */
export function DockDragLayer() {
  const d = useDrag();
  if (!d) return null;
  const t = d.drop;
  const b = t && !("float" in t) ? t.box : undefined;
  const bar = t && !("float" in t) ? t.bar : undefined;
  const gx = Math.min(d.x + 14, window.innerWidth - 220);
  const gy = Math.min(d.y + 16, window.innerHeight - 52);
  return (
    <>
      {b && <div className="dk-drop" style={{ left: b.left, top: b.top, width: b.width, height: b.height }} />}
      {bar && <div className="dk-bar" style={{ left: bar.left, top: bar.top, height: bar.height }} />}
      <div className="dk-ghost" style={{ left: Math.max(4, gx), top: Math.max(4, gy) }}>
        <span>{tabLabel(d.tab)}</span>
        <small>{t ? t.hint : "Hier nicht ablegen (Esc bricht ab)"}</small>
      </div>
    </>
  );
}
