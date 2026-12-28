// Voice input of the chat: hold to talk, latched recording with hands-free end of sentence, the realtime conversation,
// F8 and Esc, and reading answers aloud. One hook of the chat panel: the refs, timers and effects live exactly as long as the panel.

import { useEffect, useRef, useState, type Dispatch, type KeyboardEvent as ReactKeyboardEvent, type MutableRefObject, type PointerEvent, type RefObject, type SetStateAction } from "react";
import { store } from "../../state";
import type { AiAgent, AiProposal } from "../../ipc";
import { syncAi } from "../sync";
import { speak, stopSpeaking } from "../speech";
import { setInputLevel } from "../voiceLevel";
import { Talk, type TalkState } from "../realtime";
import { VAD_TICK, appendDictation, micRelease, routeHeard, vadStart, vadStep } from "../voiceFlow";
import { dispatch, voice, type ChatSession, type VoiceInfo } from "../ipc_chat";
import { REC_MAX } from "./status";
import { sameChat } from "./sessionList";
import { toggleTaskList } from "./taskListToggle";

type Phase = "idle" | "recording" | "recognizing";

export interface VoiceInputArgs {
  vinfo: VoiceInfo | null;
  session: ChatSession | undefined;
  agent: AiAgent | undefined;
  working: boolean;
  proposal: AiProposal | null;
  /** the answer is being read aloud */
  speaking: boolean;
  /** reports of the dispatcher that kloxy says by herself in the realtime conversation */
  notes: string[] | undefined;
  note: string;
  setNote: (n: string) => void;
  /** voice mode: the cloud instead of the history */
  voiceViewRef: MutableRefObject<boolean>;
  setVoiceView: (v: boolean) => void;
  setVoiceDlg: (v: boolean) => void;
  setText: Dispatch<SetStateAction<string>>;
  area: RefObject<HTMLTextAreaElement | null>;
  send: (override?: string) => Promise<void>;
  decide: (accept: boolean, force?: boolean) => Promise<void>;
}

