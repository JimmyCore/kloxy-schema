// KI-Spalte (Designsystem: AiProposal). Immer sichtbar. Zwei Ansichten mit gleich hohem Kopf: ein Auftrag oder die Liste der
// Aufträge (K1, docs/ki-agenten-konzept.md). Agentenwahl oben wie bisher: sie zeigt den letzten Auftrag des Agenten, „+“ legt
// einen neuen an, nichts wird mehr automatisch geleert. Nachrichten ohne Avatare, der Vorschlag als Karte
// mit KI-Rand, Eingabe unten (Enter sendet, Umschalt+Enter neue Zeile, Strg+L fokussiert).
// Eingabe: Anhänge (Büroklammer, Einfügen, Ziehen), Modell/Denkstufe/Internet für die Sitzung (Menü am Modellnamen),
// Mikrofon (F8 oder Knopf gedrückt halten; kurzer Klick = Dauer-Aufnahme bis zum nächsten Klick). Eine Statuszeile mit fester Höhe zeigt Modell und Kosten, Aufnahme oder Hinweise.

import { Check, Stop, CaretDown, CaretLeft, ArrowUp, Warning, Paperclip, Plus, X, Globe, Microphone } from "@phosphor-icons/react";
import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useCallback, useEffect, useRef, useState } from "react";
import { syncAi } from "../ai/sync";
import { speak, stopSpeaking, useSpeaking } from "../ai/speech";
import { Rich } from "../ai/markdown";
import { VoiceDialog } from "../ai/VoiceDialog";
import { VoiceStage } from "../ai/VoiceStage";
import { setInputLevel, type OrbMode } from "../ai/voiceLevel";
import { TaskList, needsYou } from "../ai/TaskList";
import { Talk, type TalkState } from "../ai/realtime";
import { CardView, ModeMenu, PlanBar, StepItems, SubTaskRows, SuggestList, modeLabel, modesFor, suggestionsFor, type Suggestion } from "../ai/Cards";
import { getSettings, onSettings } from "../commands/settings";
import { openPanel } from "./panels/index";
import "../ai/chat.css";
import { core, type AiAgent, type AiAnswer, type AiMode, type AiSession, type AiTask } from "../ipc";
import { chat, dispatch, voice, type ChatChoice, type ChatOptions, type ChatSession, type VoiceInfo } from "../ipc_chat";
import { showTab } from "../dock/actions";
import { isFloat } from "../dock/model";
import { store, useUi, view } from "../state";

/** Längste Aufnahme (Kern `voice::MAX_SECONDS`); danach meldet `RecStatus.full` und die Aufnahme wird erkannt. */
const REC_MAX = 60;
/** Ab so vielen Sekunden Restzeit zeigt die Statuszeile den Zeitlimit-Hinweis. */
const REC_WARN = 10;
/** Kürzer als so viele Millisekunden gedrückt = Klick (Dauer-Aufnahme), länger = Halten. */
const HOLD_MS = 350;

const chatRef: { input: HTMLTextAreaElement | null } = { input: null };

/** Strg+L: Fokus in die Eingabe der KI, wo immer der Reiter „KI“ steht (eingeklappt, anderer Reiter vorne, gelöst). */
export function focusChat() {
  const z = showTab("chat", { focus: true });
  // gelöst fokussiert das Fenster der KI seine Eingabe selbst; sonst nach dem Aufklappen und Zeichnen
  if (z && !isFloat(z)) requestAnimationFrame(focusChatInput);
}

/** Eingabe der KI in diesem Fenster fokussieren. */
export function focusChatInput() {
  chatRef.input?.focus();
}

function money(s: AiSession): string {
  if (!s.tokens[0] && !s.tokens[1]) return "";
  const t = s.tokens[0] + s.tokens[1];
  const tok = t >= 1000 ? `${(t / 1000).toFixed(1)}k Token` : `${t} Token`;
  if (s.cost_unknown) return s.cost > 0 ? `${tok}, mind. ${s.cost.toFixed(2)} $` : `${tok}, Kosten unbekannt`;
  return `${tok}, ca. ${s.cost.toFixed(2)} $`;
}

/** Nur das Modell aus „Anbieter / Modell“ (ältere Aufträge: „Anbieter · Modell“). */
/** Modell kurz: ohne Anbieter, Claude-Kennungen als Name mit Version («claude-haiku-5-5» → «Haiku 5.5»). */
function shortModel(label: string): string {
  const i = Math.max(label.lastIndexOf(" / "), label.lastIndexOf(" · "));
  const id = i >= 0 ? label.slice(i + 3) : label;
  const m = /^claude-([a-z]+)-(\d+)-(\d+)/.exec(id);
  return m ? `${m[1][0].toUpperCase()}${m[1].slice(1)} ${m[2]}.${m[3]}` : id;
}

const EFFORT_NAME: Record<string, string> = { low: "niedrig", medium: "mittel", high: "hoch", xhigh: "sehr hoch", max: "maximal" };
const FILE_FILTER = ["pdf", "png", "jpg", "jpeg", "gif", "webp", "txt", "csv", "tsv", "md", "json", "xml", "xlsx"];
const MAX_BLOB = 20 * 1024 * 1024;

