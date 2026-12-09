// What the pointer shows over the sheet: the snap note, the own crosshair and the Windows cursor.

import type { SheetController } from "./controller";
import { coreStale } from "./coreLink";
import { SNAP_LABEL, type SnapKind } from "./snapKind";

/** Kind and text of the snap point (from the core); `null` if there is none. */
export function snapInfoOf(c: SheetController): { kind: SnapKind; label: string } | null {
  if (c.altDown && c.snapPt && c.snapKind === "free") return { kind: "free", label: "Frei (Alt)" };
  if (!c.snapPt || !c.snapKind) return null;
  return { kind: c.snapKind, label: SNAP_LABEL[c.snapKind] };
}

/** Does the page show its own crosshair now (drawing tool, pointer over a page, the core answers)? */
export function crosshairShownAt(c: SheetController, now: number): boolean {
  return c.crosshair !== "aus" && c.tool !== "select" && c.inside && c.overPage >= 0 && !c.pan && !c.sim.active && !coreStale(c, now);
}

/** Cursor of the tool (reported by the core); over the page the crosshair replaces it. */
export function setBaseCursorOf(c: SheetController, cursor: string) {
  if (c.baseCursor === cursor) return;
  c.baseCursor = cursor;
  c.overDirty = true;
  c.kick();
}

/** Shows or hides the Windows pointer over the page: off only while the crosshair replaces it. */
export function updateCursorAt(c: SheetController, now: number) {
  if (c.pan) return;
  // there is no room beside the page: the preview reaches beyond, or a drawing tool stands beside every page
  const blocked = c.offSheet || (c.tool !== "select" && c.inside && c.overPage < 0 && !c.sim.active);
  const want = blocked ? "not-allowed" : c.crosshairShown(now) ? "none" : c.baseCursor;
  if (c.over.style.cursor !== want) c.over.style.cursor = want;
}
