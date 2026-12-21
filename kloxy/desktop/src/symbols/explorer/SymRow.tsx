import { CaretDown, CaretRight, Star } from "@phosphor-icons/react";
import type { CSSProperties, MouseEvent, PointerEvent } from "react";
import { representation, symbolCaption } from "../explorerRows";
import { Marked } from "./Marked";
import { THUMB } from "./constants";
import { Thumb } from "./Thumb";
import type { SymRowData } from "./types";

export function SymRow({ r, id, cls, style, selected, fav, q, onDown, onMenu, onEnter, onLeave, onToggleFam, onToggleFav }: {
  r: SymRowData;
  id: string;
  cls: string;
  style: CSSProperties;
  selected: boolean;
  fav: boolean;
  q: string;
  onDown: (e: PointerEvent) => void;
  onMenu: (e: MouseEvent) => void;
  onEnter: (e: PointerEvent<HTMLElement>) => void;
  onLeave: () => void;
  onToggleFam: () => void;
  onToggleFav: () => void;
}) {
  const s = r.e.sym;
  const detail = `${r.e.source} · ${representation(s)}`;
  const label = r.fam ? `${s.family_title}, ${r.fam.n} Varianten, ${s.variant}` : s.name || s.id;
  return (
    <div
      id={id}
      className={cls}
      style={style}
      role="treeitem"
      aria-level={r.depth + 1}
      aria-selected={selected}
      aria-label={`${label}, ${s.id}, ${detail}`}
      aria-expanded={r.fam ? r.fam.open : undefined}
      onPointerDown={onDown}
      onContextMenu={onMenu}
      onPointerEnter={onEnter}
      onPointerLeave={onLeave}
    >
      {r.fam ? (
        <button
          type="button"
          className="se-chev se-fam"
          aria-label={r.fam.open ? "Varianten zuklappen" : "Varianten zeigen"}
          title={r.fam.open ? "Varianten zuklappen" : `${r.fam.n} Varianten (beim Setzen wechselt Tab)`}
          onPointerDown={(e) => {
            e.stopPropagation();
            e.preventDefault();
            onToggleFam();
          }}
        >
          {r.fam.open ? <CaretDown size={12} /> : <CaretRight size={12} />}
        </button>
      ) : (
        <span className="se-chev" />
      )}
      <Thumb id={s.id} size={THUMB} />
      <span className="se-caption">
        <span className="se-name">
          {r.fam ? (
            <>
              <Marked text={s.family_title} q={q} /> <span className="se-variant"><Marked text={s.variant} q={q} /></span>
            </>
          ) : r.variant ? (
            <Marked text={s.variant || s.name || s.id} q={q} />
          ) : (
            <Marked text={s.name || s.id} q={q} />
          )}
        </span>
        <span className="se-detail">{symbolCaption(r.key, r.e)}</span>
      </span>
      {r.fam && <span className="se-count" title={`${r.fam.n} Varianten`}>{r.fam.n}</span>}
      {s.letter ? <span className="se-letter" title={s.art ? `${s.art}, Kennbuchstabe ${s.letter}` : `Kennbuchstabe ${s.letter}`}>{s.letter}</span> : s.art ? <span className="se-art">{s.art}</span> : null}
      <button
        type="button"
        className={`se-star${fav ? " is-on" : ""}`}
        aria-label={fav ? "Aus den Favoriten" : "Zu den Favoriten"}
        title={fav ? "Aus den Favoriten" : "Zu den Favoriten"}
        onPointerDown={(e) => e.stopPropagation()}
        onClick={(e) => {
          e.stopPropagation();
          onToggleFav();
        }}
      >
        <Star size={14} weight={fav ? "fill" : "regular"} />
      </button>
    </div>
  );
}
