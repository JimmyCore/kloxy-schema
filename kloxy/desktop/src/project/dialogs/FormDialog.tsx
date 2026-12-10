// Generic form dialog: the fields come from the command that opened it, the values go back as one argument.

import { useEffect, useState } from "react";
import { execKernel } from "../../commands/registry";
import { core } from "../../ipc";
import { useUi } from "../../state";
import { formArg, formValues } from "../pageDialogsLogic";
import { close, Modal, Row } from "./common";

export function FormDialog() {
  const spec = useUi((s) => s.form);
  const [vals, setVals] = useState<Record<string, string>>(() => formValues(spec?.fields ?? []));
  const [opts, setOpts] = useState<Record<string, string[]>>({});
  const [err, setErr] = useState("");
  useEffect(() => {
    for (const f of spec?.fields ?? []) {
      if (f.choices) void core.choices(f.choices).then((v) => setOpts((o) => ({ ...o, [f.key]: v.map((c) => c.arg) })));
    }
  }, [spec]);
  if (!spec) return null;
  const go = async () => {
    const r = await execKernel(spec.cmd, formArg(spec.fields, vals));
    if (!r.ok) return setErr(r.message);
    close();
  };
  return (
    <Modal title={spec.title} hint={spec.hint} action={() => void go()} actionLabel={spec.action} error={err} onClose={close}>
      {spec.fields.map((f) => (
        <Row key={f.key} label={f.label}>
          {f.kind === "check" ? (
            <input type="checkbox" checked={vals[f.key] === "ja"} onChange={(e) => setVals({ ...vals, [f.key]: e.target.checked ? "ja" : "" })} aria-label={f.label} />
          ) : f.kind === "select" ? (
            <select className="sg-input" value={vals[f.key] ?? ""} onChange={(e) => setVals({ ...vals, [f.key]: e.target.value })} aria-label={f.label}>
              {!f.options && <option value="">alle</option>}
              {(f.options ?? opts[f.key] ?? []).map((o) => (
                <option key={o} value={o}>{o}</option>
              ))}
            </select>
          ) : (
            <input className="sg-input" type={f.kind === "number" ? "number" : "text"} value={vals[f.key] ?? ""} onChange={(e) => setVals({ ...vals, [f.key]: e.target.value })} aria-label={f.label} />
          )}
        </Row>
      ))}
    </Modal>
  );
}
