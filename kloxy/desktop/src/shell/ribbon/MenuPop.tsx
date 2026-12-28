// Drop-down menu under a button with command variants.

import { command, runCommand } from "../../commands/registry";
import { CmdIcon } from "../icons";
import { tip } from "../ribbonLogic";
import { popStyle, useRibbonMenu } from "./popup";

/** Drop-down menu under a button; fixed position because the ribbon clips. */
export function MenuPop({ ids, at, onClose }: { ids: string[]; at: DOMRect; onClose: () => void }) {
  const menu = useRibbonMenu(onClose);
  return (
    <div className="sg-menu" role="menu" data-ribbon-menu {...menu} style={popStyle(at)}>
      {ids.map((id, k) => {
        if (id === "-") return <div key={k} role="separator" className="sg-msep" />;
        const c = command(id);
        const on = !c.stage && c.on?.();
        return (
          <div
            key={id}
            role="menuitem"
            aria-disabled={!!c.stage}
            className={`sg-mi${on ? " is-checked" : ""}`}
            style={{ cursor: c.stage ? "default" : "pointer", color: c.stage ? "var(--ink-disabled)" : undefined }}
            title={tip(c)}
            onClick={() => {
              if (c.stage) return;
              onClose();
              runCommand(id);
            }}
          >
            <CmdIcon id={id} />
            <span>{c.label}</span>
            <span className="sg-muted">{c.keys ?? ""}</span>
          </div>
        );
      })}
    </div>
  );
}
