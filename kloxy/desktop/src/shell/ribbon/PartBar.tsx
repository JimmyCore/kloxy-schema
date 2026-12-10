// The parts bar of the ribbon: standard parts and favourites of the sheet kind, reorderable by dragging.

import { Star } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import { runCommand } from "../../commands/registry";
import { barKeys, dropIndexAt, loadFavs, loadSymbolNames, moveKey, overBar, partById, usePartsRev, type BarKey } from "../../symbols/parts";
import { barEntry, dragStarted, entryIndex, slotClass, type BarDrag } from "../ribbonLogic";
import { BarMenu } from "./BarMenu";
import { FavTile, PartTile } from "./PartTiles";

/**
 * Parts bar: standard parts and favourites of the sheet kind. Buttons can be dragged (reorder), a symbol dragged here from
 * the symbol explorer becomes a favourite, a right click opens the bar's menu.
 */
export function Parts({ set }: { set: string }) {
  usePartsRev();
  useEffect(() => {
    void loadSymbolNames();
    void loadFavs();
    const f = () => void loadFavs();
    window.addEventListener("focus", f);
    return () => window.removeEventListener("focus", f);
  }, []);
  const [ctx, setCtx] = useState<{ key: BarKey | null; x: number; y: number } | null>(null);
  const [drag, setDrag] = useState<BarDrag>(null);
  const suppress = useRef(false);
  const keys = barKeys(set);

  const down = (e: React.PointerEvent, key: BarKey) => {
    if (e.button !== 0) return;
    const [x0, y0] = [e.clientX, e.clientY];
    let on = false;
    const root = document.documentElement;
    const move = (m: PointerEvent) => {
      if (!on && dragStarted(x0, y0, m.clientX, m.clientY)) {
        on = true;
        root.classList.add("sg-bardrag");
      }
      if (on) setDrag({ key, at: dropIndexAt(m.clientX) });
    };
    const up = (u: PointerEvent) => {
      window.removeEventListener("pointermove", move, true);
      window.removeEventListener("pointerup", up, true);
      window.removeEventListener("pointercancel", up, true);
      if (!on) return;
      root.classList.remove("sg-bardrag");
      // the click after releasing places nothing
      suppress.current = true;
      window.setTimeout(() => (suppress.current = false), 0);
      if (u.type === "pointerup" && overBar(u.clientX, u.clientY)) moveKey(set, key, dropIndexAt(u.clientX));
      setDrag(null);
    };
    window.addEventListener("pointermove", move, true);
    window.addEventListener("pointerup", up, true);
    window.addEventListener("pointercancel", up, true);
  };

  return (
    <div
      className={`sg-rparts${keys.length ? "" : " is-empty"}`}
      data-partbar
      onClickCapture={(e) => {
        if (suppress.current) {
          e.stopPropagation();
          e.preventDefault();
        }
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        const k = (e.target as HTMLElement).closest<HTMLElement>("[data-barkey]")?.dataset.barkey ?? null;
        setCtx({ key: k, x: e.clientX, y: e.clientY });
      }}
    >
      {keys.map((k, i) => {
        const entry = barEntry(k);
        const p = entry.kind === "part" ? partById(set, entry.id) : undefined;
        const cls = slotClass(drag, k, i, keys.length);
        return (
          <div key={k} data-barkey={k} className={cls} onPointerDown={(e) => down(e, k)}>
            {p ? <PartTile p={p} /> : <FavTile id={entry.id} />}
          </div>
        );
      })}
      {!keys.length && (
        <button type="button" className="sg-rbig" title="Symbol hinzufügen: Stern im Symbol-Explorer oder Symbol hierher ziehen" onClick={() => runCommand("tool.symbol")}>
          <Star size={28} />
          <span>Leer</span>
        </button>
      )}
      {ctx && <BarMenu ws={set} k={ctx.key} x={ctx.x} y={ctx.y} index={entryIndex(keys, ctx.key)} count={keys.length} onClose={() => setCtx(null)} />}
    </div>
  );
}
