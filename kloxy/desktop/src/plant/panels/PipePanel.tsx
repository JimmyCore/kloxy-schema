import { useEffect, useState } from "react";
import { execKernel } from "../../commands/registry";
import { plant, type MediumInfo } from "../ipc_plant";
import { mediaGroups, pipeArg, sampleBorder } from "../ioLogic";
import { Modal, Row } from "../../project/PageDialogs";
import { closePanel } from "../../shell/panels/index";
import { msg } from "./ioCommands";
import { Section } from "./IoWin";

export function PipePanel() {
  const [media, setMedia] = useState<MediumInfo[] | null>(null);
  const [pick, setPick] = useState("");
  const [arrow, setArrow] = useState("");
  const [label, setLabel] = useState(false);
  const [err, setErr] = useState("");
  useEffect(() => {
    void plant.media().then(setMedia).catch((e) => setErr(msg(e)));
  }, []);
  const go = async (name = pick) => {
    const r = await execKernel("pr.pipe", pipeArg(name, arrow, label));
    if (!r.ok) return setErr(r.message);
    closePanel();
  };
  const groups = mediaGroups(media ?? []);
  const sample = (m: MediumInfo) => <span style={{ width: 28, flex: "none", borderTop: sampleBorder(m) }} aria-hidden />;
  return (
    <Modal title="Rohr zeichnen" hint="Medium wählen, dann Anfang und Ende klicken (Esc beendet)." action={() => void go()} actionLabel="Starten" error={err} onClose={closePanel}>
      <div style={{ maxHeight: 280, overflow: "auto" }}>
        <button type="button" className={`sg-mi${pick === "" ? " is-checked is-hover" : ""}`} style={{ width: "100%", textAlign: "left" }} onClick={() => { setPick(""); setLabel(false); setArrow(""); }} onDoubleClick={() => void go("")}>
          <span /><span>Gewöhnliche Leitung</span>
        </button>
        {groups.map((g) => (
          <div key={g}>
            <Section>{g}</Section>
            {media!.filter((m) => m.group === g).map((m) => (
              <button key={m.index} type="button" className={`sg-mi${pick === m.name ? " is-checked is-hover" : ""}`} style={{ width: "100%", textAlign: "left" }} onClick={() => setPick(m.name)} onDoubleClick={() => void go(m.name)}>
                {sample(m)}<span>{m.name}</span><small className="sg-mono">{m.short}</small>
              </button>
            ))}
          </div>
        ))}
      </div>
      <Row label="Fliesspfeil">
        <select className="sg-input" value={arrow} disabled={!pick} onChange={(e) => setArrow(e.target.value)} aria-label="Fliesspfeil">
          <option value="">Keiner</option>
          <option value="vor">Vorwärts (Anfang → Ende)</option>
          <option value="rueck">Rückwärts (Ende → Anfang)</option>
        </select>
      </Row>
      <Row label="Kürzel"><label className="sg-cb"><input type="checkbox" checked={label} disabled={!pick} onChange={(e) => setLabel(e.target.checked)} /> Kürzel des Mediums neben das Rohr schreiben</label></Row>
    </Modal>
  );
}
