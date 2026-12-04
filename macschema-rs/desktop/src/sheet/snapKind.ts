// Art des Fangpunkts. Der Kern entscheidet und meldet sie mit jedem Fangpunkt (`InputOut.snap_kind`, siehe `mscore::draw::snap`);
// hier stehen nur die Namen und die Beschriftung am Zeiger. Wohin ein Klick fällt, bestimmt allein der Kern.

export type SnapKind = "pin" | "end" | "online" | "cross" | "track" | "grid" | "insert" | "free";

/** Text am Zeiger; Raster und frei bleiben ohne Text (ruhig). */
export const SNAP_LABEL: Record<SnapKind, string> = { pin: "Anschluss", end: "Endpunkt", online: "Auf Leitung", cross: "Schnittpunkt", track: "Spur", grid: "", insert: "Einfügepunkt", free: "" };
