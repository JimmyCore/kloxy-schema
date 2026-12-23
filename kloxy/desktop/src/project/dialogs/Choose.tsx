// Choice dialog: a list from the core (with optional search) of which one entry is picked.

import { useEffect, useState } from "react";
import { execKernel } from "../../commands/registry";
import { core } from "../../ipc";
import { useUi } from "../../state";
import { graphicFolders, LAYOUT_KEY, readLayout } from "../../symbols/personalLibraries";
import { close, Modal, Row } from "./common";

export function Choose() {
  const ch = useUi((s) => s.choice);
  const [q, setQ] = useState("");
  const [items, setItems] = useState<{ arg: string; label: string; hint: string }[]>([]);
  const [err, setErr] = useState("");
  const graphics = ch?.kind === "redraw";
  const lookup = graphics ? "" : q;
  useEffect(() => {
    if (!ch) return;
    let alive = true;
    setItems([]);
    setErr("");
    void core.choices(ch.kind, lookup).then((v) => {
      if (!alive) return;
      if (!graphics) return setItems(v);
      let folders: (arg: string) => string[] = () => [];
      try {
        folders = graphicFolders(readLayout(localStorage.getItem(LAYOUT_KEY)));
      } catch {
        setErr("Persönliche Ordner nicht lesbar. Verfügbare Quellen werden angezeigt.");
      }
      setItems(v.map((it) => ({ ...it, hint: [...folders(it.arg), it.hint].join(" · ") })));
    }).catch((e) => alive && setErr(String(e)));
    return () => {
      alive = false;
    };
  }, [ch, lookup, graphics]);
  if (!ch) return null;
  const terms = q.toLowerCase().split(/\s+/);
  const visible = graphics ? items.filter((it) => terms.every((term) => (it.label + " " + it.hint).toLowerCase().includes(term))) : items;
  const canChoose = visible.length > 0 && (!graphics || visible.length === 1);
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
    <Modal title={ch.title} action={() => canChoose && void pick(visible[0].arg)} actionLabel="Wählen" disabled={!canChoose} error={err} onClose={close}>
      {ch.search && <Row label="Suche"><input className="sg-input" autoFocus value={q} onChange={(e) => setQ(e.target.value)} aria-label="Suche" /></Row>}
      <div style={{ maxHeight: 320, overflow: "auto" }}>
        {visible.length === 0 && <div className="sg-muted" style={{ padding: "6px var(--form-pad)" }}>{ch.kind === "redraw" ? "Keine passende Grafik. Gerätenamen, Anschlüsse und aktivierte Bibliotheken prüfen." : "Keine Einträge."}</div>}
        {visible.map((it) => (
          <button key={it.arg} type="button" className="sg-mi" onClick={() => void pick(it.arg)}>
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
