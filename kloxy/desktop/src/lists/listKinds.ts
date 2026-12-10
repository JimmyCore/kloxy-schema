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
  { id: "anlagen", title: "Anlagenliste" },
  { id: "inhalt", title: "Inhaltsverzeichnis" },
];

export const listTitle = (id: string) => LISTS.find((l) => l.id === id)?.title ?? id;

/** The list a click on «Liste» opens: the one of the current list sheet, else the one opened last, else the
 *  terminal plan. */
export function listFor(sheetKind: string | undefined, lastOpened: string | undefined): string {
  if (sheetKind && LISTS.some((l) => l.id === sheetKind)) return sheetKind;
  if (lastOpened && LISTS.some((l) => l.id === lastOpened)) return lastOpened;
  return "klemmen";
}
