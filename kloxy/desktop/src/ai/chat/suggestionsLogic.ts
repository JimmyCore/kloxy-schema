// Suggestions in the composer: commands after "/" at the start, sheets after "@".

export interface Suggestion {
  key: string;
  label: string;
  hint: string;
  /** replaces the word being typed */
  insert: string;
}

export const SLASH: { cmd: string; hint: string }[] = [
  { cmd: "/neu", hint: "Neuer Auftrag für diesen Agenten" },
  { cmd: "/aufträge", hint: "Liste der Aufträge" },
  { cmd: "/fragen", hint: "Modus Fragen" },
  { cmd: "/planen", hint: "Modus Planen" },
  { cmd: "/freigabe", hint: "Modus Mit Freigabe" },
  { cmd: "/automatisch", hint: "Modus Automatisch" },
  { cmd: "/kosten", hint: "Kosten und Grenze anzeigen" },
];

/** Suggestions for the word before the cursor: "/" at the start = commands, "@" = sheets. */
export function suggestionsFor(text: string, caret: number, pages: { num: number; title: string }[]): { from: number; items: Suggestion[] } | null {
  const before = text.slice(0, caret);
  const m = /(^|\s)([/@])([^\s]*)$/u.exec(before);
  if (!m) return null;
  const from = before.length - m[2].length - m[3].length;
  const q = m[3].toLowerCase();
  if (m[2] === "/") {
    if (from !== 0) return null;
    const items = SLASH.filter((c) => c.cmd.slice(1).startsWith(q)).map((c) => ({ key: c.cmd, label: c.cmd, hint: c.hint, insert: c.cmd }));
    return items.length ? { from, items } : null;
  }
  const items = pages
    .filter((p) => !q || String(p.num).startsWith(q) || p.title.toLowerCase().includes(q))
    .slice(0, 8)
    .map((p) => ({ key: `p${p.num}`, label: `Blatt ${p.num}`, hint: p.title, insert: `Blatt ${p.num} ` }));
  return items.length ? { from, items } : null;
}
