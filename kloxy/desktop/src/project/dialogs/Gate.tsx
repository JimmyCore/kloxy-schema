// Dialog "Prüftor": the check gate is red; going on needs a reason, which the report and the revision keep.

import { useState } from "react";
import { useUi } from "../../state";
import { close, Modal, Row } from "./common";

export function Gate() {
  const gate = useUi((s) => s.gate);
  const [reason, setReason] = useState("");
  const [err, setErr] = useState("");
  const go = async () => {
    if (!gate) return close();
    try {
      await gate.again(reason.trim());
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  return (
    <Modal title="Prüftor rot" hint={gate?.message} action={() => void go()} actionLabel="Trotzdem weiter" danger disabled={!reason.trim()} error={err} onClose={close}>
      <Row label="Begründung">
        <textarea className="sg-input" autoFocus rows={3} style={{ height: "auto", resize: "none", padding: "4px 8px" }} value={reason} aria-label="Begründung" onChange={(e) => setReason(e.target.value)} />
      </Row>
    </Modal>
  );
}
