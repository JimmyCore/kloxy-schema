// Dialog "Ungespeicherte Änderungen": save and go on, or discard.

import { useState } from "react";
import { clearUnsaved, unsavedAction } from "../../commands/open";
import { execKernel } from "../../commands/registry";
import { useUi } from "../../state";
import { close, Modal } from "./common";

export function Unsaved() {
  const name = useUi((s) => s.docName);
  const [err, setErr] = useState("");
  const run = async (discard: boolean) => {
    const f = unsavedAction();
    if (!f) return close();
    if (!discard) {
      const r = await execKernel("file.save");
      if (!r.ok) return setErr(r.message);
    }
    clearUnsaved();
    close();
    await f(discard);
  };
  return (
    <Modal title="Ungespeicherte Änderungen" hint={`In „${name}“ gibt es Änderungen, die noch nicht gespeichert sind.`} action={() => void run(false)} actionLabel="Speichern und weiter" error={err} onClose={() => { clearUnsaved(); close(); }} extra={{ label: "Verwerfen", danger: true, onClick: () => void run(true) }}>
      <div style={{ padding: "0 var(--form-pad)" }}>Soll vor dem Wechsel gespeichert werden? Beim Speichern entsteht einmalig eine Sicherungskopie des Originals.</div>
    </Modal>
  );
}
