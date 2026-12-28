// Context menu of the parts bar.

import { ArrowLeft, ArrowRight, Check, Star, X } from "@phosphor-icons/react";
import { runCommand } from "../../commands/registry";
import { moveKey, removeKey, resetBar, showsStd, toggleStd, type BarKey } from "../../symbols/parts";
import { barMenuPosition, moveTargets } from "../ribbonLogic";
import { useRibbonMenu } from "./popup";

/** Right click on the bar: move or remove an entry, standard parts, reset. */
export function BarMenu({ ws, k, x, y, index, count, onClose }: { ws: string; k: BarKey | null; x: number; y: number; index: number; count: number; onClose: () => void }) {
  const menu = useRibbonMenu(onClose);
  const std = showsStd(ws);
  const mv = moveTargets(index, count);
  const item = (label: string, run: () => void, opts: { off?: boolean; checked?: boolean; icon?: React.ReactNode } = {}) => (
    <div
      role={opts.checked === undefined ? "menuitem" : "menuitemcheckbox"}
      aria-checked={opts.checked}
      aria-disabled={opts.off}
      className="sg-mi"
      style={{ cursor: opts.off ? "default" : "pointer", color: opts.off ? "var(--ink-disabled)" : undefined }}
      onClick={() => {
        if (opts.off) return;
        onClose();
        run();
      }}
    >
      {opts.checked ? <Check size={16} /> : opts.icon ?? <span />}
      <span>{label}</span>
      <span />
    </div>
  );
  return (
    <div className="sg-menu" role="menu" data-ribbon-menu {...menu} style={{ position: "fixed", ...barMenuPosition(x, y, window.innerWidth), width: "auto", minWidth: 220, zIndex: 40, fontSize: 13 }}>
      {k && (
        <>
          {item("Nach links", () => moveKey(ws, k, mv.left), { off: mv.leftOff, icon: <ArrowLeft size={16} /> })}
          {item("Nach rechts", () => moveKey(ws, k, mv.right), { off: mv.rightOff, icon: <ArrowRight size={16} /> })}
          {item("Aus der Leiste entfernen", () => removeKey(ws, k), { icon: <X size={16} /> })}
          <div role="separator" className="sg-msep" />
        </>
      )}
      {item("Symbol hinzufügen …", () => runCommand("tool.symbol"), { icon: <Star size={16} /> })}
      {item("Standard-Bauteile", () => toggleStd(ws), { checked: std })}
      {item("Leiste zurücksetzen", () => resetBar(ws))}
    </div>
  );
}
