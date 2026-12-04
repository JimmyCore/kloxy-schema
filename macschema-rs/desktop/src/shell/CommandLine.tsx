// Befehlszeile wie AutoCAD (Designsystem: CommandLine). Tippen schlägt Befehle aus dem Register vor,
// Enter führt aus, Enter auf leerer Zeile wiederholt den letzten Befehl, Esc leert.

import { useEffect, useRef, useState } from "react";
import { findCommands, runCommand } from "../commands/registry";
import { store, useUi } from "../state";
import { CmdIcon } from "./icons";

const focusRef: { el: HTMLInputElement | null } = { el: null };

/** Fokus in die Befehlszeile, optional mit einem ersten Zeichen (Tippen irgendwo startet einen Befehl). */
export function focusCommandLine(initial?: string) {
  const el = focusRef.el;
  if (!el) return;
  el.focus();
  if (initial) {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
    set?.call(el, initial);
    el.dispatchEvent(new Event("input", { bubbles: true }));
  }
}

export function CommandLine() {
  const message = useUi((s) => s.message);
  const last = useUi((s) => s.lastCommand);
  const [q, setQ] = useState("");
  const [sel, setSel] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    focusRef.el = input.current;
    return () => {
      focusRef.el = null;
    };
  }, []);
  const hits = findCommands(q);
  const run = (id: string) => {
    setQ("");
    setSel(0);
    runCommand(id);
    input.current?.blur();
  };
  const onKey = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      setSel(Math.min(hits.length - 1, sel + 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSel(Math.max(0, sel - 1));
    } else if (e.key === "Enter" || (e.key === " " && !q)) {
      e.preventDefault();
      if (hits[sel]) run(hits[sel].id);
      else if (!q && last) run(last);
      else if (q) store.set({ message: `Unbekannter Befehl „${q.toUpperCase()}“` });
    } else if (e.key === "Escape") {
      setQ("");
      store.set({ message: "*Abbruch*" });
      input.current?.blur();
    }
  };
  return (
    <div style={{ position: "relative" }}>
      {hits.length > 0 && (
        <div className="sg-cmd-list" role="listbox" style={{ position: "absolute", left: 12, bottom: 30, zIndex: 30 }}>
          {hits.map((c, i) => (
            <div key={c.id} role="option" aria-selected={i === sel} className={`sg-row${i === sel ? " is-selected is-focus" : ""}`} onMouseDown={(e) => { e.preventDefault(); run(c.id); }} title={c.stage ? `Kommt mit ${c.stage}` : c.desc}>
              <span className="key">{c.alias ?? ""}</span>
              <CmdIcon id={c.id} />
              <span className="label" style={c.stage ? { color: "var(--ink-muted)" } : undefined}>
                {c.cmd}, {c.label}
              </span>
              <span className="end">{c.stage ? c.stage.split(" ")[0] : c.keys ?? ""}</span>
            </div>
          ))}
        </div>
      )}
      <label className="sg-cmd" style={{ cursor: "text" }}>
        <span className="prompt">Befehl:</span>
        <input
          ref={input}
          value={q}
          onChange={(e) => { setQ(e.target.value); setSel(0); }}
          onKeyDown={onKey}
          spellCheck={false}
          aria-label="Befehlszeile"
          style={{ flex: "0 1 220px", minWidth: 60, background: "transparent", border: 0, outline: 0, color: "var(--ink)", font: "inherit", textTransform: "uppercase", padding: 0 }}
        />
        <span className="opt" style={{ color: "var(--ink-muted)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", flex: 1 }}>{message}</span>
      </label>
    </div>
  );
}
