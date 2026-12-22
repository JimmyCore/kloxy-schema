// Dialog "Blätter entfernen": sheets by number or range; blocked while an AI proposal is open.

import { useState } from "react";
import { applyPages } from "../../commands/open";
import { core } from "../../ipc";
import { useUi } from "../../state";
import { parsePages, removeLabel, removeSummary, sheetAfterRemove, splitPages } from "../pageDialogsLogic";
import { close, Modal, Row } from "./common";

export function RemovePage() {
  const n = useUi((s) => s.dialogPage);
  const pages = useUi((s) => s.pages);
  const proposal = useUi((s) => s.ai?.proposal ?? null);
  const [spec, setSpec] = useState(String(n));
  const [err, setErr] = useState("");
  const list = parsePages(spec);
  const { known, missing } = splitPages(list, pages);
  const go = async () => {
    if (!known.length) return;
    try {
      const r = await core.pagesRemove(known);
      const next = sheetAfterRemove(r.info.pages, known[0]);
      applyPages(r.info, next, r.message);
      close();
    } catch (e) {
      setErr(String(e));
    }
  };
  const discard = async () => {
    try {
      if (!proposal) return;
      await core.aiDecide(proposal.revision, false);
      setErr("");
    } catch (e) {
      setErr(String(e));
    }
  };
  return (
    <Modal
      title="Blätter entfernen"
      hint="Verweise von und zu diesen Blättern werden gelöscht. Strg+Z holt sie zurück."
      action={() => void go()}
      actionLabel={removeLabel(known.length)}
      danger
      disabled={!known.length || !!proposal}
      error={proposal ? "Ein Vorschlag der KI ist offen: erst übernehmen oder verwerfen." : err}
      extra={proposal ? { label: "Vorschlag verwerfen", onClick: () => void discard() } : undefined}
      onClose={close}
    >
      <Row label="Blätter"><input className="sg-input sg-mono" autoFocus value={spec} onChange={(e) => setSpec(e.target.value)} aria-label="Blätter, z. B. 3, 140-142" placeholder="3, 140-142" /></Row>
      <div style={{ padding: "0 var(--form-pad)", minHeight: 18 }} className="sg-muted">
        {removeSummary(list, known, missing, pages)}
      </div>
    </Modal>
  );
}
