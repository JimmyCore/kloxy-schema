import type { Command } from "../commands/registry";

type Entry = Pick<Command, "id" | "label" | "cmd" | "keys" | "alias" | "desc" | "stage" | "run">;
const names: Record<string, string> = {
  "file.new": "Schema erstellen", "file.open": "Schema öffnen", "edit.find": "Im Schema suchen",
  "ai.session": "Schema-Chat", "ai.overview": "Chatverlauf", "file.pdf": "Alle Blätter als PDF",
};

export function searchLabel(c: Pick<Entry, "id" | "label">) {
  return names[c.id] ?? c.label;
}

const shortcuts = ["file.open", "file.new", "edit.find", "ai.session", "file.pdf", "app.settings", "app.keys"];

function normalise(value: string) {
  return value.trim().toLowerCase().normalize("NFC").replace(/ä/g, "ae").replace(/ö/g, "oe").replace(/ü/g, "ue").replace(/ß/g, "ss");
}

/** Search human labels as well as command names, shortcuts and individual words. */
export function searchCommands<T extends Entry>(commands: readonly T[], query: string): T[] {
  const available = commands.filter(c => c.run && !c.stage);
  const q = normalise(query);
  if (!q) return shortcuts.flatMap(id => available.filter(c => c.id === id));
  const words = q.split(/\s+/);
  function score(c: T) {
    const cmd = normalise(c.cmd);
    const label = normalise(c.label);
    const name = normalise(searchLabel(c));
    if (normalise(c.alias ?? "") === q || cmd === q || label === q || name === q) return 0;
    if (label.startsWith(q) || name.startsWith(q)) return 1;
    if (cmd.startsWith(q)) return 2;
    if (label.includes(q) || cmd.includes(q)) return 3;
    const terms = label + " " + cmd + " " + name + " " + normalise(c.keys ?? "");
    if (words.every(w => terms.includes(w))) return 4;
    const all = terms + " " + normalise(c.desc ?? "");
    return q.length >= 3 && words.every(w => all.includes(w)) ? 5 : -1;
  }
  return available.map(c => ({ c, rank: score(c) })).filter(x => x.rank >= 0)
    .sort((a, b) => a.rank - b.rank).map(x => x.c);
}
