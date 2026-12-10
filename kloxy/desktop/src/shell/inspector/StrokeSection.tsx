// Section "Darstellung": line width, type and colour, and the fill of shapes.

import type { InspectDetail } from "../../plant/ipc_structure";
import { NumBox } from "./inputs";
import { FILL_MODES, fillIsColor, fillModeOn, fmt, isCustomDash, styleArg } from "./inspectorLogic";
import { Field, Pair, Sec, Swatches } from "./layout";
import { run } from "./run";

export function StrokeSection({ d, sd }: { d: InspectDetail; sd: NonNullable<InspectDetail["stroke"]> }) {
  return (
    <Sec id="stroke" title="Darstellung">
      <Pair label="Stärke" tip="Linienstärke">
        <NumBox prefix="" label="Linienstärke" value={sd.lsize ?? 1} mixed={sd.lsize === null} min={0.25} max={10} step={0.05} decimals={2} suffix="pt" onCommit={(v) => run("obj.style", styleArg(d, "lsize", fmt(v, 2)))} />
      </Pair>
      <Field label="Linientyp">
        <select className="sg-input" aria-label="Linientyp" value={sd.lkind ?? ""} onChange={(e) => e.target.value && run("obj.style", styleArg(d, "lkind", e.target.value))}>
          {sd.lkind === null && <option value="">Gemischt</option>}
          {isCustomDash(sd.lkind, d.palette.dashes) && <option value={sd.lkind!}>Eigener Typ</option>}
          {d.palette.dashes.map(([code, name]) => (
            <option key={code} value={code}>{name}</option>
          ))}
        </select>
      </Field>
      <Field label="Farbe" tip="Aderfarbe / Linienfarbe">
        <Swatches label="Linienfarbe" colors={d.palette.colors} current={sd.lcolor} onPick={(c) => run("obj.style", styleArg(d, "lcolor", c))} />
      </Field>
      {sd.fill && (
        <>
          <Field label="Füllung">
            <div className="sg-seg" role="group" aria-label="Füllung">
              {FILL_MODES.map(([name, v]) => {
                const on = fillModeOn(v, sd.fkind);
                return (
                  <span key={v} role="button" className={`sg-toggle${on ? " is-on" : ""}`} aria-pressed={on} onClick={() => run("obj.style", styleArg(d, "fkind", v))}>
                    {name}
                  </span>
                );
              })}
            </div>
          </Field>
          {fillIsColor(sd.fkind) && (
            <Field label="Füllfarbe">
              <Swatches label="Füllfarbe" colors={d.palette.colors} current={sd.fcolor} onPick={(c) => run("obj.style", styleArg(d, "fcolor", c))} />
            </Field>
          )}
        </>
      )}
    </Sec>
  );
}
