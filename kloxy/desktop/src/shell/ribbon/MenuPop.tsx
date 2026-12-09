// Drop-down menu under a button with command variants.

import { command, runCommand } from "../../commands/registry";
import { CmdIcon } from "../icons";
import { tip } from "../ribbonLogic";
import { popStyle, useDismiss } from "./popup";

/** Drop-down menu under a button; fixed position because the ribbon clips. */
export function MenuPop({ ids, at, onClose }: { ids: string[]; at: DOMRect; onClose: () => void }) {
  useDismiss(onClose);
  return (
    <div className="sg-menu" role="menu" data-ribbon-menu style={popStyle(at)}>
      {ids.map((id, k) => {
        if (id === "-") return <div key={k} role="separator" className="sg-msep" />;
        const c = command(id);
        const on = !c.stage && c.on?.();
        return (
          <div
            key={id}
            role="menuitem"
            className={`sg-mi${on ? " is-checked" : ""}`}
            style={{ cursor: "pointer", color: c.stage ? "var(--ink-disabled)" : undefined }}
            title={tip(c)}
            onClick={() => {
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
