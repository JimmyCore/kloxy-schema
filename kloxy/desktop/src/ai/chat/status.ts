// Texts of the chat that need no React: cost line, short model name, effort names and the status line under the messages.

import type { AiSession } from "../../ipc";

/** Longest recording (core `voice::MAX_SECONDS`); after it the recording is ended and recognised. */
export const REC_MAX = 60;
/** From this many seconds left the status line shows the time limit note. */
export const REC_WARN = 10;

/** German names of the thinking levels. */
export const EFFORT_NAME: Record<string, string> = { low: "niedrig", medium: "mittel", high: "hoch", xhigh: "sehr hoch", max: "maximal" };

type Cost = Pick<AiSession, "tokens" | "cost" | "cost_unknown" | "limit">;

/** Tokens and cost of a task; empty before the first answer. */
export function money(s: Cost): string {
  if (!s.tokens[0] && !s.tokens[1]) return "";
  const t = s.tokens[0] + s.tokens[1];
  const tok = t >= 1000 ? `${(t / 1000).toFixed(1)}k Token` : `${t} Token`;
  if (s.cost_unknown) return s.cost > 0 ? `${tok}, mind. ${s.cost.toFixed(2)} $` : `${tok}, Kosten unbekannt`;
  return `${tok}, ca. ${s.cost.toFixed(2)} $`;
}

/** Short model name: without provider ("provider / model", older tasks "provider · model"), Claude ids as name with version («claude-haiku-5-5» → «Haiku 5.5»). */
export function shortModel(label: string): string {
  const i = Math.max(label.lastIndexOf(" / "), label.lastIndexOf(" · "));
  const id = i >= 0 ? label.slice(i + 3) : label;
  const m = /^claude-([a-z]+)-(\d+)-(\d+)/.exec(id);
  return m ? `${m[1][0].toUpperCase()}${m[1].slice(1)} ${m[2]}.${m[3]}` : id;
}

/** What the status line shows; the strongest state wins. */
export interface StatusInput {
  phase: "idle" | "recording" | "recognizing";
  secs: number;
  /** the recording runs without holding the button */
  latched: boolean;
  conversation: boolean;
  note: string;
  dragging: boolean;
  speaking: boolean;
  session: Cost | undefined;
}

export interface StatusLine {
  text: string;
  /** shown prominently (something is happening) */
  now: boolean;
  /** show the level meter */
  meter: boolean;
}

export function statusLine(i: StatusInput): StatusLine {
  if (i.phase === "recording") {
    const left = Math.ceil(REC_MAX - i.secs);
    const t = `${Math.floor(i.secs / 60)}:${String(Math.floor(i.secs % 60)).padStart(2, "0")}`;
    const hint = left <= REC_WARN ? `noch ${Math.max(left, 0)} s bis zum Zeitlimit` : i.latched ? (i.conversation ? "eine Pause beendet den Satz" : "Knopf erneut klicken zum Erkennen") : "loslassen zum Erkennen";
    return { text: `Aufnahme ${t}: ${hint}, Esc bricht ab`, now: true, meter: true };
  }
  if (i.phase === "recognizing") return { text: "Erkenne …", now: true, meter: false };
  if (i.note) return { text: i.note, now: true, meter: false };
  if (i.dragging) return { text: "Loslassen zum Anhängen …", now: true, meter: false };
  if (i.speaking) return { text: "Spricht, Esc oder Stopp unterbricht", now: true, meter: false };
  const m = i.session ? `${money(i.session)}${i.session.limit > 0 && money(i.session) ? ` von ${i.session.limit.toFixed(2)} $` : ""}` : "";
  return { text: m, now: false, meter: false };
}
