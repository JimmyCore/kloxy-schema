// The small drawing next to a setting that changes how a sheet looks: fixed size, so the row does not change when the value does.

import { SAMPLE, type Drawing } from "./effectLogic";

export function SampleDrawing({ drawing, label }: { drawing: Drawing; label: string }) {
  const { width: w, height: h } = SAMPLE;
  return (
    <svg className="st-draw" width={w} height={h} viewBox={`0 0 ${w} ${h}`} role="img" aria-label={label}>
      <title>{label}</title>
      {drawing.lines.map((l, i) => (
        <line key={`l${i}`} className="d-line" x1={l[0]} y1={l[1]} x2={l[2]} y2={l[3]} strokeWidth={1} />
      ))}
      {drawing.wires.map((l, i) => (
        <line key={`w${i}`} className="d-wire" x1={l[0]} y1={l[1]} x2={l[2]} y2={l[3]} strokeWidth={drawing.stroke} />
      ))}
      {drawing.box && <rect className="d-box" x={drawing.box[0]} y={drawing.box[1]} width={drawing.box[2]} height={drawing.box[3]} strokeWidth={1} />}
      {drawing.crosses.map((c, i) => (
        <path key={`c${i}`} className="d-line" d={`M${c[0] - 2} ${c[1]}H${c[0] + 2}M${c[0]} ${c[1] - 2}V${c[1] + 2}`} strokeWidth={1} />
      ))}
      {drawing.dots.map((p, i) => (drawing.box ? <circle key={`d${i}`} className="d-pin" cx={p[0]} cy={p[1]} r={2} /> : <rect key={`d${i}`} className="d-mark" x={p[0] - 0.75} y={p[1] - 0.75} width={1.5} height={1.5} />))}
    </svg>
  );
}
