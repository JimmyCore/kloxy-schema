// Dialog "Text ändern": edit a free text of the sheet.

import { useState } from "react";
import { execKernel } from "../../commands/registry";
import { useUi } from "../../state";
import { textArg } from "../pageDialogsLogic";
import { close, Modal, Row } from "./common";

export function EditText() {
  const e = useUi((s) => s.editText);
  const [text, setText] = useState(e?.text ?? "");
  const [err, setErr] = useState("");
  const go = async () => {
    if (!e) return;
    const r = await execKernel("text.set", textArg(e.idx, text));
    if (!r.ok) {
      setErr(r.message);
      return;
    }
    close();
  };
  return (
    <Modal title="Text ändern" hint="Mehrere Zeilen sind möglich; Umschalt+Enter macht eine neue Zeile." action={() => void go()} actionLabel="Übernehmen" disabled={!text.trim() || text === e?.text} error={err} onClose={close}>
      <Row label="Text">
        <textarea
          className="sg-input"
          autoFocus
          rows={3}
          style={{ height: "auto", resize: "none", padding: "4px 8px" }}
          value={text}
          aria-label="Text"
          onFocus={(ev) => ev.currentTarget.select()}
          onChange={(ev) => setText(ev.target.value)}
          onKeyDown={(ev) => {
            if (ev.key === "Enter" && ev.shiftKey) ev.stopPropagation();
          }}
        />
      </Row>
    </Modal>
  );
}
