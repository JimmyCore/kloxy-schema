import { Package } from "@phosphor-icons/react";
import type { CSSProperties } from "react";
import { articleTip } from "../explorerState";
import { Marked } from "./Marked";
import { THUMB } from "./constants";
import { Thumb } from "./Thumb";
import type { ArticleRowData } from "./types";

export function ArticleRow({ r, id, cls, style, selected, q, onPlace }: { r: ArticleRowData; id: string; cls: string; style: CSSProperties; selected: boolean; q: string; onPlace: () => void }) {
  const a = r.a;
  return (
    <div
      id={id}
      className={`${cls}${a.symbol ? "" : " is-off"}`}
      style={style}
      role="treeitem"
      aria-level={r.depth + 1}
      aria-selected={selected}
      aria-label={`Artikel ${a.maker} ${a.typ}`}
      title={articleTip(a)}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        onPlace();
      }}
    >
      <span className="se-chev" />
      {a.symbol ? <Thumb id={a.symbol} size={THUMB} /> : <Package size={THUMB - 4} aria-hidden="true" className="se-pkg" />}
      <span className="se-name">
        <Marked text={a.typ} q={q} /> <span className="se-variant"><Marked text={[a.maker, a.name].filter(Boolean).join(", ")} q={q} /></span>
      </span>
    </div>
  );
}
