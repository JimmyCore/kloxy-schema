// The form of the selected step. The fields come from the parameters of the step kind (`kxcore::step_kinds`), each drawn by
// the control of the settings window for its kind of value; nothing about a single rule is written here.

import { useEffect, useState } from "react";
import { ValueControl } from "../../settings/valueControls";
import type { Param, Step, StepKind, StepView } from "../pipelineIpc";
import { fieldValue, originText, paramAsSetting, parseSheets, stepTitle, withField } from "../pipelineLogic";

interface Props {
  view: StepView;
  kind: StepKind | undefined;
  kinds: StepKind[];
  editable: boolean;
  onChange: (step: Step) => void;
}

function Field({ param, step, editable, onChange }: { param: Param; step: Step; editable: boolean; onChange: (s: Step) => void }) {
  const [why, setWhy] = useState("");
  useEffect(() => setWhy(""), [step.id, param.field]);
  const def = paramAsSetting(param, `pipeline.${param.field}`);
  const value = fieldValue(step, param.field);
  return (
    <div className="pl-field">
      <div className="pl-field-label" title={param.help}>
        {param.label}
      </div>
      <div className="pl-field-control">
        <ValueControl
          def={def}
          value={value}
          disabled={!editable}
          onChange={(v) => {
            if (param.kind.type !== "numbers") return onChange(withField(step, param.field, v));
            const p = parseSheets(String(v));
            setWhy(p.ok ? "" : p.why);
            if (p.ok) onChange(withField(step, param.field, p.value));
          }}
        />
        {why && <span className="st-why">{why}</span>}
      </div>
    </div>
  );
}

export function StepForm({ view, kind, kinds, editable, onChange }: Props) {
  const step: Step = { ...view.step, id: view.id };
  return (
    <div className="pl-form">
      <div className="pl-form-head" title={stepTitle(kinds, step)}>
        {stepTitle(kinds, step)}
      </div>
      <div className="pl-form-info" title={kind?.what}>
        {kind ? kind.what : ""}
      </div>
      <div className="pl-form-info" title={kind?.clause}>
        {kind?.clause ? `${kind.clause}` : ""}
      </div>
      <div className="pl-form-info">Herkunft: {originText(view.origin, view.overridden)}</div>
      <div className="pl-fields">
        {(kind?.params ?? []).map((p) => (
          <Field key={p.field} param={p} step={step} editable={editable} onChange={onChange} />
        ))}
      </div>
    </div>
  );
}
