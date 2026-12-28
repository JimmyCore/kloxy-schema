// Head of one task: list button, agent choice, title (double click renames) and "new task"; below it the link to the parent task.

import { SidebarSimple, Plus } from "@phosphor-icons/react";
import { useState } from "react";
import { core, type AiAgent, type AiSnapshot } from "../../ipc";
import { store } from "../../state";
import { syncAi } from "../sync";
import type { ChatSession } from "../ipc_chat";
import { AgentMenu } from "./AgentMenu";

export function ChatHeader({ agents, agent, session, onNew, onError }: { agents: AiAgent[] | undefined; agent: AiAgent | undefined; session: ChatSession | undefined; onNew: () => void; onError: (m: string) => void }) {
  const [renaming, setRenaming] = useState<string | null>(null);
  const renameTo = async (id: number) => {
    const t = renaming;
    setRenaming(null);
    if (t === null || !t.trim()) return;
    try {
      await core.aiTaskRename(id, t);
    } catch (e) {
      onError(String(e));
    }
    void syncAi();
  };
  return (
    <div className="ch-head">
      <button type="button" className="sg-btn ch-overview" aria-label="Chats und Agenten" title="Chats und Agenten (Strg+Umschalt+A)" onClick={() => store.set({ aiList: true })}>
        <SidebarSimple size={16} /> Chats
      </button>
      {agents && <AgentMenu agents={agents} cur={agent} onPick={(id) => { if (id !== agent?.id) store.set({ agent: id, aiTask: null }); }} />}
      {renaming !== null && session ? (
        <input
          className="sg-input ttl-in"
          value={renaming}
          autoFocus
          aria-label="Titel des Chats"
          onChange={(e) => setRenaming(e.target.value)}
          onBlur={() => void renameTo(session.id)}
          onKeyDown={(e) => {
            if (e.key === "Enter") e.currentTarget.blur();
            else if (e.key === "Escape") setRenaming(null);
          }}
        />
      ) : (
        <span className="ttl" title={session && session.msgs.length > 0 ? `${session.title}\nDoppelklick: umbenennen` : undefined} onDoubleClick={() => session && session.msgs.length > 0 && setRenaming(session.title)}>
          {session && session.msgs.length > 0 ? session.title : <span className="sg-muted">Neuer Chat</span>}
        </span>
      )}
      <button type="button" className="sg-btn sg-btn--icon" aria-label="Neuer Chat" title="Neuer Chat" disabled={!session || session.msgs.length === 0} onClick={onNew}>
        <Plus size={16} />
      </button>
    </div>
  );
}

/** Link from a subtask to the task that started it. */
export function ParentLink({ ai, session, onOpen }: { ai: AiSnapshot; session: ChatSession; onOpen: (id: number) => void }) {
  return (
    <button type="button" className="ch-parent" title="Zum Auftrag, der diesen Unterauftrag vergeben hat" onClick={() => onOpen(session.parent!)}>
      ↑ Unterauftrag von „{ai.tasks.find((t) => t.id === session.parent)?.title ?? ai.sessions.find((s) => s.id === session.parent)?.title ?? "Auftrag"}“
    </button>
  );
}
