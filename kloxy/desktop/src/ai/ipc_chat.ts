// Befehle des Chats: Anhänge, Wahl für die Sitzung, Quellen und Sprache. Typen entsprechen `crates/kxcore/src/ai/chat.rs`
// und `voice.rs`; die Tauri-Seite steht in `src-tauri/src/cmds_chat.rs`. Schlüssel kommen hier nie vor.

import { desktopClient } from "../desktopClient";
import type { AiMsg, AiSession } from "../ipc";

const invoke = desktopClient<{
  "ChatChoice": ChatChoice;
  "VoiceConfig": VoiceConfig;
  "serde_json :: Value": unknown;
  "AttachResult": AttachResult;
  "FileInfo": ChatFile;
  "ChatOptions": ChatOptions;
  "VoiceInfo": VoiceInfo;
  "RecStatus": RecStatus;
  "SpeakPlan": SpeakPlan;
  "Response": ArrayBuffer | Uint8Array | number[];
}>();

export interface ChatFile {
  name: string;
  kind: "bild" | "pdf" | "text";
  /** z. B. „1,2 MB“ */
  size: string;
  bytes: number;
  /** Hinweis, wenn das gewählte Modell die Datei nicht ganz lesen kann; sonst leer */
  note: string;
}

export interface ChatSource {
  title: string;
  url: string;
}

/** Nachricht des Zustandsbilds mit den Feldern, die der Chat ergänzt (Anhänge, Quellen). */
export type ChatMsg = AiMsg & { files?: string[]; sources?: ChatSource[] };

/** Sitzung des Zustandsbilds mit den Feldern des Chats. */
export type ChatSession = Omit<AiSession, "msgs"> & {
  msgs: ChatMsg[];
  files?: ChatFile[];
  /** „Anbieter / Modell“ der nächsten Anfrage */
  effective?: string;
  /** der Nutzer hat Modell, Denkstufe oder Internet für diese Sitzung geändert */
  changed?: boolean;
};

/** Wahl für die Sitzung; leer (alles `""`/`null`) = der Agent bestimmt. */
export interface ChatChoice {
  provider: string;
  model: string;
  effort: string;
  /** `false` = Internet aus; `null` = wie der Agent */
  web: boolean | null;
}

export interface ModelChoice {
  provider: string;
  provider_name: string;
  model: string;
  /** „Schnell“, „Ausgewogen“, „Stark“ oder leer */
  tier: string;
}

export interface WebOption {
  available: boolean;
  on: boolean;
  note: string;
}

export interface ChatOptions {
  choice: ChatChoice;
  agent_model: string;
  agent_effort: string;
  effective: string;
  models: ModelChoice[];
  efforts: string[];
  web: WebOption;
  attachments: boolean;
  builtin: boolean;
  working: boolean;
}

export interface AttachResult {
  files: ChatFile[];
  errors: string[];
}

export interface VoiceConfig {
  enabled: boolean;
  stt_provider: string;
  stt_model: string;
  language: string;
  speak_replies: boolean;
  auto_send: boolean;
  /** Gespräch: Sprachmodus bleibt offen, sendet, spricht, hört wieder zu; aus = Diktat ins Eingabefeld */
  conversation: boolean;
  vocabulary: string[];
  ai_voice: boolean;
  tts_model: string;
  tts_voice: string;
  tts_instructions: string;
  /** Klang der KI-Stimme in der Oberfläche: `futur` oder leer (unverändert) */
  tts_fx: string;
  /** Gespräch in Echtzeit (OpenAI Realtime, Sprache zu Sprache wie ChatGPT Voice); sonst die Kette */
  realtime: boolean;
  realtime_model: string;
}

export interface VoiceInfo {
  config: VoiceConfig;
  providers: { id: string; name: string }[];
  ready: boolean;
  problem: string;
  voices: string[];
  tts_models: string[];
  default_instructions: string;
  /** Echtzeit-Gespräch möglich (OpenAI mit Schlüssel) */
  realtime_ready: boolean;
  realtime_problem: string;
  realtime_models: string[];
}

export interface RecStatus {
  recording: boolean;
  level: number;
  seconds: number;
  full: boolean;
  error: string | null;
}

export interface SpeakPlan {
  chunks: string[];
  ai_voice: boolean;
  language: string;
  problem: string;
  fx: string;
}

async function bytesOf(r: ArrayBuffer | Uint8Array | number[]): Promise<ArrayBuffer> {
  if (r instanceof ArrayBuffer) return r;
  if (r instanceof Uint8Array) return r.buffer.slice(r.byteOffset, r.byteOffset + r.byteLength) as ArrayBuffer;
  return new Uint8Array(r).buffer;
}

export const chat = {
  attachPaths: (session: number, paths: string[]) => invoke("chat_attach_paths", { session, paths }),
  /** Datei aus dem Speicher (Zwischenablage): Rohdaten im Rumpf, Sitzung und Name im Kopf. */
  attachBytes: (session: number, name: string, data: Uint8Array) =>
    invoke("chat_attach_bytes", data, { headers: { "x-session": String(session), "x-name": encodeURIComponent(name) } }),
  detach: (session: number, index: number) => invoke("chat_detach", { session, index }),
  options: (session: number) => invoke("chat_options", { session }),
  set: (session: number, choice: ChatChoice) => invoke("chat_set", { session, choice }),
  openUrl: (url: string) => invoke("chat_open_url", { url }),
};

export const voice = {
  info: () => invoke("voice_info"),
  set: (config: VoiceConfig) => invoke("voice_set", { config }),
  start: () => invoke("voice_start"),
  status: () => invoke("voice_status"),
  /** Aufnahme beenden und erkennen: der Text, sonst ein Fehler mit fertigem Satz. */
  stop: () => invoke("voice_stop"),
  cancel: () => invoke("voice_cancel"),
  plan: (text: string) => invoke("voice_plan", { text }),
  /** Ein Abschnitt mit der KI-Stimme als WAV; mit `config` nach dem Entwurf (Probehören). */
  wav: async (text: string, config?: VoiceConfig) => bytesOf(await invoke("voice_wav", { text, config: config ?? null })),
  /** Echtzeit-Gespräch: WebRTC-Angebot → Antwort (der Kern verbindet mit seinem Schlüssel). */
  realtime: (offer: string) => invoke("voice_realtime", { offer }),
};

/** Zentrale „kloxy“: Gesprächspartner, der Aufträge verteilt. */
export const dispatch = {
  /** Werkzeug aus dem Echtzeit-Gespräch; Ergebnis als JSON-Text */
  call: (name: string, input: unknown) => invoke("ai_dispatch_call", { name, input }),
  log: (user: boolean, text: string) => invoke("ai_dispatch_log", { user, text }),
  session: () => invoke("ai_dispatch_session"),
  live: (on: boolean) => invoke("ai_voice_live", { on }),
};
