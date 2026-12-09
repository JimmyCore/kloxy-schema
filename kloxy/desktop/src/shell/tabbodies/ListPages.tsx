import { useState } from "react";
import { applyPages } from "../../commands/open";
import { core } from "../../ipc";
import { store, useUi } from "../../state";
import { autoScroll, dragSlot, dropLine, dropNumber } from "../panelsLogic";
import type { MenuAt } from "./PageMenu";
import { PageRow } from "./PageRow";
import { markDragged, scrollParent } from "./pageDrag";

/** All sheets by number. Dragging reorders: the sheet gets the first free number at the new place. */
export function ListPages({ onMenu }: { onMenu: (m: MenuAt) => void }) {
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
      markDragged();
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
