import { useEffect, useState } from "react";
import { plant, type IoOverview } from "../ipc_plant";
import { assignArg, channelOption, controllerOption, firstFreePin, initialChannel } from "../ioLogic";
import { Modal, Row } from "../../project/PageDialogs";
import { closePanel } from "../../shell/panels/index";
import { msg, run } from "./ioCommands";
import { takeAssignPreset } from "./presets";

export function AssignPanel() {
  const [ov, setOv] = useState<IoOverview | null>(null);
  const [ctrl, setCtrl] = useState("");
  const [pin, setPin] = useState("");
  const [dev, setDev] = useState("");
  const [dpin, setDpin] = useState("");
  const [err, setErr] = useState("");
  useEffect(() => {
    const pre = takeAssignPreset();
    void plant.ioOverview().then((o) => {
      setOv(o);
      const start = initialChannel(o.controllers, pre);
      setCtrl(start.ctrl);
      setPin(start.pin);
    }).catch((e) => setErr(msg(e)));
  }, []);
  const c = ov?.controllers.find((x) => x.tag === ctrl);
  const pick = (tag: string) => {
    setCtrl(tag);
    setPin(firstFreePin(ov?.controllers ?? [], tag));
  };
  const go = async () => {
    const r = await run("io.assign", assignArg(ctrl, pin, dev, dpin));
    if (!r.ok) return setErr(r.message);
    closePanel();
  };
  return (
    <Modal title="Kanal zuweisen" hint="Leitung vom freien Kanal zum Gerät auf demselben Blatt" action={() => void go()} actionLabel="Verbinden" disabled={!ctrl || !pin || !dev.trim()} error={err} onClose={closePanel}>
      <Row label="Steuergerät">
        <select className="sg-input" value={ctrl} onChange={(e) => pick(e.target.value)} aria-label="Steuergerät">
          {ov?.controllers.length === 0 && <option value="">Keines vorhanden</option>}
          {ov?.controllers.map((x) => (
            <option key={`${x.page}:${x.tag}`} value={x.tag}>{controllerOption(x)}</option>
          ))}
        </select>
      </Row>
      <Row label="Kanal">
        <select className="sg-input" value={pin} onChange={(e) => setPin(e.target.value)} aria-label="Kanal">
          {c?.channels.map((k) => (
            <option key={k.pin} value={k.pin} disabled={k.used}>{channelOption(k)}</option>
          ))}
        </select>
      </Row>
      <Row label="Gerät"><input className="sg-input sg-mono" autoFocus value={dev} placeholder="Kennzeichen, z. B. -B1" onChange={(e) => setDev(e.target.value)} aria-label="Gerätekennzeichen" /></Row>
      <Row label="Anschluss"><input className="sg-input sg-mono" value={dpin} placeholder="leer = der einzige freie" onChange={(e) => setDpin(e.target.value)} aria-label="Anschluss des Geräts" /></Row>
    </Modal>
  );
}
