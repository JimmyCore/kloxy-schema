// Suggestions in the composer: commands after "/" at the start, sheets after "@".

import type { AiMode } from "../../ipc";

export interface Suggestion {
  key: string;
  label: string;
  hint: string;
  /** replaces the word being typed */
  insert: string;
}

export const SLASH: { cmd: string; hint: string; mode?: AiMode }[] = [
  { cmd: "/neu", hint: "Neuer Auftrag für diesen Agenten" },
  { cmd: "/aufträge", hint: "Liste der Aufträge" },
  { cmd: "/fragen", mode: "fragen", hint: "Modus Fragen" },
  { cmd: "/planen", mode: "planen", hint: "Modus Planen" },
  { cmd: "/freigabe", mode: "freigabe", hint: "Modus Mit Freigabe" },
  { cmd: "/automatisch", mode: "automatisch", hint: "Modus Automatisch" },
  { cmd: "/kosten", hint: "Kosten und Grenze anzeigen" },
];

/** Suggestions for the word before the cursor: "/" at the start = commands, "@" = sheets. */
export function suggestionsFor(text: string, caret: number, pages: { num: number; title: string }[], modes?: AiMode[]): { from: number; items: Suggestion[] } | null {
  const before = text.slice(0, caret);
  const m = /(^|\s)([/@])([^\s]*)$/u.exec(before);
  if (!m) return null;
  const from = before.length - m[2].length - m[3].length;
  const q = m[3].toLowerCase();
  if (m[2] === "/") {
    if (from !== 0) return null;
    const items = SLASH.filter(c => (!c.mode || !modes || modes.includes(c.mode)) && c.cmd.slice(1).startsWith(q)).map((c) => ({ key: c.cmd, label: c.cmd, hint: c.hint, insert: c.cmd }));
    return items.length ? { from, items } : null;
  }
  const items = pages
    .filter((p) => !q || String(p.num).startsWith(q) || p.title.toLowerCase().includes(q))
    .slice(0, 8)
    .map((p) => ({ key: `p${p.num}`, label: `Blatt ${p.num}`, hint: p.title, insert: `Blatt ${p.num} ` }));
  return items.length ? { from, items } : null;
}

/** Anchor the suggestions to the input, with enough space for scrolling on either side. */
export function suggestionPlacement(anchor: { top: number; bottom: number; left: number; width: number }, width: number, height: number) {
  const above = anchor.top;
  const below = height - anchor.bottom;
  const up = above >= below;
  const size = Math.min(anchor.width, Math.max(0, width - 16));
  return {
    left: Math.max(8, Math.min(anchor.left, width - size - 8)),
    width: size,
    maxHeight: Math.max(0, Math.min(280, Math.max(above, below) - 14)),
    top: up ? "auto" : anchor.bottom + 6,
    bottom: up ? height - anchor.top + 6 : "auto",
  };
}
