// Agent choice at the top of the chat: shows the current agent, the menu lists all.

import { CaretDown, Check } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import type { AiAgent } from "../../ipc";

export function AgentMenu({ agents, cur, onPick }: { agents: AiAgent[]; cur: AiAgent | undefined; onPick: (id: number) => void }) {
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
  return (
    <div ref={ref} style={{ position: "relative", display: "flex", alignItems: "center", height: "100%" }}>
      <button type="button" className="sg-btn" aria-haspopup="menu" aria-expanded={open} style={{ fontWeight: 600 }} onClick={() => setOpen(!open)}>
        {cur?.name ?? "Agent"}
        <CaretDown size={8} weight="bold" aria-hidden="true" />
      </button>
      {open && (
        <div className="sg-menu" role="menu" style={{ position: "absolute", top: 30, left: 0, zIndex: 20, width: 296 }}>
          {agents.map((a) => (
            <div key={a.id} role="menuitemradio" aria-checked={a.id === cur?.id} className={`sg-mi${a.id === cur?.id ? " is-checked" : ""}`} onClick={() => { onPick(a.id); setOpen(false); }}>
              {a.id === cur?.id ? <Check size={16} /> : <span />}
              <div>
                {a.name}
                <small>{a.problem ? "nicht bereit" : a.desc}</small>
              </div>
              <span />
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
