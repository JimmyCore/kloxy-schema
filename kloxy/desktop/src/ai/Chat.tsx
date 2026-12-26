import { PlanningCard } from "./chat/PlanningCard";
import { PointExamples } from "./chat/PointExamples";
import { DraftReview } from "./chat/DraftReview";
// The history shares the chat dock on wide screens and replaces the thread on narrow ones.
import { emptyFilter } from "./chat/sessionList";
import { Circuitry } from "@phosphor-icons/react";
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
import "./agents.css";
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
  store.set({ aiList: false });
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
  const editingAgents = useUi(s => s.panel === "ai.agents");
  const [sugg, setSugg] = useState<SuggState | null>(null);
  const [answerHint, setAnswerHint] = useState("");
  const [allowAuto, setAllowAuto] = useState(() => getSettings()?.tasks?.allow_auto ?? true);
  useEffect(() => onSettings(() => setAllowAuto(getSettings()?.tasks?.allow_auto ?? true)), []);
  // counted like the ribbon and the properties (units: a device with its texts is one object)
  const selCount = useUi((s) => (s.selection > 0 ? s.selectionUnits || s.selection : 0));
  const pages = useUi((s) => s.pages);
  const page = useUi((s) => s.page);
  const project = useUi(s => s.docPath);
  const [filter, setFilter] = useState(emptyFilter);
  const [drafts, setDrafts] = useState<Record<number, string>>({});
  const text = taskId == null ? "" : drafts[taskId] ?? "";
  const setText = useCallback((next: string | ((old: string) => string)) => {
    if (taskId == null) return;
    setDrafts(previous => {
      const value = typeof next === "string" ? next : next(previous[taskId] ?? "");
      const copy = { ...previous };
      if (value) copy[taskId] = value;
      else delete copy[taskId];
      return copy;
    });
  }, [taskId]);
  useEffect(() => {
    setFilter(emptyFilter);
    setDrafts({});
  }, [project]);
  useEffect(() => { setSugg(null); setAnswerHint(""); }, [taskId]);
  const [err, setErr] = useState("");
  const [opts, setOpts] = useState<ChatOptions | null>(null);
  const optsRequest = useRef(0);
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
      let active = true;
      void core.aiSession(agent.id).then((id) => {
        if (!active) return;
        store.set({ aiTask: id });
        return syncAi();
      }).catch(e => { if (active) setErr(String(e)); });
      return () => { active = false; };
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
  }, [session?.msgs.length, live, taskId]);

  const working = session?.status === "arbeitet";
  const proposal = ai?.proposal && session && ai.proposal.session === session.id ? ai.proposal : null;
  const files = session?.files ?? [];

  // fetch the session options again (model, internet, attachments allowed?) when something essential changes
  const loadOpts = useCallback(() => {
    if (!session || session.id !== store.get().aiTask) return Promise.resolve();
    const version = ++optsRequest.current;
    return chat.options(session.id).then(next => {
      if (version === optsRequest.current && session.id === store.get().aiTask) setOpts(next);
    }).catch(() => { if (version === optsRequest.current) setOpts(null); });
  }, [session?.id]);
  useEffect(() => {
    setOpts(null);
  }, [taskId]);
  useEffect(() => {
    void loadOpts();
  }, [loadOpts, editingAgents, agent?.model, session?.effective, session?.changed, session?.status, session?.msgs.length]);
  const loadVoice = useCallback(() => voice.info().then(setVinfo).catch(() => setVinfo(null)), []);
  useEffect(() => {
    void loadVoice();
  }, [loadVoice]);

  // ------------------------------------------------------------ Sending

  const send = async (override?: string) => {
    const t = (override ?? text).trim();
    if ((!t && files.length === 0) || !session || sending.current) return;
    if (agent?.problem) {
      store.set({ dialog: "access" });
      return;
    }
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
  const [blocked, setBlocked] = useState<string | null>(null);
  const decide = async (accept: boolean, force = false) => {
    setErr("");
    const revision = ai?.proposal?.revision;
    if (!revision) return;
    try {
      store.set({ message: await core.aiDecide(revision, accept, force) });
      setBlocked(null);
    } catch (e) {
      const m = String(e);
      setErr(m);
      // in voice mode the history is hidden: the message goes into the status line
      if (voiceViewRef.current) setNote(m);
      if (accept && m.includes("gesperrt")) setBlocked(revision);
    }
    void syncAi();
  };

  const modes: AiMode[] = modesFor(!!agent?.draw, allowAuto);
  /** a subtask: read its history, writing goes to the task that started it */
  const isChild = session?.parent != null;
  const openTask = (id: number) => {
    const t = ai?.tasks.find((x) => x.id === id);
    const agentOf = t?.agent ?? ai?.sessions.find((s) => s.id === id)?.agent;
    store.set({ aiTask: id, aiList: keepHistory(), ...(agentOf != null ? { agent: agentOf } : {}) });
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
  const keepHistory = () => store.get().aiList && !!root.current?.querySelector<HTMLElement>(".ch-thread")?.offsetWidth;
  const newTask = async (target = agent?.id) => {
    if (target == null) return;
    setErr("");
    try {
      const id = await core.aiNewTask(target);
      store.set({ agent: target, aiTask: id, aiList: keepHistory() });
    } catch (e) {
      setErr(String(e));
    }
    void syncAi();
    requestAnimationFrame(() => area.current?.focus());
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

  // ------------------------------------------------------------ Voice

  const mic = useVoiceInput({ vinfo, session, agent, working, proposal, speaking, notes: ai?.voice_notes, note, setNote, voiceViewRef, setVoiceView, setVoiceDlg, setText, area, send, decide });
  const { phase, talkState, closeTalk } = mic;

  // ------------------------------------------------------------ Display

  const st = statusLine({ phase, secs: mic.secs, latched: mic.latched, conversation: !!vinfo?.config.conversation, note, dragging, speaking, session });
  const orbMode: OrbMode = talkState ? TALK_MODE[talkState] : phase === "recording" ? "listen" : phase === "recognizing" || working ? "think" : speaking ? "speak" : "idle";
  const orbWord = talkState ? TALK_WORD[talkState] : phase === "recognizing" ? "Versteht" : undefined;
  const builtin = !!opts?.builtin;
  const voiceOn = !!vinfo?.config.enabled;
  const name = useUi((s) => s.user?.name.trim().split(/\s+/)[0]);
  const greet = name && name.length <= 15 && !/[@.]/.test(name) ? `, ${name}` : "";
  const welcome = !!session && !session.msgs.length && !isChild && !session.card && !session.plan.length && !proposal && !working && !voiceView && !err;
  const sheet = pages.find(p => p.num === page);
  const subject = sheet ? [page ? "Blatt " + page : "Aktuelles Blatt", sheet.title].filter(Boolean).join(" · ") : "";
  const recent = welcome && ai?.tasks.find(t => t.parent == null && t.id !== session?.id && t.agent === agent?.id);
  const example = (value: string) => {
    setSugg(null);
    setText(value);
    area.current?.focus();
  };

  return (
    <div ref={root} className="ch-panel">
      {listOpen && ai && (
        <TaskList
          tasks={ai.tasks}
          error={err}
          selectedAgent={agent?.id}
          filter={filter}
          onFilter={setFilter}
          agents={ai.agents}
          current={taskId}
          onOpen={(t: AiTask) => { setErr(""); openTask(t.id); }}
          onNew={id => void newTask(id)}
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
      <div className={`ch-thread${welcome ? " is-new" : ""}`}>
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
        hidden={voiceView || welcome}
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

      <div className="ch-compose">
        {welcome && (
          <h2 className="ch-greeting">
            <Circuitry size={24} aria-hidden />
            <span>Was planen wir{greet}?</span>
          </h2>
        )}
        <div className="ch-strip" aria-live="polite" hidden={!st.text}>
          <span className={`txt${st.now ? " is-now" : ""}`} title={st.text}>{st.text}</span>
          {st.meter && !voiceView && <span className="ch-meter" aria-hidden="true"><i style={{ width: `${Math.round(mic.level * 100)}%` }} /></span>}
        </div>

        <PlanningCard decision={session?.planning} onDraft={!working && !text ? setText : undefined} />
        {session?.overridden && <p role="status">Mit offenen Befunden übernommen · keine geprüfte Freigabe</p>}
        {agent?.draw && !isChild && session && <DraftReview key={session.id} session={session.id} disabled={working} />}
        {agent?.draw && !isChild && session && <PointExamples key={"examples-"+session.id} session={session.id} disabled={working} />}
        <div className="ch-entry">
          {sugg && <SuggestList items={sugg.items} active={sugg.active} onPick={(x) => pickSuggestion(x)} />}
          <ComposerFooter
            agent={agent}
            session={session}
            opts={opts}
            builtin={builtin}
            working={working}
            speaking={speaking}
            canAttach={canAttach}
            canSend={(!!text.trim() || files.length > 0) && !agent?.problem}
            modeControl={session && <ModeMenu
              mode={session.mode} modes={modes} limit={session.limit} cost={session.cost} locked={working}
              onMode={m => void setMode(m)}
              onLimit={l => void core.aiSetLimit(session.id, l).catch(e => setErr(String(e))).finally(() => void syncAi())}
              onSettings={() => openSettings({ key: "tasks.cost_limit" })}
            />}
            onPickFiles={() => void pickFiles()}
            onVoice={() => setVoiceDlg(true)}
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
          >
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
              canAttach={canAttach && !agent?.problem}
              attachBlobs={attachBlobs}
              onError={setErr}
              modes={modes}
              setMode={setMode}
              send={send}
            />
          </ComposerFooter>
        </div>
        {welcome && (
          <div className="ch-starters">
            {!text.trim() && !files.length && (
              <div className="ch-examples">
                {recent && <button type="button" title={recent.title} onClick={() => openTask(recent.id)}>Fortsetzen · {recent.title}</button>}
                {sheet && <button type="button" title={subject} onClick={() => example(`Prüfe ${subject} auf fehlende Verbindungen und schlage Korrekturen vor.`)}>
                  {page ? `Blatt ${page}` : "Aktuelles Blatt"} prüfen
                </button>}
                {agent?.draw && !recent && <button type="button" onClick={() => example(sheet ? `Entwirf für ${subject} eine Erweiterung. Frage mich zuerst nach den benötigten Funktionen.` : "Entwirf ein neues Schema. Frage mich zuerst nach der Anlage und den benötigten Funktionen.")}>
                  {sheet ? "Schema erweitern" : "Schema entwerfen"}
                </button>}
              </div>
            )}
            {agent?.problem && (
              <button type="button" className="sg-btn" title={agent.problem} onClick={() => store.set({ dialog: "access" })}>
                KI-Zugang einrichten …
              </button>
            )}
          </div>
        )}
      </div>
      </div>
      {voiceDlg && <VoiceDialog onClose={() => { setVoiceDlg(false); void loadVoice(); }} />}
    </div>
  );
}
