// Workspace choice in the title bar (like the quick access bar of AutoCAD).

import { Check } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import { command, runCommand } from "../../commands/registry";
import { useUi } from "../../state";
import { CmdIcon } from "../icons";
import { WORKSPACES } from "../ribbonLayout";
import { Caret } from "./popup";

export function WorkspaceSwitcher() {
  const ws = useUi((s) => s.workspace);
  const auto = useUi((s) => s.autoWorkspace);
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);
  const cur = WORKSPACES.find((w) => w.id === ws)!;
  return (
    <div ref={ref} style={{ position: "relative", display: "flex" }}>
      <button type="button" className="sg-ws" aria-haspopup="menu" aria-expanded={open} title="Arbeitsbereich" onClick={() => setOpen(!open)}>
        <CmdIcon id={cur.cmd} />
        {cur.label}
        <Caret />
      </button>
      {open && (
        <div className="sg-menu" role="menu" style={{ position: "absolute", top: 28, left: 0, zIndex: 50 }}>
          {WORKSPACES.map((w) => (
            <div key={w.id} role="menuitemradio" aria-checked={w.id === ws} className={`sg-mi${w.id === ws ? " is-checked" : ""}`} onClick={() => { runCommand(w.cmd); setOpen(false); }}>
              {w.id === ws ? <Check size={16} /> : <CmdIcon id={w.cmd} />}
              <div>{w.label}</div>
              <span className="sg-key">{command(w.cmd).keys}</span>
            </div>
          ))}
          <div className="sg-msep" />
          <div role="menuitemcheckbox" aria-checked={auto} className="sg-mi" onClick={() => runCommand("ws.auto")}>
            {auto ? <Check size={16} /> : <span />}
            <div>Folgt der Blattart</div>
            <span />
          </div>
        </div>
      )}
    </div>
  );
}
