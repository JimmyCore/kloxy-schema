// Nachrichten an die Ansicht eines gelösten Blatt-Fensters (shell/sheetWindows.ts → shell/SheetWindow.tsx) gehen als
// JSON über Tauri. JSON kennt kein `Set` (z. B. die neuen Objekte eines Vorschlags der KI): es reist als `{ $set: [...] }`
// und kommt wieder als `Set` an.

const isSetBox = (v: unknown): v is { $set: unknown[] } => !!v && typeof v === "object" && !Array.isArray(v) && Object.keys(v).length === 1 && Array.isArray((v as { $set?: unknown }).$set);

/** Für die Reise: jedes `Set` (auch verschachtelt) als `{ $set: [...] }`. */
export function pack<T>(v: T): unknown {
  return JSON.parse(JSON.stringify(v, (_k, x) => (x instanceof Set ? { $set: [...x] } : x)) ?? "null");
}

/** Nach der Reise: `{ $set: [...] }` wieder als `Set`. */
export function unpack<T>(v: unknown): T {
  const walk = (x: unknown): unknown => {
    if (isSetBox(x)) return new Set(x.$set.map(walk));
    if (Array.isArray(x)) return x.map(walk);
    if (x && typeof x === "object") return Object.fromEntries(Object.entries(x).map(([k, y]) => [k, walk(y)]));
    return x;
  };
  return walk(v) as T;
}
