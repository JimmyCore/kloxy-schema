// Workspace choice next to the ribbon tabs.

import { CaretDown, Check } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import { command, runCommand } from "../../commands/registry";
import { useUi } from "../../state";
import { CmdIcon } from "../icons";
import { WORKSPACES } from "../ribbonLayout";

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
  const choose = (id: string) => {
    if (id !== "ws.auto" || !auto) runCommand(id);
    setOpen(false);
    ref.current?.querySelector("button")?.focus();
  };
  return (
    <div ref={ref} className="sg-workspace-picker" onKeyDown={(e) => {
      if (open && e.key === "Escape") {
        e.stopPropagation();
        setOpen(false);
        ref.current?.querySelector("button")?.focus();
      }
    }}>
      <button type="button" className="sg-ws" aria-label={`Arbeitsbereich: ${cur.label}${auto ? " (automatisch nach Blattart)" : ""}`} aria-haspopup="menu" aria-expanded={open} title={auto ? "Arbeitsbereich folgt der Blattart" : "Arbeitsbereich wechseln"} onClick={() => setOpen(!open)}>
        <CmdIcon id={cur.cmd} size={18} />
        {cur.label}
        <CaretDown size={12} weight="bold" aria-hidden="true" />
      </button>
      {open && (
        <div className="sg-menu" role="menu" aria-label="Arbeitsbereiche">
          <button type="button" role="menuitemradio" aria-checked={auto} className={`sg-mi${auto ? " is-checked" : ""}`} onClick={() => choose("ws.auto")}>
            {auto ? <Check size={16} /> : <span />}
            <span>Automatisch nach Blattart</span>
          </button>
          <div className="sg-msep" role="separator" />
          <div className="sg-workspace-options" role="group" aria-label="Arbeitsbereiche">
            {WORKSPACES.map((w) => (
              <button type="button" key={w.id} role="menuitemradio" aria-checked={!auto && w.id === ws} className={`sg-mi${!auto && w.id === ws ? " is-checked" : ""}`} onClick={() => choose(w.cmd)}>
                {!auto && w.id === ws ? <Check size={16} /> : <CmdIcon id={w.cmd} />}
                <span>{w.label}<small>{w.desc}</small></span>
                <span className="sg-key">{command(w.cmd).keys}</span>
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
