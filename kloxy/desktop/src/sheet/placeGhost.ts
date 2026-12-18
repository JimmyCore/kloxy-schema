// Schattenbild des Symbol-Werkzeugs: die Zeichenliste des Symbols in der gewählten Stellung (gedreht, gespiegelt) vom Kern.
// Pro Stellung einmal geholt, nicht je Bewegung (der Plan der Vorschau kommt mit jeder Bewegung, das Bild nur beim Drehen).

import { desktopClient } from "../desktopClient";
import { decodePage, type Item } from "./decode";

const invoke = desktopClient<{
  "Response": ArrayBuffer | Uint8Array | number[];
}>();

const cache = new Map<string, Promise<Item[] | null>>();

export const ghostKey = (id: string, rot: number, mirror: boolean) => `${id}|${rot}|${mirror ? 1 : 0}`;

/** Zeichenliste des Symbols um den Einfügepunkt in der Stellung; `null`, wenn der Kern sie nicht liefert. */
export function loadPlaceGhost(id: string, rot: number, mirror: boolean): Promise<Item[] | null> {
  const key = ghostKey(id, rot, mirror);
  let p = cache.get(key);
  if (!p) {
    if (cache.size > 64) cache.clear();
    p = invoke("symbol", { id, rot, mirror })
      .then((r) => decodePage(r instanceof ArrayBuffer ? r : r instanceof Uint8Array ? (r.buffer.slice(r.byteOffset, r.byteOffset + r.byteLength) as ArrayBuffer) : new Uint8Array(r).buffer).items)
      .catch(() => null);
    cache.set(key, p);
  }
  return p;
}

/** Die Zeichenliste mit dem Kennzeichen der Vorschau statt „-?“ (einmal je Liste und Kennzeichen, nicht je Bild). */
export function withTag(items: Item[], tag: string): Item[] {
  if (!tag) return items;
  return items.map((it) => (it.k === 1 && it.text.trim() === "-?" ? { ...it, text: tag } : it));
}
