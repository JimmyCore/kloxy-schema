import { representation } from "../explorerRows";
import { PREVIEW } from "./constants";
import { Thumb } from "./Thumb";
import type { Hover } from "./useHoverPreview";

/** The large preview of a symbol beside the list. */
export function Preview({ hover }: { hover: Hover }) {
  return (
    <div className="se-preview" style={{ top: hover.top, left: hover.left }} role="tooltip">
      <Thumb id={hover.e.sym.id} size={PREVIEW} />
      <div className="se-pv-name">{hover.e.sym.name || hover.e.sym.id}</div>
      <div className="se-pv-line">{hover.e.sym.meaning.title} · {representation(hover.e.sym)}</div>
      <div className="se-pv-line">
        <span className="sg-mono">{hover.e.sym.id}</span>
        {hover.e.sym.art && <span>{hover.e.sym.art}{hover.e.sym.letter ? ` ${hover.e.sym.letter}` : ""}</span>}
        <span>{hover.e.sym.pins === 1 ? "1 Anschluss" : `${hover.e.sym.pins} Anschlüsse`}</span>
      </div>
      <div className="se-pv-where">{hover.e.company && "Firma · "}{hover.e.where}</div>
      {hover.e.sym.shadowed && <div className="se-pv-line">Eigene Fassung · {hover.e.sym.shadowed}</div>}
    </div>
  );
}
