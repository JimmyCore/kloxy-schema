// Signal „Symbole geändert“: Symbol-Explorer (Baum), Wähler und Schattenbild (Zeichenlisten) und Vorschaubilder halten
// die Bibliotheken zwischengespeichert. Nach Speichern, Ändern oder Löschen im Symbol-Editor, und wenn der Kern einen neuen
// Stand meldet (`SymLists.rev`), verwirft jeder seinen Speicher. Ohne Abhängigkeiten, damit es überall eingebunden werden kann.

const clears = new Set<() => void>();

/** `f` bei jeder Änderung an den Bibliotheken aufrufen; liefert die Abmeldung. In der Reihenfolge der Anmeldung. */
export function onSymbolsChanged(f: () => void): () => void {
  clears.add(f);
  return () => {
    clears.delete(f);
  };
}

/** Die Bibliotheken haben sich geändert: alle Zwischenspeicher verwerfen, offene Ansichten laden neu. */
export function symbolsChanged() {
  clears.forEach((f) => f());
}

let knownRev: number | null = null;

/** Stand der Bibliotheken aus dem Kern (`symbols_lists`): weicht er vom zuletzt gesehenen ab, gilt „Symbole geändert“. */
export function noteSymbolsRev(rev: number) {
  const changed = knownRev !== null && rev !== knownRev;
  knownRev = rev;
  if (changed) symbolsChanged();
}
