// Choice dialog: a list from the core (with optional search) of which one entry is picked.

import { useEffect, useState } from "react";
import { execKernel } from "../../commands/registry";
import { core } from "../../ipc";
import { useUi } from "../../state";
import { close, Modal, Row } from "./common";

export function Choose() {
  const ch = useUi((s) => s.choice);
  const [q, setQ] = useState("");
  const [items, setItems] = useState<{ arg: string; label: string; hint: string }[]>([]);
  const [err, setErr] = useState("");
  useEffect(() => {
    if (!ch) return;
    let alive = true;
    void core.choices(ch.kind, q).then((v) => alive && setItems(v)).catch((e) => setErr(String(e)));
    return () => {
      alive = false;
    };
  }, [ch, q]);
  if (!ch) return null;
  const pick = async (arg: string) => {
    const r = await execKernel(ch.cmd, arg);
    if (!r.ok) return setErr(r.message);
    // one choice after the other until the list is empty
    if (ch.again) {
      const rest = await core.choices(ch.kind, q);
      setItems(rest);
      if (rest.length) return;
    }
    close();
  };
  return (
    <Modal title={ch.title} action={() => items[0] && void pick(items[0].arg)} actionLabel="Wählen" disabled={!items.length} error={err} onClose={close}>
      {ch.search && <Row label="Suche"><input className="sg-input" autoFocus value={q} onChange={(e) => setQ(e.target.value)} aria-label="Suche" /></Row>}
      <div style={{ maxHeight: 320, overflow: "auto" }}>
        {items.length === 0 && <div className="sg-muted" style={{ padding: "6px var(--form-pad)" }}>Keine Einträge.</div>}
        {items.map((it) => (
          <button key={it.arg} type="button" className="sg-mi" style={{ width: "100%", textAlign: "left", font: "inherit", color: "inherit", background: "transparent", border: 0 }} onClick={() => void pick(it.arg)}>
            {/* .sg-mi: column 1 is the icon column (20 px); name and hint belong together in the wide column */}
            <span aria-hidden="true" />
            <span>
              {it.label}
              {it.hint && <small>{it.hint}</small>}
            </span>
          </button>
        ))}
      </div>
    </Modal>
  );
}
