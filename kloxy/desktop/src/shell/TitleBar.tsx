// Custom title bar for the main window.

import { getCurrentWindow } from "@tauri-apps/api/window";
import { MagnifyingGlass, Minus, Square, X } from "@phosphor-icons/react";
import { command, runCommand } from "../commands/registry";
import { showTab } from "../dock/actions";
import { store, useUi, view } from "../state";
import { needsYou } from "../ai/TaskList";
import { CmdIcon } from "./icons";
import { UserBadge } from "../users/UserBadge";

const win = () => {
  try {
    return getCurrentWindow();
  } catch {
    return null;
  }
};

export function TitleBar({ onSearch }: { onSearch: () => void }) {
  const docName = useUi((s) => s.docName);
  const dirty = useUi((s) => s.dirty);
  const canUndo = useUi((s) => s.canUndo);
  const canRedo = useUi((s) => s.canRedo);
  useUi((s) => s.ready);
  const page = useUi((s) => s.page);
  const title = useUi((s) => s.pages.find((p) => p.num === s.page)?.title ?? "");
  const waiting = useUi((s) => s.ai?.tasks.filter((t) => t.parent == null && needsYou(t)).length ?? 0);
  const qat = ["file.save", "edit.undo", "edit.redo", "file.print"];
  return (
    <div className="sg-titlebar" data-tauri-drag-region style={{ borderBottom: "1px solid var(--line)" }}>
      <button type="button" className="sg-mark" title="Öffnen" aria-label="kloxy.ai, Öffnen" onClick={() => runCommand("file.open")}>
        <svg viewBox="0 0 32 32" width="20" height="20" aria-hidden="true"><rect width="32" height="32" rx="3" fill="#08130f" /><rect x="7" y="7" width="18" height="18" fill="none" stroke="#1fb46a" strokeWidth="2.5" /><path d="M11.5 20.5 20.5 11.5" stroke="#eef4f0" strokeWidth="2.5" /></svg>
      </button>
      <div className="sg-qat">
        {qat.map((id) => {
          const c = command(id);
          const off = !!c.stage || (id === "file.save" && !dirty) || (id === "edit.undo" && !canUndo) || (id === "edit.redo" && !canRedo);
          return (
            <button type="button" key={id} disabled={off} aria-label={c.label} aria-disabled={off} title={`${c.label}${c.keys ? ` (${c.keys})` : ""}`} style={off ? { color: "var(--ink-disabled)" } : undefined} onClick={() => !off && runCommand(id)}>
              <CmdIcon id={id} />
            </button>
          );
        })}
      </div>
      <div className="sg-doc" data-tauri-drag-region title={docName ? `${docName}${page ? `  /  ${page} ${title}` : ""}` : undefined}>
        {docName ? (
          <>
            <b>{docName}{dirty ? " *" : ""}</b>
            {page ? `  /  ${page} ${title}` : ""}
          </>
        ) : (
          "Kein Schema geöffnet"
        )}
      </div>
      {waiting > 0 && (
        <button type="button"
          className="sg-waiting"
          title="Offene KI-Aufträge anzeigen"
          onClick={() => {
            // Focus a single waiting task, otherwise show the task list.
            const ai = store.get().ai;
            const w = ai?.tasks.filter((t) => t.parent == null && needsYou(t)) ?? [];
            showTab("chat");
            if (w.length === 1) {
              store.set({ aiTask: w[0].id, agent: w[0].agent, aiList: false });
              const p = ai?.proposal;
              if (p && p.session === w[0].id) void view.sheet?.focusProposal(p.page, p.new);
            } else store.set({ aiList: true });
          }}
        >
          KI · {waiting} offen
        </button>
      )}
      <button type="button" className="sg-cmdsearch" aria-label="Befehl suchen" aria-haspopup="dialog" aria-keyshortcuts="Control+k" onClick={onSearch}>
        <MagnifyingGlass size={16} aria-hidden="true" />
        <span style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis" }}>Befehl suchen</span>
        <span className="sg-key">Strg K</span>
      </button>
      <UserBadge />
      <div className="sg-win">
        <button type="button" aria-label="Minimieren" onClick={() => void win()?.minimize()}><Minus size={16} /></button>
        <button type="button" aria-label="Maximieren" onClick={() => void win()?.toggleMaximize()}><Square size={14} /></button>
        <button type="button" aria-label="Schliessen" className="close" onClick={() => { void win()?.close(); }}><X size={16} /></button>
      </div>
    </div>
  );
}