export function useVoiceInput({ vinfo, session, agent, working, proposal, speaking, notes, note, setNote, voiceViewRef, setVoiceView, setVoiceDlg, setText, area, send, decide }: VoiceInputArgs) {
  const [heard, setHeard] = useState("");
  // realtime conversation with kloxy (OpenAI Realtime): state and what she is saying
  const talk = useRef<Talk | null>(null);
  const [talkState, setTalkStateRaw] = useState<TalkState | null>(null);
  const talkStateRef = useRef<TalkState | null>(null);
  const setTalkState = (s: TalkState | null) => {
    talkStateRef.current = s;
    setTalkStateRaw(s);
  };
  const [saying, setSaying] = useState("");
  const speakingRef = useRef(false);
  speakingRef.current = speaking;
  const [phase, setPhaseState] = useState<Phase>("idle");
  const [level, setLevel] = useState(0);
  const [secs, setSecs] = useState(0);
  const phaseRef = useRef<Phase>("idle");
  const holdRef = useRef(false);
  // latched: the recording runs without holding until the next click
  const latch = useRef(false);
  const ignoreUp = useRef(false);
  const downAt = useRef(0);
  const [latched, setLatched] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  const setPhase = (p: Phase) => {
    phaseRef.current = p;
    setPhaseState(p);
  };

  // values of the last render: the end of a recording runs from a timer and would otherwise see an old state
  const fresh = useRef({ vinfo, session, working, proposal, send, decide });
  fresh.current = { vinfo, session, working, proposal, send, decide };
  // conversation: detect the end of a sentence at the speech pause (the noise floor follows), Esc stops listening again
  const vad = useRef(vadStart(0));
  const hush = useRef(false);
  const starting = useRef(false);
  const deliver = (t: string) => {
    setHeard(t);
    const { vinfo, session, working, proposal, send, decide } = fresh.current;
    const route = routeHeard(t, { conversation: !!vinfo?.config.conversation, autoSend: !!vinfo?.config.auto_send, session: !!session, working, proposal: !!proposal });
    if (route === "accept" || route === "discard") return void decide(route === "accept");
    if (route === "send") return void send(t);
    // dictated: the text belongs in the input field, so back to the history
    setVoiceView(false);
    setText((old) => appendDictation(old, t));
    area.current?.focus();
  };
  /** Voice mode talks to the dispatcher kloxy: show its conversation task. */
  const toDispatcher = async () => {
    const origin = store.get();
    const d = origin.ai?.agents.find((a) => a.dispatch);
    if (!d) return;
    try {
      const id = await dispatch.session();
      if (!sameChat(origin, store.get())) return;
      store.set({ agent: d.id, aiTask: id, aiList: false });
      void syncAi();
    } catch {
      // without a dispatcher the chosen task stays
    }
  };
  /** Realtime possible: voice on, conversation (not dictation), OpenAI access. */
  const realtimeOn = () => {
    const v = fresh.current.vinfo;
    return !!v && v.config.enabled && v.config.conversation && v.realtime_ready;
  };
  const closeTalk = () => {
    talk.current?.close();
    talk.current = null;
    setTalkState(null);
  };
  const openTalk = async () => {
    if (talk.current) return;
    stopSpeaking();
    setNote("");
    setHeard("");
    setSaying("");
    setVoiceView(true);
    void toDispatcher();
    const t: Talk = new Talk(
      {
        state: (s) => talk.current === t && setTalkState(s),
        heard: (x) => talk.current === t && (setHeard(x), setSaying("")),
        saying: (x) => talk.current === t && setSaying(x),
        failed: (m, closed) => {
          if (talk.current !== t) return;
          setNote(m);
          if (closed) {
            talk.current = null;
            setTalkState(null);
          }
        },
      },
      fresh.current.vinfo?.config.ai_voice ? (fresh.current.vinfo.config.tts_fx ?? "") : "",
    );
    talk.current = t;
    setTalkState("connecting");
    try {
      await t.start();
    } catch (e) {
      if (talk.current === t) {
        closeTalk();
        setNote(String(e).replace(/^Error: /, ""));
      }
    }
  };
  const endRec = async (full = false) => {
    if (phaseRef.current !== "recording") return;
    window.clearInterval(timer.current);
    latch.current = false;
    setLatched(false);
    setPhase("recognizing");
    try {
      setInputLevel(0);
      deliver(await voice.stop());
      if (full) setNote(`Zeitlimit von ${REC_MAX} s erreicht: die Aufnahme wurde beendet und erkannt.`);
    } catch (e) {
      setNote(String(e));
    }
    setInputLevel(0);
    setLevel(0);
    setPhase("idle");
  };
  const abortRec = async (msg: string) => {
    window.clearInterval(timer.current);
    latch.current = false;
    setLatched(false);
    await voice.cancel().catch(() => undefined);
    setInputLevel(0);
    setLevel(0);
    setPhase("idle");
    if (msg) setNote(msg);
  };
  const pressMic = async () => {
    if (session?.parent != null && !talk.current) return;
    // realtime: F8 or the microphone opens the conversation, a second time closes it
    if (realtimeOn()) {
      if (talk.current) {
        closeTalk();
        setVoiceView(false);
      } else void openTalk();
      return;
    }
    if (phaseRef.current !== "idle" || starting.current || !session || agent?.problem) return;
    if (vinfo && !vinfo.config.enabled) {
      setVoiceDlg(true);
      return;
    }
    // conversation through the chain: here too the user talks to kloxy
    if (vinfo?.config.conversation && !voiceViewRef.current) void toDispatcher();
    holdRef.current = true;
    hush.current = false;
    stopSpeaking();
    setNote("");
    starting.current = true;
    try {
      await voice.start();
    } catch (e) {
      starting.current = false;
      holdRef.current = false;
      latch.current = false;
      setLatched(false);
      const m = String(e);
      if (m.includes("ausgeschaltet")) setVoiceDlg(true);
      else setNote(m);
      return;
    }
    starting.current = false;
    setPhase("recording");
    setSecs(0);
    setHeard("");
    setVoiceView(true);
    vad.current = vadStart(performance.now());
    // level every 50 ms for the cloud; the display (time, bar) only every second time, so the chat stays calm
    let tick = 0;
    timer.current = window.setInterval(() => {
      void voice.status().then((s) => {
        if (phaseRef.current !== "recording") return;
        setInputLevel(s.level);
        if (tick++ % 2 === 0) {
          setLevel(s.level);
          setSecs(s.seconds);
        }
        if (s.error) void abortRec(s.error);
        else if (s.full) void endRec(true);
        else if (latch.current && fresh.current.vinfo?.config.conversation) {
          // hands-free: a pause after the sentence ends the recording; without speech it stops quietly
          const verdict = vadStep(vad.current, s.level, performance.now());
          if (verdict === "end") void endRec();
          else if (verdict === "abort") void abortRec("");
        }
      });
    }, VAD_TICK);
    // released before the microphone was open: end at once (reports "too short")
    if (!holdRef.current) void endRec();
  };
  const releaseMic = () => {
    holdRef.current = false;
    void endRec();
  };
  // button: hold = speak until release; short click = latched: the recording runs until the next click
  const micDown = (e: PointerEvent<HTMLButtonElement>) => {
    if (e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    if (latch.current && phaseRef.current === "recording") {
      ignoreUp.current = true;
      releaseMic();
      return;
    }
    downAt.current = Date.now();
    void pressMic();
  };
  const micUp = () => {
    if (ignoreUp.current) {
      ignoreUp.current = false;
      return;
    }
    const r = micRelease(Date.now() - downAt.current, holdRef.current || phaseRef.current === "recording", latch.current);
    if (r === "latch") {
      latch.current = true;
      setLatched(true);
    } else if (r === "release") releaseMic();
  };
  // listen without holding (click, or in conversation by itself after the answer)
  const listen = () =>
    void pressMic().then(() => {
      if (phaseRef.current === "recording") {
        latch.current = true;
        setLatched(true);
      }
    });
  const listenRef = useRef(listen);
  listenRef.current = listen;
  // click on the cloud: speak, done speaking, or interrupt the voice (in conversation it listens afterwards)
  const toggleTalk = () => {
    if (talk.current) {
      // realtime always listens: a click only interrupts her
      if (talkStateRef.current === "speak" || talkStateRef.current === "think") talk.current.interrupt();
      return;
    }
    if (phaseRef.current === "recording") return releaseMic();
    if (speakingRef.current) return stopSpeaking();
    if (phaseRef.current !== "idle") return;
    listen();
  };
  // keyboard on the button: Enter or Space starts latched, or ends a running recording
  const micKey = (e: ReactKeyboardEvent<HTMLButtonElement>) => {
    if ((e.key === "Enter" || e.key === " ") && !e.repeat) {
      e.preventDefault();
      if (phaseRef.current === "recording") releaseMic();
      else listen();
    }
  };
  // hold F8 = speak; Esc stops recording and output, after that it closes voice mode
  const micApi = useRef({ pressMic, releaseMic, abortRec, closeTalk });
  micApi.current = { pressMic, releaseMic, abortRec, closeTalk };
  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.shiftKey && !e.altKey && (e.key === "A" || e.key === "a")) {
        e.preventDefault();
        toggleTaskList();
        return;
      }
      if (e.key === "F8") {
        e.preventDefault();
        if (!e.repeat) void micApi.current.pressMic();
      } else if (e.key === "Escape" && talk.current) {
        // realtime: first interrupt her, then close
        if (talkStateRef.current === "speak") talk.current.interrupt();
        else {
          micApi.current.closeTalk();
          setVoiceView(false);
        }
      } else if (e.key === "Escape") {
        hush.current = true;
        if (phaseRef.current === "recording") {
          holdRef.current = false;
          void micApi.current.abortRec("Aufnahme abgebrochen.");
        } else if (!speakingRef.current && voiceViewRef.current) {
          setVoiceView(false);
        }
        stopSpeaking();
      }
    };
    const up = (e: KeyboardEvent) => {
      if (e.key === "F8") {
        e.preventDefault();
        micApi.current.releaseMic();
      }
    };
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.clearInterval(timer.current);
      talk.current?.close();
      talk.current = null;
    };
  }, []);
  // reports of the dispatcher (task done, needs you) go into the realtime conversation: kloxy says it by herself
  useEffect(() => {
    if (notes?.length) for (const n of notes) talk.current?.note(n);
  }, [notes]);
  // voice notes disappear by themselves
  useEffect(() => {
    if (!note) return;
    const t = window.setTimeout(() => setNote(""), 12000);
    return () => window.clearTimeout(t);
  }, [note]);
  // read the answer aloud when the agent is done (only with the setting on)
  const wasWorking = useRef(false);
  useEffect(() => {
    if (wasWorking.current && !working && session && !talk.current && (vinfo?.config.speak_replies || voiceViewRef.current)) {
      const last = [...session.msgs].reverse().find((m) => m.who === "agent" && m.text.trim());
      const spoken = last ? speak(last.text).then((n) => void (n && setNote(n))) : Promise.resolve();
      // conversation: listen again by itself after the answer (not after Esc, not when voice mode is closed)
      if (voiceViewRef.current && vinfo?.config.conversation) {
        void spoken.then(() =>
          window.setTimeout(() => {
            if (!hush.current && voiceViewRef.current && phaseRef.current === "idle") listenRef.current();
          }, 300),
        );
      }
    }
    wasWorking.current = working;
  }, [working]);

  return {
    phase,
    level,
    secs,
    latched,
    heard,
    saying,
    talkState,
    closeTalk,
    toggleTalk,
    micDown,
    micUp,
    micKey,
    /** the pointer left the button (cancelled): ends a held recording, not a latched one */
    micCancel: () => !latch.current && releaseMic(),
    /** the input field got focus: leaves voice mode unless it is recording or talking */
    inputFocused: () => phaseRef.current === "idle" && !talk.current && setVoiceView(false),
  };
}
