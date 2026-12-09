import type { MouseEvent, PointerEvent, RefObject, UIEvent } from "react";
import type { ArtHit } from "../ipc";
import type { Row, SymEntry } from "../explorerRows";
import { ArticleRow } from "./ArticleRow";
import { ROW } from "./constants";
import { InfoRow } from "./InfoRow";
import { NodeRow } from "./NodeRow";
import { SymRow } from "./SymRow";
import type { NodeRowData, SymRowData } from "./types";

/** The virtual list: only the rows from `start` to `end` exist, each at its fixed position. */
export function ExplorerList({ list, rows, start, end, selIdx, favSet, q, onScroll, onPointerLeave, setSel, setNode, toggleFam, toggleFav, placeArticle, downOnSym, menuOnSym, menuOnNode, enterRow, hideHover }: {
  list: RefObject<HTMLDivElement | null>;
  rows: Row[];
  start: number;
  end: number;
  selIdx: number;
  favSet: Set<string>;
  q: string;
  onScroll: (e: UIEvent<HTMLDivElement>) => void;
  onPointerLeave: () => void;
  setSel: (key: string) => void;
  setNode: (key: string, open: boolean) => void;
  toggleFam: (key: string) => void;
  toggleFav: (id: string) => void;
  placeArticle: (a: ArtHit) => void;
  downOnSym: (e: PointerEvent, r: SymRowData) => void;
  menuOnSym: (e: MouseEvent, r: SymRowData) => void;
  menuOnNode: (e: MouseEvent, r: NodeRowData) => void;
  enterRow: (e: SymEntry, el: HTMLElement) => void;
  hideHover: () => void;
}) {
  return (
    <div
      ref={list}
      id="se-tree"
      className="se-list"
      role="tree"
      aria-label="Symbole"
      aria-activedescendant={selIdx >= 0 ? `se-r${selIdx}` : undefined}
      tabIndex={0}
      onScroll={onScroll}
      onPointerLeave={onPointerLeave}
    >
      <div style={{ height: rows.length * ROW, position: "relative" }}>
        {rows.slice(start, end).map((r, k) => {
          const i = start + k;
          const id = `se-r${i}`;
          const cls = `se-row se-${r.t}${i === selIdx ? " is-selected" : ""}${r.t === "node" && r.lib ? " is-lib" : ""}`;
          const style = { top: i * ROW, paddingLeft: 6 + r.depth * 14 };
          if (r.t === "info") return <InfoRow key={r.key} r={r} id={id} cls={cls} style={style} onSelect={() => setSel(r.key)} />;
          if (r.t === "article") {
            return (
              <ArticleRow
                key={r.key}
                r={r}
                id={id}
                cls={cls}
                style={style}
                selected={i === selIdx}
                q={q}
                onPlace={() => {
                  setSel(r.key);
                  placeArticle(r.a);
                }}
              />
            );
          }
          if (r.t === "node") {
            return (
              <NodeRow
                key={r.key}
                r={r}
                id={id}
                cls={cls}
                style={style}
                selected={i === selIdx}
                onToggle={() => {
                  setSel(r.key);
                  setNode(r.key, !r.open);
                }}
                onMenu={(e) => menuOnNode(e, r)}
              />
            );
          }
          return (
            <SymRow
              key={r.key}
              r={r}
              id={id}
              cls={cls}
              style={style}
              selected={i === selIdx}
              fav={favSet.has(r.e.sym.id.toUpperCase())}
              q={q}
              onDown={(e) => downOnSym(e, r)}
              onMenu={(e) => menuOnSym(e, r)}
              onEnter={(e) => enterRow(r.e, e.currentTarget)}
              onLeave={hideHover}
              onToggleFam={() => {
                setSel(r.key);
                toggleFam(r.fam!.key);
              }}
              onToggleFav={() => toggleFav(r.e.sym.id)}
            />
          );
        })}
      </div>
    </div>
  );
}
