// AI column (design system: AiProposal). Always visible. Two views with a header of the same height: one task or the list
// of tasks. Agent choice at the top: it shows the agent's last task, "+" creates a new one, nothing is cleared
// automatically. Messages without avatars, the proposal as a card with an AI border, input at the bottom (Enter sends,
// Shift+Enter new line, Ctrl+L focuses). Input: attachments (paper clip, paste, drag), model/effort/internet for the
// session (menu at the model name), microphone (F8 or hold the button; a short click records until the next click).
// A status line of fixed height shows model and cost, recording or notes.
// This module holds the state of the panel and the actions on it; the parts are in `chat/`, the voice input is the
// hook `chat/useVoiceInput`.

import { useCallback, useEffect, useRef, useState } from "react";
import { syncAi } from "./sync";
import { stopSpeaking, useSpeaking } from "./speech";
import { VoiceDialog } from "./VoiceDialog";
import { VoiceStage } from "./VoiceStage";
import type { OrbMode } from "./voiceLevel";
import { TaskList } from "./TaskList";
import type { TalkState } from "./realtime";
import { PlanBar } from "./Cards";
import { ModeMenu, modesFor } from "./chat/ModeMenu";
import { SuggestList } from "./chat/suggestions";
import type { Suggestion } from "./chat/suggestionsLogic";
import { getSettings, onSettings } from "../commands/settings";
import { openSettings } from "../settings/openSettings";
import "./chat.css";
import { core, type AiAnswer, type AiMode, type AiTask } from "../ipc";
import { chat, voice, type ChatChoice, type ChatOptions, type ChatSession, type VoiceInfo } from "./ipc_chat";
import { showTab } from "../dock/actions";
import { isFloat } from "../dock/model";
import { store, useUi } from "../state";
import { ChatHeader, ParentLink } from "./chat/ChatHeader";
import { MessageList } from "./chat/MessageList";
import { OptionsMenu } from "./chat/OptionsMenu";
import { VoiceActions } from "./chat/VoiceActions";
import { ComposerInput, type SuggState } from "./chat/ComposerInput";
import { ComposerFooter } from "./chat/ComposerFooter";
import { FileChips, QueueChips } from "./chat/ComposerChips";
import { money, statusLine } from "./chat/status";
import { toggleTaskList } from "./chat/taskListToggle";
import { useAttachments } from "./chat/useAttachments";
import { useVoiceInput } from "./chat/useVoiceInput";

export { toggleTaskList };

const chatRef: { input: HTMLTextAreaElement | null } = { input: null };

/** Ctrl+L: focus the AI input wherever the "KI" tab is (collapsed, another tab in front, detached). */
export function focusChat() {
  const z = showTab("chat", { focus: true });
  // detached, the AI window focuses its input itself; otherwise after expanding and drawing
  if (z && !isFloat(z)) requestAnimationFrame(focusChatInput);
}

/** Focuses the AI input in this window. */
export function focusChatInput() {
  chatRef.input?.focus();
}

/** Text with which "Fortsetzen" lets an interrupted task go on. */
const RESUME = "Bitte mach dort weiter, wo du aufgehört hast.";

const TALK_MODE: Record<TalkState, OrbMode> = { connecting: "think", listen: "listen", hear: "listen", think: "think", speak: "speak" };
const TALK_WORD: Record<TalkState, string> = { connecting: "Verbindet", listen: "Hört zu", hear: "Hört zu", think: "Denkt nach", speak: "Spricht" };

