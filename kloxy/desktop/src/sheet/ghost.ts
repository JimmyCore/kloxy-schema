// Ghost image of the symbol being placed: kept ready in the pose of the plan, shown ahead of the plan, and with the tag of the preview.

import type { PlacePlan } from "../ipc";
import type { SheetController } from "./controller";
import type { Item } from "./decode";
import { ghostKey, loadPlaceGhost, withTag } from "./placeGhost";

/** What the ghost image was made for: the key of the pose, the symbol id, and the tagged copy for the current tag. */
export class GhostMemo {
  key = "";
  id = "";
  tagged: { src: Item[]; tag: string; items: Item[] } | null = null;
}

export function setGhostView(c: SheetController, items: Item[] | null) {
  c.ghost = items;
  if (!items) {
    c.ghostMemo.key = "";
    c.ghostMemo.id = "";
  }
  c.overDirty = true;
  c.kick();
}

/** Symbol tool: keeps the ghost image ready in the plan's pose (reloads when rotated or mirrored). */
export function ensurePlaceGhostView(c: SheetController, p: PlacePlan) {
  const memo = c.ghostMemo;
  const key = ghostKey(p.id, p.rot, p.mirror);
  if (key === memo.key) return;
  // another symbol: the old ghost image does not stand under the new plan for a moment (rotated, the old image stays until the new one)
  if (memo.id !== p.id) {
    c.ghost = null;
    memo.tagged = null;
  }
  memo.key = key;
  memo.id = p.id;
  void loadPlaceGhost(p.id, p.rot, p.mirror).then((items) => {
    if (items && memo.key === key) c.setGhost(items);
  });
}

/**
 * Shows the ghost image of a just chosen symbol (unrotated) ahead while the core's plan is still missing. If the plan
 * already has the symbol in its pose (R pressed before this image arrived), its image stays.
 */
export function seedGhostView(c: SheetController, id: string, items: Item[] | null) {
  if (c.ghostMemo.key.startsWith(`${id}|`) || c.placePlan?.id === id) return;
  c.ghostMemo.id = id;
  c.setGhost(items);
}

/** Ghost image of the symbol tool with the tag of the preview (from the cache while nothing changes). */
export function placeGhostItemsOf(c: SheetController): Item[] | null {
  const g = c.ghost;
  const tag = c.placePlan?.tag ?? "";
  if (!g) return null;
  const memo = c.ghostMemo;
  if (memo.tagged?.src !== g || memo.tagged.tag !== tag) memo.tagged = { src: g, tag, items: withTag(g, tag) };
  return memo.tagged.items;
}
