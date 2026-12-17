// State of the device type tab: the type being edited, its check from the core, and the part being drawn.

import { useEffect, useState } from "react";
import { devType, type DeviceType, type DevTypeRow, type TypeView } from "../ipcDevType";
import { partFromDrawing } from "../devTypeLogic";
import type { Pin } from "../ipcLibrary";

/** The part of the open type whose symbol is on the drawing surface; `base`: the part when drawing began. */
export interface DrawPart {
  part: number;
  base: NonNullable<DeviceType["parts"]>[number];
  assigned: string[];
}

export function useDevType(library: string | null, run: (f: () => Promise<void>) => Promise<void>, setErr: (e: string) => void) {
  const [rows, setRows] = useState<DevTypeRow[]>([]);
  const [t, setT] = useState<DeviceType | null>(null);
  const [created, setCreated] = useState(false);
  const [dirty, setDirty] = useState(false);
  const [view, setView] = useState<TypeView | null>(null);
  const [drawPart, setDrawPart] = useState<DrawPart | null>(null);
  const [discard, setDiscard] = useState(false);

  const list = () =>
    devType
      .list()
      .then(setRows)
      .catch((e) => setErr(String(e)));
  // the check follows every change of the type
  useEffect(() => {
    if (!t) return setView(null);
    let active = true;
    const h = setTimeout(() => {
      devType
        .view(t, library)
        .then(v => { if (active) setView(v); })
        .catch(e => { if (active) setErr(String(e)); });
    }, 150);
    return () => { active = false; clearTimeout(h); };
  }, [t, library]);

  /** A change made in the tab. */
  const change = (next: DeviceType) => {
    setT(next);
    setDirty(true);
  };
  /** Opens another type; unsaved changes are discarded only on the second click. */
  const guard = () => {
    if (dirty && !discard) {
      setDiscard(true);
      setErr("Der Gerätetyp hat Änderungen, die nicht gespeichert sind. Nochmals wählen verwirft sie.");
      return false;
    }
    setDiscard(false);
    return true;
  };
  const open = (id: string) =>
    run(async () => {
      if (!guard()) return;
      setT(await devType.load(id));
      setCreated(false);
      setDirty(false);
      setDrawPart(null);
    });
  const create = (maker: string, typ: string, name: string) =>
    run(async () => {
      if (!guard()) return;
      setT(await devType.create(maker, typ, name));
      setCreated(true);
      setDirty(true);
      setDrawPart(null);
    });
  const fromArticle = (article: string) =>
    run(async () => {
      if (!guard() || !article.trim()) return;
      setT(await devType.fromArticle(article.trim()));
      setCreated(true);
      setDirty(true);
      setDrawPart(null);
    });
  const addPart = (symbol: string) =>
    run(async () => {
      if (!t || !symbol.trim()) return;
      const p = await devType.addPart(t, symbol.trim(), library);
      change({ ...t, parts: [...(t.parts ?? []), p] });
    });
  const save = () =>
    run(async () => {
      if (!t) return;
      const version = await devType.save(t, created);
      setT({ ...t, version });
      setCreated(false);
      setDirty(false);
      await list();
    });
  /** The pins on the drawing surface changed or a connection was assigned there: the drawn part follows. */
  const followDrawing = (pins: Pin[], assigned?: string[]) => {
    if (!t || !drawPart) return;
    const a = assigned ?? drawPart.assigned;
    if (assigned) setDrawPart({ ...drawPart, assigned });
    const part = partFromDrawing(
      drawPart.base,
      pins.map((p) => p.name),
      a,
    );
    const now = t.parts?.[drawPart.part];
    if (now && JSON.stringify(now) === JSON.stringify(part)) return;
    change({ ...t, parts: (t.parts ?? []).map((p, i) => (i === drawPart.part ? part : p)) });
  };

  return { rows, list, t, created, dirty, view, change, open, create, fromArticle, addPart, save, drawPart, setDrawPart, followDrawing };
}

export type DevTypeState = ReturnType<typeof useDevType>;
