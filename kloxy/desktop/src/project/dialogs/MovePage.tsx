// Dialog "Blatt verschieben": a new number for a sheet.

import { useState } from "react";
import { applyPages } from "../../commands/open";
import { core } from "../../ipc";
import { useUi } from "../../state";
import { moveDisabled, num } from "../pageDialogsLogic";
import { close, Modal, Row } from "./common";

export function MovePage() {
  const from = useUi((s) => s.dialogPage);
  const [to, setTo] = useState(String(from));
  const [err, setErr] = useState("");
  const go = async () => {
    try {
      const r = await core.pageMove(from, num(to));
      applyPages(r.info, num(to), r.message);
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  return (
    <Modal title={`Blatt ${from} verschieben`} hint="Verweise, Lage-Angaben und Formularfelder werden angepasst." action={() => void go()} actionLabel="Verschieben" disabled={moveDisabled(to, from)} error={err} onClose={close}>
      <Row label="Neue Nummer"><input className="sg-input sg-mono" autoFocus value={to} onChange={(e) => setTo(e.target.value)} aria-label="Neue Nummer" /></Row>
    </Modal>
  );
}
