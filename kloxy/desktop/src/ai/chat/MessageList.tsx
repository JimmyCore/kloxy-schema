// The history of a task: messages, the running answer, subtasks, the open card, the proposal and the resume button.

import { Paperclip } from "@phosphor-icons/react";
import type { RefObject } from "react";
import type { AiAgent, AiAnswer, AiProposal, AiSnapshot } from "../../ipc";
import { store } from "../../state";
import { CardView, StepItems, SubTaskRows } from "../Cards";
import { Rich } from "../markdown";
import { chat, type ChatSession } from "../ipc_chat";
import { ProposalCard } from "./ProposalCard";

export interface MessageListProps {
  listRef: RefObject<HTMLDivElement | null>;
  /** voice mode shows the cloud instead of the history */
  hidden: boolean;
  ai: AiSnapshot | null;
  agent: AiAgent | undefined;
  session: ChatSession | undefined;
  working: boolean;
  proposal: AiProposal | null;
  /** session whose proposal the check gate blocked */
  blocked: number | null;
  err: string;
  onError: (m: string) => void;
  onOpenTask: (id: number) => void;
  onAnswer: (a: AiAnswer) => void;
  /** a card asks to write the answer in the input field */
  onWrite: (hint: string) => void;
  decide: (accept: boolean, force?: boolean) => Promise<void>;
  onResume: () => void;
}

export function MessageList({ listRef, hidden, ai, agent, session, working, proposal, blocked, err, onError, onOpenTask, onAnswer, onWrite, decide, onResume }: MessageListProps) {
  return (
    <div ref={listRef} style={{ flex: 1, minHeight: 0, overflowY: "auto", display: hidden ? "none" : undefined }}>
      {agent?.problem && (
        <div className="sg-muted" style={{ padding: 12, lineHeight: "18px", display: "grid", gap: 8, justifyItems: "start" }}>
          {agent.problem}
          <button type="button" className="sg-btn sg-btn--primary" onClick={() => store.set({ dialog: "access" })}>KI-Zugang einrichten …</button>
        </div>
      )}
      {session && session.msgs.length === 0 && !agent?.problem && (
        <div className="sg-muted" style={{ padding: 12, lineHeight: "18px" }}>
          {agent?.desc}
        </div>
      )}
      {session?.msgs.map((m, i) => (
        <div key={i} className={`sg-msg${m.who === "du" ? " is-me" : ""}`} style={m.who === "system" ? { color: "var(--ink-muted)", fontSize: 11, lineHeight: "15px" } : undefined}>
          {m.who !== "system" && <span className="who">{m.who === "du" ? "Du" : agent?.name}</span>}
          <span style={{ whiteSpace: "pre-wrap", userSelect: "text" }}>{m.who === "agent" ? <Rich text={m.text} /> : m.text}</span>
          {m.files && m.files.length > 0 && (
            <div className="ch-files">
              {m.files.map((f, k) => (
                <span key={k} className="ch-chip is-sent"><Paperclip size={11} aria-hidden="true" />{f}</span>
              ))}
            </div>
          )}
          {m.items.length > 0 && <StepItems items={m.items} />}
          {m.sources && m.sources.length > 0 && (
            <div className="ch-src">
              <span className="head">Quellen</span>
              {m.sources.map((s, k) => (
                <button key={k} type="button" title={s.url} onClick={() => void chat.openUrl(s.url).catch((e) => onError(String(e)))}>
                  <span className="n">{k + 1} </span>{s.title}
                </button>
              ))}
            </div>
          )}
        </div>
      ))}
      {working && (
        <div className="sg-msg">
          <span className="who">{agent?.name}</span>
          <span style={{ whiteSpace: "pre-wrap", color: session?.live ? "var(--ink)" : "var(--ink-muted)" }}>{session?.live ? <Rich text={session.live} /> : "arbeitet …"}</span>
        </div>
      )}
      {session && ai && <SubTaskRows tasks={ai.tasks.filter((t) => t.parent === session.id)} agentName={(id) => ai.agents.find((a) => a.id === id)?.name ?? "Agent"} onOpen={(t) => onOpenTask(t.id)} />}
      {session?.card && <CardView card={session.card} plan={session.plan} busy={working} onAnswer={onAnswer} onWrite={onWrite} />}
      {proposal && <ProposalCard proposal={proposal} blocked={blocked} working={working} decide={decide} />}
      {session?.status === "unterbrochen" && !working && (
        <div className="ch-resume">
          <button type="button" className="sg-btn sg-btn--primary" disabled={!!agent?.problem} onClick={onResume}>Fortsetzen</button>
        </div>
      )}
      {err && <div className="sg-msg" style={{ color: "var(--danger)", whiteSpace: "pre-wrap" }}>{err}</div>}
    </div>
  );
}
