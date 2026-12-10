// Placing parts: a click takes the symbol to the pointer; the button remembers the last chosen variant (like the split
// buttons in AutoCAD) and shows its image.

import { execKernel } from "../commands/registry";
import { core } from "../ipc";
import { store, view } from "../state";
import { type Part, variantsOf } from "./partSets";
import { emit } from "./partsRev";
import { loadSymbol } from "./SymbolPicker";

// Only what differs from the default (the symbol of the role) is remembered; the old key also held the old defaults
const KEY = "kloxy.parts.v2";
let last: Record<string, string> = read();
/** Part whose symbol is on the pointer now (only while the symbol tool runs) */
let armed = "";

function read(): Record<string, string> {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "{}") ?? {};
  } catch {
    return {};
  }
}

export function currentVariant(p: Part): string {
  const v = last[p.id];
  const vs = variantsOf(p);
  return v && vs.includes(v) ? v : vs[0];
}

/** Another symbol is on the pointer now (symbol explorer, picker at the cursor): no part button is pressed any more. */
export function disarmPart() {
  if (!armed) return;
  armed = "";
  emit();
}

export function isArmed(p: Part): boolean {
  return armed === p.id && store.get().tool === "place";
}

/** Put the symbol on the pointer (like a click in the symbol explorer). */
export async function placePart(p: Part, symId = currentVariant(p)) {
  const keep = symId === variantsOf(p)[0] ? undefined : symId;
  if (keep !== last[p.id]) {
    last = { ...last };
    if (keep) last[p.id] = keep;
    else delete last[p.id];
    try {
      localStorage.setItem(KEY, JSON.stringify(last));
    } catch {
      /* without storage the choice holds until restart */
    }
  }
  const r = await execKernel("tool.place", symId);
  armed = r.ok ? p.id : "";
  emit();
  if (r.ok) void loadSymbol(symId).then((d) => store.get().tool === "place" && view.sheet?.seedGhost(symId, d?.items ?? null));
}

/**
 * Terminals on wires: if there is a last chosen strip, it goes on without asking (one click);
 * otherwise the dialog asks for the strip.
 */
export async function placeTerminals() {
  try {
    const c = await core.choices("termstrip", "");
    const first = c[0];
    if (first && first.hint.startsWith("zuletzt")) {
      const r = await execKernel("tool.terminal", first.arg);
      if (r.ok) {
        armed = "";
        emit();
        return;
      }
    }
  } catch {
    /* the dialog is the fallback */
  }
  store.set({ dialog: "choose", choice: { title: "Klemmenleiste", cmd: "tool.terminal", kind: "termstrip", search: true } });
}

/** Put a favourite on the pointer. */
export async function placeFav(id: string) {
  const r = await execKernel("tool.place", id);
  armed = r.ok ? `f:${id}` : "";
  emit();
  if (r.ok) void loadSymbol(id).then((d) => store.get().tool === "place" && view.sheet?.seedGhost(id, d?.items ?? null));
}

export function isFavArmed(id: string): boolean {
  return armed === `f:${id}` && store.get().tool === "place";
}