export function ChatPanel() {
  const ai = useUi((s) => s.ai);
  const agentId = useUi((s) => s.agent);
  const taskId = useUi((s) => s.aiTask);
  const listOpen = useUi((s) => s.aiList);
  const [modeMenu, setModeMenu] = useState(false);
  const [sugg, setSugg] = useState<SuggState | null>(null);
  const [answerHint, setAnswerHint] = useState("");
  const [allowAuto, setAllowAuto] = useState(() => getSettings()?.tasks?.allow_auto ?? true);
  useEffect(() => onSettings(() => setAllowAuto(getSettings()?.tasks?.allow_auto ?? true)), []);
  // counted like the ribbon and the properties (units: a device with its texts is one object)
  const selCount = useUi((s) => (s.selection > 0 ? s.selectionUnits || s.selection : 0));
  const pages = useUi((s) => s.pages);
  const page = useUi((s) => s.page);
  const [text, setText] = useState("");
  const [err, setErr] = useState("");
  const [opts, setOpts] = useState<ChatOptions | null>(null);
  const [menu, setMenu] = useState(false);
  const [vinfo, setVinfo] = useState<VoiceInfo | null>(null);
  const [voiceDlg, setVoiceDlg] = useState(false);
  const [note, setNote] = useState("");
  // voice mode: the cloud instead of the history, answers are always spoken
  const [voiceView, setVoiceViewState] = useState(false);
  const voiceViewRef = useRef(false);
  const setVoiceView = (v: boolean) => {
    voiceViewRef.current = v;
    setVoiceViewState(v);
  };
  const speaking = useSpeaking();
  const list = useRef<HTMLDivElement>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  const composer = useRef<HTMLDivElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const sending = useRef(false);
  useEffect(() => {
    chatRef.input = area.current;
    return () => {
      chatRef.input = null;
    };
  }, []);
  const agent = ai?.agents.find((a) => a.id === agentId) ?? ai?.agents[0];
  const session: ChatSession | undefined = taskId === null ? undefined : ai?.sessions.find((s) => s.id === taskId);
  // Which task is shown: without a choice the agent's last one (creates one if there is none); a chosen one that
  // is not loaded yet is loaded; one from another schematic (after switching schematics) no longer counts.
  const inList = !!session && (session.msgs.length === 0 || !!ai?.tasks.some((t) => t.id === session.id));
  useEffect(() => {
    if (!ai || !agent) return;
    if (taskId === null || (session && !inList)) {
      void core.aiSession(agent.id).then((id) => {
        store.set({ aiTask: id });
        return syncAi();
      });
    } else if (!session) {
      void core
        .aiOpenTask(taskId)
        .then(() => syncAi())
        .catch((e) => {
          setErr(String(e));
          store.set({ aiTask: null });
        });
    }
  }, [!!ai, agent?.id, taskId, !!session, inList]);
  // scroll down when something new comes
  const live = session?.live.length ?? 0;
  useEffect(() => {
    const el = list.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [session?.msgs.length, live]);

  const working = session?.status === "arbeitet";
  const proposal = ai?.proposal && session && ai.proposal.session === session.id ? ai.proposal : null;
  const files = session?.files ?? [];

  // fetch the session options again (model, internet, attachments allowed?) when something essential changes
  const loadOpts = useCallback(() => {
    if (!session) return Promise.resolve();
    return chat.options(session.id).then(setOpts).catch(() => setOpts(null));
  }, [session?.id]);
  useEffect(() => {
    void loadOpts();
  }, [loadOpts, session?.effective, session?.changed, session?.status, session?.msgs.length]);
  const loadVoice = useCallback(() => voice.info().then(setVinfo).catch(() => setVinfo(null)), []);
  useEffect(() => {
    void loadVoice();
  }, [loadVoice]);

  // ------------------------------------------------------------ Sending

  const send = async (override?: string) => {
    const t = (override ?? text).trim();
    if ((!t && files.length === 0) || !session || sending.current) return;
    setAnswerHint("");
    if (t.startsWith("/") && !t.includes(" ") && (await slash(t))) {
      if (override === undefined) setText("");
      return;
    }
    // double Enter: until the core has taken the task, only the first counts
    sending.current = true;
    setErr("");
    stopSpeaking();
    const raw = override === undefined ? text : null;
    if (raw !== null) setText("");
    try {
      await core.aiSend(session.id, t, page);
    } catch (e) {
      setErr(String(e));
      // the long task stays (attachments sit in the session until it is taken and stay)
      if (raw !== null) setText((now) => (now.trim() ? now : raw));
    } finally {
      sending.current = false;
    }
    void syncAi();
  };
  /** "/" commands; `true` = done (not sent to the AI). */
  const slash = async (t: string): Promise<boolean> => {
    if (!session || !agent) return false;
    const cmd = t.toLowerCase();
    if (cmd === "/neu") return void (await newTask()), true;
    if (cmd === "/aufträge" || cmd === "/auftraege") return store.set({ aiList: true }), true;
    if (cmd === "/kosten") {
      setNote(`${money(session) || "Noch keine Kosten"}${session.limit > 0 ? `, Grenze ${session.limit.toFixed(2)} $` : ", keine Grenze"}`);
      return true;
    }
    const m = (["fragen", "planen", "freigabe", "automatisch"] as AiMode[]).find((x) => `/${x}` === cmd);
    if (m) return void (await setMode(m)), true;
    return false;
  };
  const setMode = async (m: AiMode) => {
    if (!session) return;
    setErr("");
    try {
      await core.aiSetMode(session.id, m);
    } catch (e) {
      setErr(String(e));
    }
    void syncAi();
  };
  const answer = async (a: AiAnswer) => {
    if (!session) return;
    setErr("");
    setAnswerHint("");
    try {
      await core.aiAnswer(session.id, a, page);
    } catch (e) {
      setErr(String(e));
    }
    void syncAi();
  };
  // the check gate blocked accepting: then "Trotzdem übernehmen" (the user decides)
  const [blocked, setBlocked] = useState<number | null>(null);
  const decide = async (accept: boolean, force = false) => {
    setErr("");
    try {
      store.set({ message: await core.aiDecide(accept, force) });
      setBlocked(null);
    } catch (e) {
      const m = String(e);
      setErr(m);
      // in voice mode the history is hidden: the message goes into the status line
      if (voiceViewRef.current) setNote(m);
      if (accept && m.includes("gesperrt")) setBlocked(ai?.proposal?.session ?? null);
    }
    void syncAi();
  };

  const modes: AiMode[] = modesFor(!!agent?.draw, allowAuto);
  /** a subtask: read its history, writing goes to the task that started it */
  const isChild = session?.parent != null;
  const openTask = (id: number) => {
    const t = ai?.tasks.find((x) => x.id === id);
    const agentOf = t?.agent ?? ai?.sessions.find((s) => s.id === id)?.agent;
    store.set({ aiTask: id, aiList: false, ...(agentOf != null ? { agent: agentOf } : {}) });
  };
  const pickSuggestion = (x: Suggestion) => {
    const el = area.current;
    const caret = el?.selectionStart ?? text.length;
    if (!sugg) return;
    const next = text.slice(0, sugg.from) + x.insert + text.slice(caret);
    setSugg(null);
    // a "/" command runs at once
    if (x.insert.startsWith("/")) {
      setText("");
      void slash(x.insert);
      return;
    }
    setText(next);
    requestAnimationFrame(() => {
      const p = sugg.from + x.insert.length;
      el?.setSelectionRange(p, p);
      el?.focus();
    });
  };

  /** "+": new task for the chosen agent; the previous one stays in the list. */
  const newTask = async () => {
    if (!agent) return;
    setErr("");
    try {
      const id = await core.aiNewTask(agent.id);
      store.set({ aiTask: id, aiList: false });
    } catch (e) {
      setErr(String(e));
    }
    void syncAi();
    area.current?.focus();
  };

  // ------------------------------------------------------------ Attachments

  const { dragging, canAttach, attachBlobs, pickFiles, detach } = useAttachments(session, opts, root, setErr);

  // ------------------------------------------------------------ Choice for the session

  const choose = async (p: Partial<ChatChoice>) => {
    if (!session || !opts) return;
    try {
      await chat.set(session.id, { ...opts.choice, ...p });
      setErr("");
    } catch (e) {
      setErr(String(e));
    }
    await loadOpts();
    void syncAi();
  };
  useEffect(() => {
    if (!menu && !modeMenu) return;
    const close = (e: MouseEvent) => {
      if (!composer.current?.contains(e.target as Node)) {
        setMenu(false);
        setModeMenu(false);
      }
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [menu, modeMenu]);

  // ------------------------------------------------------------ Voice

  const mic = useVoiceInput({ vinfo, session, agent, working, proposal, speaking, notes: ai?.voice_notes, note, setNote, voiceViewRef, setVoiceView, setVoiceDlg, setText, area, send, decide });
  const { phase, talkState, closeTalk } = mic;

  // ------------------------------------------------------------ Display

  const st = statusLine({ phase, secs: mic.secs, latched: mic.latched, conversation: !!vinfo?.config.conversation, note, dragging, speaking, session });
  const orbMode: OrbMode = talkState ? TALK_MODE[talkState] : phase === "recording" ? "listen" : phase === "recognizing" || working ? "think" : speaking ? "speak" : "idle";
  const orbWord = talkState ? TALK_WORD[talkState] : phase === "recognizing" ? "Versteht" : undefined;
  const builtin = !!opts?.builtin;
  const voiceOn = !!vinfo?.config.enabled;

  return (
    <div ref={root} style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
      {listOpen && ai && (
        <TaskList
          tasks={ai.tasks}
          agents={ai.agents}
          current={taskId}
          onOpen={(t: AiTask) => store.set({ aiTask: t.id, agent: t.agent, aiList: false })}
          onNew={() => void newTask()}
          onClose={() => store.set({ aiList: false })}
          onRename={(id, title) => core.aiTaskRename(id, title).catch((e) => setErr(String(e))).finally(() => void syncAi())}
          onPin={(id, pinned) => core.aiTaskPin(id, pinned).catch((e) => setErr(String(e))).finally(() => void syncAi())}
          onDelete={(id) =>
            core
              .aiTaskDelete(id)
              .then(() => {
                if (id === store.get().aiTask) store.set({ aiTask: null });
              })
              .catch((e) => setErr(String(e)))
              .finally(() => void syncAi())
          }
        />
      )}
      <div style={{ flex: 1, minHeight: 0, display: listOpen ? "none" : "flex", flexDirection: "column" }}>
      <ChatHeader agents={ai?.agents} agent={agent} session={session} onNew={() => void newTask()} onError={setErr} />

      {session?.parent != null && ai && <ParentLink ai={ai} session={session} onOpen={openTask} />}
      {session && session.plan.length > 0 && session.card?.kind !== "plan" && <PlanBar plan={session.plan} />}
      {voiceView && (
        <VoiceStage
          mode={orbMode}
          word={orbWord}
          heard={mic.heard}
          said={mic.saying}
          actions={<VoiceActions ai={ai} blocked={blocked} decide={decide} onOpenTask={(id) => { closeTalk(); setVoiceView(false); openTask(id); }} />}
          onOrb={mic.toggleTalk}
          onClose={() => { closeTalk(); stopSpeaking(); setVoiceView(false); }}
        />
      )}
      <MessageList
        listRef={list}
        hidden={voiceView}
        ai={ai}
        agent={agent}
        session={session}
        working={working}
        proposal={proposal}
        blocked={blocked}
        err={err}
        onError={setErr}
        onOpenTask={openTask}
        onAnswer={(a) => void answer(a)}
        onWrite={(hint) => {
          setAnswerHint(hint);
          area.current?.focus();
        }}
        decide={decide}
        onResume={() => void send(RESUME)}
      />

      <div className="ch-strip" aria-live="polite">
        <span className={`txt${st.now ? " is-now" : ""}`} title={st.text}>{st.text}</span>
        {st.meter && !voiceView && <span className="ch-meter" aria-hidden="true"><i style={{ width: `${Math.round(mic.level * 100)}%` }} /></span>}
      </div>

      <div ref={composer} className="sg-input-ki" style={{ flexDirection: "column", gap: 4, alignItems: "stretch", position: "relative", marginTop: 2 }}>
        {menu && opts && <OptionsMenu opts={opts} onChoice={(p) => void choose(p)} onVoice={() => setVoiceDlg(true)} onClose={() => setMenu(false)} />}
        {modeMenu && session && (
          <ModeMenu
            mode={session.mode}
            modes={modes}
            limit={session.limit}
            cost={session.cost}
            locked={working}
            onMode={(m) => {
              setModeMenu(false);
              void setMode(m);
            }}
            onLimit={(l) => void core.aiSetLimit(session.id, l).catch((e) => setErr(String(e))).finally(() => void syncAi())}
            onSettings={() => {
              setModeMenu(false);
              openSettings({ key: "tasks.cost_limit" });
            }}
          />
        )}
        {sugg && <SuggestList items={sugg.items} active={sugg.active} onPick={(x) => pickSuggestion(x)} />}
        <QueueChips
          selCount={selCount}
          queue={session?.queue ?? []}
          onBack={(i) =>
            void core.aiQueueRemove(session!.id, i).then((t) => {
              setText((old) => (old.trim() ? `${old.trimEnd()}\n${t}` : t));
              area.current?.focus();
              return syncAi();
            })
          }
          onDrop={(i) => void core.aiQueueRemove(session!.id, i).then(syncAi)}
        />
        <FileChips files={files} onDetach={detach} />
        <ComposerInput
          areaRef={area}
          text={text}
          onText={setText}
          session={session}
          problem={agent?.problem}
          isChild={isChild}
          answerHint={answerHint}
          working={working}
          pages={pages}
          sugg={sugg}
          setSugg={setSugg}
          pickSuggestion={pickSuggestion}
          onFocus={mic.inputFocused}
          canAttach={canAttach}
          attachBlobs={attachBlobs}
          onError={setErr}
          modes={modes}
          setMode={setMode}
          send={send}
        />
        <ComposerFooter
          agent={agent}
          session={session}
          opts={opts}
          builtin={builtin}
          working={working}
          speaking={speaking}
          canAttach={canAttach}
          canSend={(!!text.trim() || files.length > 0) && !agent?.problem}
          menu={menu}
          modeMenu={modeMenu}
          onPickFiles={() => void pickFiles()}
          onToggleMode={() => { setMenu(false); setModeMenu(!modeMenu); }}
          onToggleMenu={() => { setModeMenu(false); setMenu(!menu); }}
          onChoose={(p) => void choose(p)}
          onSend={() => void send()}
          mic={{
            recording: phase === "recording",
            latched: mic.latched,
            voiceOn,
            disabled: !!agent?.problem || phase === "recognizing",
            onDown: mic.micDown,
            onUp: mic.micUp,
            onCancel: mic.micCancel,
            onKeyDown: mic.micKey,
          }}
        />
      </div>
      </div>
      {voiceDlg && <VoiceDialog onClose={() => { setVoiceDlg(false); void loadVoice(); }} />}
    </div>
  );
}
