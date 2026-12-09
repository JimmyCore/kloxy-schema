// Keyboard in the search field and in the list: the pure decision is `keyAction`, this runs it.

import type { KeyboardEvent, RefObject } from "react";
import type { ArtHit } from "../ipc";
import type { Row, SymEntry } from "../explorerRows";
import { keyAction, pageRows } from "../explorerState";
import { ROW } from "./constants";
import { releaseFocus } from "./focus";

export interface KeyCtx {
  rows: Row[];
  selIdx: number;
  q: string;
  height: number;
  input: RefObject<HTMLInputElement | null>;
  select: (i: number) => void;
  toggleFam: (key: string) => void;
  setNode: (key: string, open: boolean) => void;
  pick: (e: SymEntry) => void;
  placeArticle: (a: ArtHit) => void;
  changeQuery: (v: string) => void;
}

export function onExplorerKey(e: KeyboardEvent, c: KeyCtx) {
  const r = c.rows[c.selIdx];
  const act = keyAction(e.key, { rows: c.rows, selIdx: c.selIdx, inInput: e.target === c.input.current, hasQuery: !!c.q, page: pageRows(c.height, ROW), plain: !e.ctrlKey && !e.altKey && !e.metaKey });
  if (!act) return;
  if (act.t !== "focus") e.preventDefault();
  switch (act.t) {
    case "select":
      c.select(act.i);
      break;
    case "family":
      c.toggleFam(act.key);
      break;
    case "node":
      c.setNode(act.key, act.open);
      break;
    case "pick":
      if (r?.t === "sym") c.pick(r.e);
      break;
    case "article":
      if (r?.t === "article") c.placeArticle(r.a);
      break;
    case "clear":
      c.changeQuery("");
      break;
    case "release":
      releaseFocus();
      break;
    case "focus":
      // typing in the list continues in the search field
      c.input.current?.focus();
      break;
  }
}
