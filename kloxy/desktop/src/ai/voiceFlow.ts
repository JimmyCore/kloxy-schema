// Decisions of the voice input without React or DOM: what happens to recognised text, when a hands-free
// recording ends, and whether releasing the mic button stops or latches the recording.

/** A press shorter than this latches the recording (click) instead of ending it (hold). */
export const HOLD_MS = 350;

/** What to do with a recognised sentence. */
export type Heard = "accept" | "discard" | "send" | "dictate";

export interface HeardCtx {
  /** conversation mode: everything said goes out, the answer is spoken */
  conversation: boolean;
  /** dictation sends at once instead of filling the input field */
  autoSend: boolean;
  /** a task is open */
  session: boolean;
  /** the task is working */
  working: boolean;
  /** an AI proposal is open */
  proposal: boolean;
}

const ACCEPT = /^(ja |ok |okay )?(übernehmen|übernimm|übernimm ihn|annehmen)( bitte)?$/;
const DISCARD = /^(nein )?(verwerfen|verwirf|verwirf ihn|ablehnen)( bitte)?$/;

/** In conversation an open proposal is accepted or discarded by voice; everything else is sent or dictated. */
export function routeHeard(text: string, ctx: HeardCtx): Heard {
  if (ctx.conversation && ctx.session) {
    const w = text.toLowerCase().replace(/[.!?,]/g, "").trim();
    if (ctx.proposal && ACCEPT.test(w)) return "accept";
    if (ctx.proposal && DISCARD.test(w)) return "discard";
    return "send";
  }
  return ctx.autoSend && ctx.session && !ctx.working ? "send" : "dictate";
}

/** Dictated text goes after what is already in the input field. */
export function appendDictation(old: string, text: string): string {
  return old.trim() ? `${old.trimEnd()} ${text}` : text;
}

/** Speech pause detection: the noise floor follows quiet input, speech counts in milliseconds. */
export interface Vad {
  noise: number;
  voiced: number;
  last: number;
  start: number;
}

export function vadStart(now: number): Vad {
  return { noise: 0.15, voiced: 0, last: now, start: now };
}

/** Milliseconds between two level readings. */
export const VAD_TICK = 50;
/** Speech needed before a pause can end the sentence. */
const VAD_SPEECH = 300;
/** Pause after speech that ends the sentence. */
const VAD_PAUSE = 1100;
/** Without speech the recording stops quietly after this. */
const VAD_SILENCE = 12000;

/** One level reading: `end` = the sentence is over, `abort` = nobody spoke, `go` = keep listening. Updates `v`. */
export function vadStep(v: Vad, level: number, now: number): "go" | "end" | "abort" {
  if (level < v.noise + 0.12) v.noise = v.noise * 0.96 + level * 0.04;
  if (level > Math.max(0.3, v.noise + 0.2)) {
    v.voiced += VAD_TICK;
    v.last = now;
  }
  if (v.voiced >= VAD_SPEECH && now - v.last > VAD_PAUSE) return "end";
  if (v.voiced < VAD_SPEECH && now - v.start > VAD_SILENCE) return "abort";
  return "go";
}

/** Releasing the mic button: a short press while recording latches, a hold ends the recording. */
export function micRelease(heldMs: number, recording: boolean, latched: boolean): "latch" | "release" | "keep" {
  if (latched) return "keep";
  return heldMs < HOLD_MS && recording ? "latch" : "release";
}
