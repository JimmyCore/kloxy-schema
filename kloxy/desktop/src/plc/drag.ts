// Ziehen mit dem Zeiger (kein HTML5-Drag: in der WebView unter Windows fängt Tauri das ab). Quelle: Modul aus dem
// SPS-Katalog oder Datenpunkt aus der Liste. Ziel: Elemente mit `data-plc-drop`. Beim Ziehen zeigt das Ziel, ob es
// passt (`is-drop`) oder nicht (`is-nodrop`); was nicht passt, wird gar nicht erst ausgeführt.

import type { IoClass } from "../ipc_plc";
import { serves } from "./store";

export type Payload = { kind: "module"; typ: string; label: string } | { kind: "dp"; dp: string; cls: IoClass; label: string };

/** Ob ein Ziel die Nutzlast nimmt. Ziele: `slot` (Modul), `station` (Modul in den ersten freien Steckplatz), `channel` (Datenpunkt). */
function accepts(el: HTMLElement, p: Payload): boolean {
  const t = el.dataset.plcDrop;
  if (p.kind === "module") return (t === "slot" && el.dataset.free === "1") || t === "station";
  if (p.kind === "dp") return t === "channel" && serves(el.dataset.kind ?? "", p.cls);
  return false;
}

let ghost: HTMLDivElement | null = null;
let marked: HTMLElement | null = null;

function mark(el: HTMLElement | null, ok: boolean) {
  if (marked && marked !== el) marked.classList.remove("is-drop", "is-nodrop");
  marked = el;
  if (el) {
    el.classList.toggle("is-drop", ok);
    el.classList.toggle("is-nodrop", !ok);
  }
}

function targetAt(x: number, y: number): HTMLElement | null {
  const hit = document.elementFromPoint(x, y);
  return (hit?.closest("[data-plc-drop]") as HTMLElement | null) ?? null;
}

/**
 * Am `pointerdown` einer Quelle aufrufen. Erst ab 4 px Bewegung wird gezogen (ein Klick bleibt ein Klick).
 * `onDrop` bekommt das Ziel, wenn es passt.
 */
export function startDrag(e: React.PointerEvent, p: Payload, onDrop: (target: HTMLElement, p: Payload) => void) {
  if (e.button !== 0) return;
  const x0 = e.clientX;
  const y0 = e.clientY;
  let active = false;
  const move = (ev: PointerEvent) => {
    if (!active) {
      if (Math.abs(ev.clientX - x0) + Math.abs(ev.clientY - y0) < 4) return;
      active = true;
      ghost = document.createElement("div");
      ghost.className = "plc-ghost";
      ghost.textContent = p.label;
      document.body.appendChild(ghost);
      document.body.classList.add("plc-dragging");
    }
    if (ghost) {
      ghost.style.left = `${ev.clientX + 12}px`;
      ghost.style.top = `${ev.clientY + 8}px`;
    }
    const t = targetAt(ev.clientX, ev.clientY);
    mark(t, t ? accepts(t, p) : false);
  };
  const end = (ev: PointerEvent) => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", end);
    window.removeEventListener("pointercancel", cancel);
    const t = active ? targetAt(ev.clientX, ev.clientY) : null;
    cleanup();
    if (t && accepts(t, p)) onDrop(t, p);
  };
  const cancel = () => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", end);
    window.removeEventListener("pointercancel", cancel);
    cleanup();
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", end);
  window.addEventListener("pointercancel", cancel);
}

function cleanup() {
  ghost?.remove();
  ghost = null;
  mark(null, false);
  document.body.classList.remove("plc-dragging");
}
