// Dialog "Neuer Text": text and size of a new free text.

import { useState } from "react";
import { execKernel } from "../../commands/registry";
import { newTextInvalid, textArg, textSize } from "../pageDialogsLogic";
import { close, Modal, Row } from "./common";

export function NewText() {
  const [text, setText] = useState("");
  const [size, setSize] = useState("12");
  const sz = textSize(size);
  const bad = newTextInvalid(text, sz);
  const go = async () => {
    await execKernel("tool.text.commit", textArg(sz, text));
    close();
  };
  return (
    <Modal title="Neuer Text" hint="Umschalt+Enter: neue Zeile" action={() => void go()} actionLabel="Einfügen" disabled={bad} error="" onClose={close}>
      <Row label="Text">
        <textarea
          className="sg-input"
          autoFocus
          rows={3}
          style={{ height: "auto", resize: "none", padding: "4px 8px" }}
          value={text}
          aria-label="Text"
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && e.shiftKey) e.stopPropagation();
          }}
        />
      </Row>
      <Row label="Grösse (pt)"><input className="sg-input sg-mono" value={size} onChange={(e) => setSize(e.target.value)} aria-label="Grösse" /></Row>
    </Modal>
  );
}
