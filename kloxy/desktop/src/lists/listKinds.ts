// The lists the grid opens: the definitions shipped with kloxy (`crates/kxdocs/src/lists/shipped.json`, checked by
// desktop/tests/gridLogic.test.ts), in the order of the menu. No imports, so `node --test` reads it.

export interface ListKind {
  id: string;
  title: string;
}

export const LISTS: ListKind[] = [
  { id: "klemmen", title: "Klemmenplan" },
  { id: "kabel", title: "Kabelliste" },
  { id: "adern", title: "Kabelliste (Adern)" },
  { id: "verbindungen", title: "Verbindungsliste" },
  { id: "geraete", title: "Geräteliste" },
  { id: "stueck", title: "Stückliste" },
  { id: "bauteile", title: "Bauteilliste" },
  { id: "eingabe", title: "E/A-Liste" },
  { id: "datenpunkte", title: "Datenpunktliste" },
  { id: "projektartikel", title: "Projektartikel" },
  { id: "anlagen", title: "Anlagenliste" },
  { id: "inhalt", title: "Inhaltsverzeichnis" },
];

/** The list the list editor opens with (empty: the first own list or a new one). */
export const editorTarget = { id: "" };

/** The lists of the company and the project the open schematic sees, besides the shipped ones (set by ownLists.ts). */
export const OWN_LISTS: ListKind[] = [];

/** Every list of the menu: the shipped ones (with the title a company or project gave them), then the own ones. */
export const allLists = (): ListKind[] => [...LISTS.map((l) => OWN_LISTS.find((o) => o.id === l.id) ?? l), ...OWN_LISTS.filter((o) => !LISTS.some((l) => l.id === o.id))];

export const listTitle = (id: string) => allLists().find((l) => l.id === id)?.title ?? id;

/** The list a click on «Liste» opens: the one of the current list sheet, else the one opened last, else the
 *  terminal plan. */
export function listFor(sheetKind: string | undefined, lastOpened: string | undefined): string {
  if (sheetKind && LISTS.some((l) => l.id === sheetKind)) return sheetKind;
  if (lastOpened && allLists().some((l) => l.id === lastOpened)) return lastOpened;
  return "klemmen";
}