function AgentMenu({ agents, cur, onPick }: { agents: AiAgent[]; cur: AiAgent | undefined; onPick: (id: number) => void }) {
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

/** Menü am Modellnamen: Modell, Denkstufe und Internet für diese Sitzung; unten die Spracheinstellung. */
function OptionsMenu({ opts, onChoice, onVoice, onClose }: { opts: ChatOptions; onChoice: (p: Partial<ChatChoice>) => void; onVoice: () => void; onClose: () => void }) {
  const locked = opts.working;
  const c = opts.choice;
  const multi = new Set(opts.models.map((m) => m.provider)).size > 1;
  const item = (key: string, checked: boolean, title: string, sub: string, pick: () => void) => (
    <div key={key} role="menuitemradio" aria-checked={checked} aria-disabled={locked} className={`sg-mi${checked ? " is-checked" : ""}`} onClick={() => { if (!locked) pick(); }}>
      {checked ? <Check size={16} /> : <span />}
      <div>
        {title}
        {sub && <small>{sub}</small>}
      </div>
      <span />
    </div>
  );
  return (
    <div className="sg-menu ch-menu" role="menu" onMouseDown={(e) => e.stopPropagation()}>
      {locked && <div className="sec">Der Agent arbeitet. Die Wahl gilt erst danach.</div>}
      <div className="sec">Modell</div>
      {item("agent", c.model === "", "Wie der Agent", opts.agent_model, () => onChoice({ provider: "", model: "" }))}
      {opts.models.map((m) =>
        item(`${m.provider}/${m.model}`, c.provider === m.provider && c.model === m.model, m.model, [multi ? m.provider_name : "", m.tier].filter(Boolean).join(" / "), () => onChoice({ provider: m.provider, model: m.model })),
      )}
      <div className="sec">Denkstufe</div>
      <div className="ch-efforts" role="radiogroup" aria-label="Denkstufe">
        {["", ...opts.efforts].map((e) => (
          <button key={e || "agent"} type="button" role="radio" aria-checked={c.effort === e} aria-disabled={locked} className={`sg-toggle${c.effort === e ? " is-on" : ""}`} title={e === "" ? `Wie der Agent${opts.agent_effort ? ` (${EFFORT_NAME[opts.agent_effort] ?? opts.agent_effort})` : ""}` : e} onClick={() => { if (!locked) onChoice({ effort: e }); }}>
            {e === "" ? "Agent" : (EFFORT_NAME[e] ?? e)}
          </button>
        ))}
      </div>
      <div className="sep" />
      <div role="menuitemcheckbox" aria-checked={opts.web.on} aria-disabled={!opts.web.available || locked} className={`sg-mi${opts.web.on ? " is-checked" : ""}`} onClick={() => { if (opts.web.available && !locked) onChoice({ web: opts.web.on ? false : null }); }}>
        {opts.web.on ? <Check size={16} /> : <span />}
        <div>
          Internet
          {opts.web.note && <small>{opts.web.note}</small>}
        </div>
        <span />
      </div>
      <div className="sep" />
      <div role="menuitem" className="sg-mi" onClick={() => { onClose(); onVoice(); }}>
        <Microphone size={16} />
        <div>Sprache …</div>
        <span />
      </div>
    </div>
  );
}

/** Strg+Umschalt+A: Liste der Aufträge ein- und ausblenden. */
export function toggleTaskList() {
  showTab("chat");
  store.set({ aiList: !store.get().aiList });
}

/** Text, mit dem „Fortsetzen“ einen unterbrochenen Auftrag weiterlaufen lässt. */
const RESUME = "Bitte mach dort weiter, wo du aufgehört hast.";

export function ChatPanel() {
  const ai = useUi((s) => s.ai);
  const agentId = useUi((s) => s.agent);
  const taskId = useUi((s) => s.aiTask);
  const listOpen = useUi((s) => s.aiList);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [modeMenu, setModeMenu] = useState(false);
  const [sugg, setSugg] = useState<{ from: number; items: Suggestion[]; active: number } | null>(null);
  const [answerHint, setAnswerHint] = useState("");
  const [allowAuto, setAllowAuto] = useState(() => getSettings()?.tasks?.allow_auto ?? true);
  useEffect(() => onSettings(() => setAllowAuto(getSettings()?.tasks?.allow_auto ?? true)), []);
  // gezählt wie Menüband und Eigenschaften (Einheiten: ein Gerät mit seinen Texten ist ein Objekt)
  const selCount = useUi((s) => (s.selection > 0 ? s.selectionUnits || s.selection : 0));
  const pages = useUi((s) => s.pages);
  const page = useUi((s) => s.page);
  const [text, setText] = useState("");
  const [err, setErr] = useState("");
  const [opts, setOpts] = useState<ChatOptions | null>(null);
  const [menu, setMenu] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [vinfo, setVinfo] = useState<VoiceInfo | null>(null);
  const [voiceDlg, setVoiceDlg] = useState(false);
  const [phase, setPhaseState] = useState<"idle" | "recording" | "recognizing">("idle");
  const [level, setLevel] = useState(0);
  const [secs, setSecs] = useState(0);
  const [note, setNote] = useState("");
  // Sprachmodus: Wolke an Stelle des Verlaufs, Antworten werden immer gesprochen
  const [voiceView, setVoiceViewState] = useState(false);
  const voiceViewRef = useRef(false);
  const setVoiceView = (v: boolean) => {
    voiceViewRef.current = v;
    setVoiceViewState(v);
  };
  const [heard, setHeard] = useState("");
  // Echtzeit-Gespräch mit kloxy (OpenAI Realtime): Zustand und was sie gerade sagt
  const talk = useRef<Talk | null>(null);
  const [talkState, setTalkStateRaw] = useState<TalkState | null>(null);
  const talkStateRef = useRef<TalkState | null>(null);
  const setTalkState = (s: TalkState | null) => {
    talkStateRef.current = s;
    setTalkStateRaw(s);
  };
  const [saying, setSaying] = useState("");
  const speaking = useSpeaking();
  const speakingRef = useRef(false);
  speakingRef.current = speaking;
  const list = useRef<HTMLDivElement>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  const composer = useRef<HTMLDivElement>(null);
  const root = useRef<HTMLDivElement>(null);
  const sending = useRef(false);
  const phaseRef = useRef<"idle" | "recording" | "recognizing">("idle");
  const holdRef = useRef(false);
  // „Dauer“: Aufnahme läuft ohne Halten bis zum nächsten Klick
  const latch = useRef(false);
  const ignoreUp = useRef(false);
  const downAt = useRef(0);
  const [latched, setLatched] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  const setPhase = (p: "idle" | "recording" | "recognizing") => {
    phaseRef.current = p;
    setPhaseState(p);
  };
  useEffect(() => {
    chatRef.input = area.current;
    return () => {
      chatRef.input = null;
    };
  }, []);
  const agent = ai?.agents.find((a) => a.id === agentId) ?? ai?.agents[0];
  const session: ChatSession | undefined = taskId === null ? undefined : ai?.sessions.find((s) => s.id === taskId);
  // Welcher Auftrag gezeigt wird: ohne Wahl der letzte des Agenten (legt einen an, falls es keinen gibt); ein gewählter, der
  // noch nicht geladen ist, wird geladen; einer aus einem anderen Schema (nach Schema-Wechsel) gilt nicht mehr.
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
  // nach unten scrollen, wenn Neues kommt
  const live = session?.live.length ?? 0;
  useEffect(() => {
    const el = list.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [session?.msgs.length, live]);

  const working = session?.status === "arbeitet";
  const proposal = ai?.proposal && session && ai.proposal.session === session.id ? ai.proposal : null;
  const files = session?.files ?? [];

  // Optionen der Sitzung (Modell, Internet, Anhänge erlaubt?) neu holen, wenn sich etwas Wesentliches ändert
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

  // ------------------------------------------------------------ Senden

  const send = async (override?: string) => {
    const t = (override ?? text).trim();
    if ((!t && files.length === 0) || !session || sending.current) return;
    setAnswerHint("");
    if (t.startsWith("/") && !t.includes(" ") && (await slash(t))) {
      if (override === undefined) setText("");
      return;
    }
    // Doppel-Enter: bis der Kern den Auftrag angenommen hat, gilt nur der erste
    sending.current = true;
    setErr("");
    stopSpeaking();
    const raw = override === undefined ? text : null;
    if (raw !== null) setText("");
    try {
      await core.aiSend(session.id, t, page);
    } catch (e) {
      setErr(String(e));
      // der lange Auftrag bleibt erhalten (Anhänge liegen bis zur Annahme in der Sitzung und bleiben stehen)
      if (raw !== null) setText((now) => (now.trim() ? now : raw));
    } finally {
      sending.current = false;
    }
    void syncAi();
  };
  /** „/“-Befehle; `true` = erledigt (nicht an die KI). */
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
  // das Prüf-Tor sperrte das Übernehmen: dann „Trotzdem übernehmen“ (der Nutzer entscheidet)
  const [blocked, setBlocked] = useState<number | null>(null);
  const decide = async (accept: boolean, force = false) => {
    setErr("");
    try {
      store.set({ message: await core.aiDecide(accept, force) });
      setBlocked(null);
    } catch (e) {
      const m = String(e);
      setErr(m);
      // im Sprachmodus ist der Verlauf verdeckt: die Meldung in der Statuszeile
      if (voiceViewRef.current) setNote(m);
      if (accept && m.includes("gesperrt")) setBlocked(ai?.proposal?.session ?? null);
    }
    void syncAi();
  };

  const modes: AiMode[] = modesFor(!!agent?.draw, allowAuto);
  /** ein Unterauftrag: Verlauf lesen, schreiben geht an seinen Auftraggeber */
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
    // ein „/“-Befehl wird gleich ausgeführt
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

  /** „+“: neuer Auftrag für den gewählten Agenten; der bisherige bleibt in der Liste. */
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
  const renameTo = async (id: number) => {
    const t = renaming;
    setRenaming(null);
    if (t === null || !t.trim()) return;
    try {
      await core.aiTaskRename(id, t);
    } catch (e) {
      setErr(String(e));
    }
    void syncAi();
  };

  // ------------------------------------------------------------ Anhänge

  const attachPaths = async (paths: string[]) => {
    if (!session || paths.length === 0) return;
    try {
      const r = await chat.attachPaths(session.id, paths);
      setErr(r.errors.join("\n"));
    } catch (e) {
      setErr(String(e));
    }
    void syncAi();
  };
  const attachBlobs = async (blobs: File[]) => {
    if (!session) return;
    const errs: string[] = [];
    for (const f of blobs) {
      if (f.size > MAX_BLOB) {
        errs.push(`„${f.name || "Datei"}“ ist zu gross (${(f.size / 1048576).toFixed(1)} MB, höchstens 20 MB).`);
        continue;
      }
      try {
        await chat.attachBytes(session.id, f.name || "Bild aus der Zwischenablage.png", new Uint8Array(await f.arrayBuffer()));
      } catch (e) {
        errs.push(String(e));
      }
    }
    setErr(errs.join("\n"));
    void syncAi();
  };
  const pickFiles = async () => {
    try {
      const sel = await open({ multiple: true, title: "Datei anhängen", filters: [{ name: "Datenblätter, Bilder, Listen", extensions: FILE_FILTER }, { name: "Alle Dateien", extensions: ["*"] }] });
      await attachPaths(Array.isArray(sel) ? sel : sel ? [sel] : []);
    } catch (e) {
      setErr(String(e));
    }
  };
  const detach = (i: number) => {
    if (!session) return;
    void chat.detach(session.id, i).catch((e) => setErr(String(e))).finally(() => void syncAi());
  };
  // Dateien ins Fenster gezogen (Tauri liefert die Pfade); die neueste Fassung von `attachPaths` über eine Referenz
  const attachRef = useRef(attachPaths);
  attachRef.current = attachPaths;
  const canAttach = !!opts?.attachments;
  const canAttachRef = useRef(canAttach);
  canAttachRef.current = canAttach;
  useEffect(() => {
    let un: (() => void) | undefined;
    let dead = false;
    try {
      void getCurrentWebview()
        .onDragDropEvent((ev) => {
          const p = ev.payload;
          // nur über dem Chat-Bereich und ohne offenes Fenster (Dialog, Panel); sonst gehört die Ablage dem Fenster dahinter
          const over = () => {
            const r = root.current?.getBoundingClientRect();
            if (!r || !("position" in p)) return false;
            const x = p.position.x / window.devicePixelRatio;
            const y = p.position.y / window.devicePixelRatio;
            const s = store.get();
            return !s.dialog && !s.panel && !document.querySelector('[role="dialog"]') && x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
          };
          if (p.type === "enter" || p.type === "over") setDragging(over());
          else if (p.type === "leave") setDragging(false);
          else {
            setDragging(false);
            if (!over()) return;
            if (!canAttachRef.current) setErr("Anhänge sind hier nicht möglich (Agent ohne KI oder in den Einstellungen ausgeschaltet).");
            else void attachRef.current(p.paths);
          }
        })
        .then((u) => (dead ? u() : (un = u)))
        .catch(() => undefined);
    } catch {
      // ohne Tauri (Vorschau im Browser) gibt es kein Ziehen von Dateien
    }
    return () => {
      dead = true;
      un?.();
    };
  }, []);

  // ------------------------------------------------------------ Wahl für die Sitzung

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

  // ------------------------------------------------------------ Sprache

  // Werte des letzten Zeichnens: das Ende der Aufnahme läuft aus einem Zeitgeber und sähe sonst einen alten Stand
  const fresh = useRef({ vinfo, session, working, proposal, send, decide });
  fresh.current = { vinfo, session, working, proposal, send, decide };
  // Gespräch: Ende des Satzes an der Sprechpause erkennen (Grundrauschen läuft mit), Esc unterdrückt das Weiterhören
  const vad = useRef({ noise: 0.15, voiced: 0, last: 0, start: 0 });
  const hush = useRef(false);
  const starting = useRef(false);
  const deliver = (t: string) => {
    setHeard(t);
    const { vinfo, session, working, proposal, send, decide } = fresh.current;
    if (vinfo?.config.conversation && session) {
      // offener Vorschlag per Stimme: „übernehmen“ / „verwerfen“
      const w = t.toLowerCase().replace(/[.!?,]/g, "").trim();
      if (proposal && /^(ja |ok |okay )?(übernehmen|übernimm|übernimm ihn|annehmen)( bitte)?$/.test(w)) return void decide(true);
      if (proposal && /^(nein )?(verwerfen|verwirf|verwirf ihn|ablehnen)( bitte)?$/.test(w)) return void decide(false);
      void send(t);
      return;
    }
    if (vinfo?.config.auto_send && session && !working) {
      void send(t);
    } else {
      // diktiert: der Text gehört ins Eingabefeld, also zurück zum Verlauf
      setVoiceView(false);
      setText((old) => (old.trim() ? `${old.trimEnd()} ${t}` : t));
      area.current?.focus();
    }
  };
  /** Sprachmodus spricht mit der Zentrale kloxy: ihren Gesprächsauftrag zeigen. */
  const toDispatcher = async () => {
    const d = store.get().ai?.agents.find((a) => a.dispatch);
    if (!d) return;
    try {
      const id = await dispatch.session();
      store.set({ agent: d.id, aiTask: id, aiList: false });
      void syncAi();
    } catch {
      // ohne Zentrale bleibt der gewählte Auftrag
    }
  };
  /** Echtzeit möglich: Sprache an, Gespräch (nicht Diktat), OpenAI-Zugang. */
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
    // Echtzeit: F8 oder Mikrofon öffnet das Gespräch, ein zweites Mal schliesst es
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
    // Gespräch über die Kette: auch hier redet der Nutzer mit kloxy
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
    vad.current = { noise: 0.15, voiced: 0, last: performance.now(), start: performance.now() };
    // Pegel alle 50 ms für die Wolke; die Anzeige (Zeit, Balken) nur jedes zweite Mal, damit der Chat ruhig bleibt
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
          // freihändig: nach dem Satz eine Pause von 1,1 s beendet die Aufnahme; ohne Sprache nach 12 s still zurück
          const v = vad.current;
          const now = performance.now();
          if (s.level < v.noise + 0.12) v.noise = v.noise * 0.96 + s.level * 0.04;
          if (s.level > Math.max(0.3, v.noise + 0.2)) {
            v.voiced += 50;
            v.last = now;
          }
          if (v.voiced >= 300 && now - v.last > 1100) void endRec();
          else if (v.voiced < 300 && now - v.start > 12000) void abortRec("");
        }
      });
    }, 50);
    // schon wieder losgelassen, bevor das Mikrofon offen war: sofort beenden (meldet „zu kurz“)
    if (!holdRef.current) void endRec();
  };
  const releaseMic = () => {
    holdRef.current = false;
    void endRec();
  };
  // Knopf: gedrückt halten = sprechen bis zum Loslassen; kurzer Klick = „Dauer“: die Aufnahme läuft bis zum nächsten Klick
  const micDown = (e: React.PointerEvent<HTMLButtonElement>) => {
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
    if (Date.now() - downAt.current < HOLD_MS && (holdRef.current || phaseRef.current === "recording") && !latch.current) {
      latch.current = true;
      setLatched(true);
      return;
    }
    if (!latch.current) releaseMic();
  };
  // Zuhören ohne Halten (Klick, oder im Gespräch von selbst nach der Antwort)
  const listen = () =>
    void pressMic().then(() => {
      if (phaseRef.current === "recording") {
        latch.current = true;
        setLatched(true);
      }
    });
  const listenRef = useRef(listen);
  listenRef.current = listen;
  // Klick auf die Wolke: sprechen, fertig gesprochen, oder die Stimme unterbrechen (im Gespräch hört er danach zu)
  const toggleTalk = () => {
    if (talk.current) {
      // Echtzeit hört immer zu: Klick fällt ihr nur ins Wort
      if (talkStateRef.current === "speak" || talkStateRef.current === "think") talk.current.interrupt();
      return;
    }
    if (phaseRef.current === "recording") return releaseMic();
    if (speakingRef.current) return stopSpeaking();
    if (phaseRef.current !== "idle") return;
    listen();
  };
  // F8 gedrückt halten = sprechen; Esc bricht Aufnahme und Ausgabe ab, danach schliesst er den Sprachmodus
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
        // Echtzeit: erst ins Wort fallen, dann schliessen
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
  // Meldungen der Zentrale (Auftrag fertig, braucht dich) ins Echtzeit-Gespräch: kloxy sagt es von selbst
  const notes = ai?.voice_notes;
  useEffect(() => {
    if (notes?.length) for (const n of notes) talk.current?.note(n);
  }, [notes]);
  // Hinweise der Sprache verschwinden von selbst
  useEffect(() => {
    if (!note) return;
    const t = window.setTimeout(() => setNote(""), 12000);
    return () => window.clearTimeout(t);
  }, [note]);
  // Antwort vorlesen, wenn der Agent fertig ist (nur bei eingeschalteter Einstellung)
  const wasWorking = useRef(false);
  useEffect(() => {
    if (wasWorking.current && !working && session && !talk.current && (vinfo?.config.speak_replies || voiceViewRef.current)) {
      const last = [...session.msgs].reverse().find((m) => m.who === "agent" && m.text.trim());
      const spoken = last ? speak(last.text).then((n) => void (n && setNote(n))) : Promise.resolve();
      // Gespräch: nach der Antwort von selbst wieder zuhören (nicht nach Esc, nicht wenn der Sprachmodus zu ist)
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

  // ------------------------------------------------------------ Anzeige

  const statusLine = (): { text: string; now: boolean; meter: boolean } => {
    if (phase === "recording") {
      const left = Math.ceil(REC_MAX - secs);
      const t = `${Math.floor(secs / 60)}:${String(Math.floor(secs % 60)).padStart(2, "0")}`;
      const hint = left <= REC_WARN ? `noch ${Math.max(left, 0)} s bis zum Zeitlimit` : latched ? (vinfo?.config.conversation ? "eine Pause beendet den Satz" : "Knopf erneut klicken zum Erkennen") : "loslassen zum Erkennen";
      return { text: `Aufnahme ${t}: ${hint}, Esc bricht ab`, now: true, meter: true };
    }
    if (phase === "recognizing") return { text: "Erkenne …", now: true, meter: false };
    if (note) return { text: note, now: true, meter: false };
    if (dragging) return { text: "Loslassen zum Anhängen …", now: true, meter: false };
    if (speaking) return { text: "Spricht, Esc oder Stopp unterbricht", now: true, meter: false };
    const m = session ? `${money(session)}${session.limit > 0 && money(session) ? ` von ${session.limit.toFixed(2)} $` : ""}` : "";
    return { text: m, now: false, meter: false };
  };
  const st = statusLine();
  const TALK_MODE: Record<TalkState, OrbMode> = { connecting: "think", listen: "listen", hear: "listen", think: "think", speak: "speak" };
  const TALK_WORD: Record<TalkState, string> = { connecting: "Verbindet", listen: "Hört zu", hear: "Hört zu", think: "Denkt nach", speak: "Spricht" };
  const orbMode: OrbMode = talkState ? TALK_MODE[talkState] : phase === "recording" ? "listen" : phase === "recognizing" || working ? "think" : speaking ? "speak" : "idle";
  const orbWord = talkState ? TALK_WORD[talkState] : phase === "recognizing" ? "Versteht" : undefined;
  // im Sprachmodus: was auf dich wartet, mit einem Klick erledigt (Vorschlag irgendeines Auftrags, Rückfragen, Pläne)
  const prop = ai?.proposal ?? null;
  const waitingTasks = (ai?.tasks ?? []).filter((t) => t.parent == null && needsYou(t) && t.id !== prop?.session).slice(0, 3);
  const pending =
    prop || waitingTasks.length ? (
      <>
        {prop && (
          <div className="vv-act">
            <span className="t" title={`Vorschlag von ${prop.agent}`}>Vorschlag Blatt {prop.page}</span>
            <button type="button" className="sg-btn" onClick={() => void view.sheet?.focusProposal(prop.page, prop.new_from)}>Zeigen</button>
            {blocked === prop.session ? (
              <button type="button" className="sg-btn sg-btn--ai" title="Die Prüfung meldet neue Befunde; sie bleiben in der Prüfung stehen" onClick={() => void decide(true, true)}>Trotzdem</button>
            ) : (
              <button type="button" className="sg-btn sg-btn--ai" onClick={() => void decide(true)}>Übernehmen</button>
            )}
            <button type="button" className="sg-btn" onClick={() => void decide(false)}>Verwerfen</button>
          </div>
        )}
        {waitingTasks.map((t) => (
          <div key={t.id} className="vv-act">
            <span className="t" title={t.title}>{t.title}: {t.need}</span>
            <button type="button" className="sg-btn" onClick={() => { closeTalk(); setVoiceView(false); openTask(t.id); }}>Öffnen</button>
          </div>
        ))}
      </>
    ) : null;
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
      <div className="ch-head">
        <button type="button" className="sg-btn sg-btn--icon" aria-label="Liste der Aufträge" title="Liste der Aufträge (Strg+Umschalt+A)" onClick={() => store.set({ aiList: true })}>
          <CaretLeft size={14} weight="bold" />
        </button>
        {ai && <AgentMenu agents={ai.agents} cur={agent} onPick={(id) => store.set({ agent: id, aiTask: null })} />}
        {renaming !== null && session ? (
          <input
            className="sg-input ttl-in"
            value={renaming}
            autoFocus
            aria-label="Titel des Auftrags"
            onChange={(e) => setRenaming(e.target.value)}
            onBlur={() => void renameTo(session.id)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void renameTo(session.id);
              else if (e.key === "Escape") setRenaming(null);
            }}
          />
        ) : (
          <span className="ttl" title={session && session.msgs.length > 0 ? `${session.title}\nDoppelklick: umbenennen` : undefined} onDoubleClick={() => session && session.msgs.length > 0 && setRenaming(session.title)}>
            {session && session.msgs.length > 0 ? session.title : <span className="sg-muted">Neuer Auftrag</span>}
          </span>
        )}
        <button type="button" className="sg-btn sg-btn--icon" aria-label="Neuer Auftrag" title="Neuer Auftrag" disabled={!session || session.msgs.length === 0} onClick={() => void newTask()}>
          <Plus size={16} />
        </button>
      </div>

      {session?.parent != null && ai && (
        <button type="button" className="ch-parent" title="Zum Auftrag, der diesen Unterauftrag vergeben hat" onClick={() => openTask(session.parent!)}>
          ↑ Unterauftrag von „{ai.tasks.find((t) => t.id === session.parent)?.title ?? ai.sessions.find((s) => s.id === session.parent)?.title ?? "Auftrag"}“
        </button>
      )}
      {session && session.plan.length > 0 && session.card?.kind !== "plan" && <PlanBar plan={session.plan} />}
      {voiceView && <VoiceStage mode={orbMode} word={orbWord} heard={heard} said={saying} actions={pending} onOrb={toggleTalk} onClose={() => { closeTalk(); stopSpeaking(); setVoiceView(false); }} />}
      <div ref={list} style={{ flex: 1, minHeight: 0, overflowY: "auto", display: voiceView ? "none" : undefined }}>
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
                  <button key={k} type="button" title={s.url} onClick={() => void chat.openUrl(s.url).catch((e) => setErr(String(e)))}>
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
        {session && ai && <SubTaskRows tasks={ai.tasks.filter((t) => t.parent === session.id)} agentName={(id) => ai.agents.find((a) => a.id === id)?.name ?? "Agent"} onOpen={(t) => openTask(t.id)} />}
        {session?.card && (
          <CardView
            card={session.card}
            plan={session.plan}
            busy={working}
            onAnswer={(a) => void answer(a)}
            onWrite={(hint) => {
              setAnswerHint(hint);
              area.current?.focus();
            }}
          />
        )}
        {proposal && (
          <div className="sg-proposal">
            <div className="head">Vorschlag für Blatt {proposal.page}</div>
            <ul>
              <li>{proposal.new_objects} neue Objekte</li>
              {proposal.removed > 0 && <li>{proposal.removed} gelöscht</li>}
              {proposal.modified > 0 && <li>{proposal.modified} geändert</li>}
            </ul>
            <div className="checks">Im Blatt grün. Übernehmen erst nach bestandener Prüfung.</div>
            <div className="acts">
              {blocked === proposal.session ? (
                <button type="button" className="sg-btn sg-btn--ai" disabled={working} title="Die Prüfung meldet neue Befunde; sie bleiben in der Prüfung stehen" onClick={() => void decide(true, true)}>Trotzdem übernehmen</button>
              ) : (
                <button type="button" className="sg-btn sg-btn--ai" disabled={working} onClick={() => void decide(true)}>Übernehmen</button>
              )}
              <button type="button" className="sg-btn" disabled={working} onClick={() => void decide(false)}>Verwerfen</button>
              <button type="button" className="sg-btn" title="Zum Blatt springen und den Bereich des Vorschlags markieren" onClick={() => void view.sheet?.focusProposal(proposal.page, proposal.new_from)}>Im Blatt zeigen</button>
            </div>
          </div>
        )}
        {session?.status === "unterbrochen" && !working && (
          <div className="ch-resume">
            <button type="button" className="sg-btn sg-btn--primary" disabled={!!agent?.problem} onClick={() => void send(RESUME)}>Fortsetzen</button>
          </div>
        )}
        {err && <div className="sg-msg" style={{ color: "var(--danger)", whiteSpace: "pre-wrap" }}>{err}</div>}
      </div>

      <div className="ch-strip" aria-live="polite">
        <span className={`txt${st.now ? " is-now" : ""}`} title={st.text}>{st.text}</span>
        {st.meter && !voiceView && <span className="ch-meter" aria-hidden="true"><i style={{ width: `${Math.round(level * 100)}%` }} /></span>}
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
              openPanel("app.settings");
            }}
          />
        )}
        {sugg && <SuggestList items={sugg.items} active={sugg.active} onPick={(x) => pickSuggestion(x)} />}
        {((session?.queue.length ?? 0) > 0 || selCount > 0) && (
          <div className="ch-files">
            {selCount > 0 && (
              <span className="ch-chip" title="Die gewählten Geräte gehen als Bezug mit der Nachricht">
                <span className="name">Auswahl: {selCount} {selCount === 1 ? "Objekt" : "Objekte"}</span>
                <button type="button" aria-label="Auswahl aufheben" title="Auswahl aufheben" onClick={() => view.sheet?.setSelection([], store.get().page)}><X size={10} weight="bold" /></button>
              </span>
            )}
            {session?.queue.map((q, i) => (
              <span key={`q${i}`} className="ch-chip is-queue" title={`Wartet, bis der Agent fertig ist:\n${q}\nKlick: zurück ins Eingabefeld`}>
                <span
                  className="name"
                  onClick={() =>
                    void core.aiQueueRemove(session.id, i).then((t) => {
                      setText((old) => (old.trim() ? `${old.trimEnd()}\n${t}` : t));
                      area.current?.focus();
                      return syncAi();
                    })
                  }
                >
                  wartet: {q}
                </span>
                <button type="button" aria-label="Nicht senden" title="Nicht senden" onClick={() => void core.aiQueueRemove(session.id, i).then(syncAi)}><X size={10} weight="bold" /></button>
              </span>
            ))}
          </div>
        )}
        {files.length > 0 && (
          <div className="ch-files">
            {files.map((f, i) => (
              <span key={`${f.name}-${i}`} className="ch-chip" title={f.note || f.name}>
                {f.note && <Warning size={11} aria-label="Hinweis" />}
                <span className="name">{f.name}</span>
                <span className="size">{f.size}</span>
                <button type="button" aria-label={`${f.name} entfernen`} title="Entfernen" onClick={() => detach(i)}><X size={10} weight="bold" /></button>
              </span>
            ))}
          </div>
        )}
        <textarea
          ref={area}
          id="ai-input"
          rows={2}
          value={text}
          disabled={!!agent?.problem || isChild}
          placeholder={agent?.problem ? "Nicht bereit" : isChild ? "Unterauftrag: schreibe dem Auftrag, der ihn vergeben hat (↑ oben)" : answerHint || (session?.card?.kind === "question" ? "Antwort an den Agenten …" : session?.card?.kind === "plan" ? "Änderung am Plan … (Enter schickt sie)" : working ? "Wird nach der laufenden Arbeit gesendet …" : "Auftrag an die KI …")}
          aria-label="Auftrag an die KI"
          onChange={(e) => {
            setText(e.target.value);
            const sg = suggestionsFor(e.target.value, e.target.selectionStart ?? e.target.value.length, pages.map((p) => ({ num: p.num, title: p.title })));
            setSugg(sg ? { ...sg, active: 0 } : null);
          }}
          onBlur={() => setSugg(null)}
          onFocus={() => phaseRef.current === "idle" && !talk.current && setVoiceView(false)}
          onPaste={(e) => {
            const fl = Array.from(e.clipboardData.files);
            if (fl.length === 0) return;
            e.preventDefault();
            if (canAttach) void attachBlobs(fl);
            else setErr("Anhänge sind hier nicht möglich (Agent ohne KI oder in den Einstellungen ausgeschaltet).");
          }}
          onKeyDown={(e) => {
            if (sugg) {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                const n = sugg.items.length;
                setSugg({ ...sugg, active: (sugg.active + (e.key === "ArrowDown" ? 1 : n - 1)) % n });
                return;
              }
              if (e.key === "Enter" || e.key === "Tab") {
                e.preventDefault();
                pickSuggestion(sugg.items[sugg.active]);
                return;
              }
              if (e.key === "Escape") {
                e.preventDefault();
                setSugg(null);
                return;
              }
            }
            if (e.key === "Tab" && e.shiftKey && session && modes.length > 1) {
              // Umschalt+Tab: nächster Modus (wie Claude Code)
              e.preventDefault();
              void setMode(modes[(modes.indexOf(session.mode) + 1) % modes.length]);
            } else if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              void send();
            } else if (e.key === "Escape") {
              // Esc hält einen arbeitenden Agenten an; sonst verlässt er das Feld
              if (working && session) {
                e.preventDefault();
                e.stopPropagation();
                void core.aiStop(session.id).then(syncAi);
              } else e.currentTarget.blur();
            }
          }}
          style={{ resize: "none", background: "transparent", border: 0, outline: 0, color: "var(--ink)", font: "inherit", width: "100%" }}
        />
        <div className="ch-footer">
          <button type="button" className="sg-btn sg-btn--icon" aria-label="Datei anhängen" title="Datei anhängen (auch Strg+V oder hineinziehen)" disabled={!canAttach || !!agent?.problem} onClick={() => void pickFiles()}>
            <Paperclip size={16} />
          </button>
          {!builtin && session && (
            <button type="button" className="sg-btn ch-mode" aria-haspopup="menu" aria-expanded={modeMenu} title="Modus und Kostengrenze (Umschalt+Tab)" onClick={() => { setMenu(false); setModeMenu(!modeMenu); }}>
              {modeLabel(session.mode)}
              <CaretDown size={8} weight="bold" aria-hidden="true" />
            </button>
          )}
          {builtin ? (
            <span className="sg-muted" style={{ flex: 1, padding: "0 6px" }}>ohne KI</span>
          ) : (
            <button type="button" className="sg-btn ch-model" aria-haspopup="menu" aria-expanded={menu} title={`${opts?.effective ?? "Modell"}${opts?.choice.effort ? `, Denkstufe ${EFFORT_NAME[opts.choice.effort] ?? opts.choice.effort}` : ""}`} disabled={!opts} onClick={() => { setModeMenu(false); setMenu(!menu); }}>
              <span className="t">{shortModel(opts?.effective ?? session?.effective ?? agent?.model ?? "Modell")}</span>
              <CaretDown size={8} weight="bold" aria-hidden="true" />
            </button>
          )}
          {!builtin && (
            <button
              type="button"
              className={`sg-btn sg-btn--icon${opts?.web.on ? " is-on" : ""}`}
              aria-label="Internet"
              aria-pressed={!!opts?.web.on}
              title={opts ? `Internet ${opts.web.on ? "an" : "aus"}${opts.web.note ? `: ${opts.web.note}` : ""}` : "Internet"}
              disabled={!opts?.web.available || opts.working}
              onClick={() => opts && void choose({ web: opts.web.on ? false : null })}
            >
              <Globe size={16} />
            </button>
          )}
          {!builtin && (speaking ? (
            <button type="button" className="sg-btn sg-btn--icon" aria-label="Ausgabe unterbrechen" title="Ausgabe unterbrechen (Esc)" onClick={stopSpeaking}>
              <Stop size={14} weight="fill" />
            </button>
          ) : (
            <button
              type="button"
              className={`sg-btn sg-btn--icon${phase === "recording" ? " is-hot" : ""}`}
              aria-label="Sprechen"
              aria-pressed={phase === "recording"}
              title={voiceOn ? (latched ? "Aufnahme läuft (Klick erkennt, Esc bricht ab)" : "Sprechen (gedrückt halten oder F8)") : "Sprache einrichten"}
              disabled={!!agent?.problem || phase === "recognizing"}
              onPointerDown={micDown}
              onPointerUp={micUp}
              onPointerCancel={() => !latch.current && releaseMic()}
              onKeyDown={(e) => {
                if ((e.key === "Enter" || e.key === " ") && !e.repeat) {
                  e.preventDefault();
                  if (phaseRef.current === "recording") releaseMic();
                  else
                    void pressMic().then(() => {
                      if (phaseRef.current === "recording") {
                        latch.current = true;
                        setLatched(true);
                      }
                    });
                }
              }}
            >
              {latched ? <Stop size={14} weight="fill" /> : <Microphone size={16} weight={voiceOn ? "regular" : "light"} />}
            </button>
          ))}
          {working ? (
            <button type="button" className="sg-btn sg-btn--icon" aria-label="Stoppen" title="Stoppen" onClick={() => session && void core.aiStop(session.id).then(syncAi)}>
              <Stop size={14} weight="fill" />
            </button>
          ) : (
            <button type="button" className="sg-btn sg-btn--icon sg-btn--primary" aria-label="Senden" title="Senden (Enter)" disabled={(!text.trim() && files.length === 0) || !!agent?.problem} onClick={() => void send()}>
              <ArrowUp size={14} weight="bold" />
            </button>
          )}
        </div>
      </div>
      </div>
      {voiceDlg && <VoiceDialog onClose={() => { setVoiceDlg(false); void loadVoice(); }} />}
    </div>
  );
}
