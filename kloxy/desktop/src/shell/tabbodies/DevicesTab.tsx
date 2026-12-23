import { useState } from "react";
import { useUi } from "../../state";
import { DeviceTree, ObjectList } from "../../plant/DeviceTree";
import { AksList } from "./AksList";
import { Empty } from "./common";

type DevView = "kennzeichen" | "aks" | "objekte";
const DEV_VIEWS: { id: DevView; label: string; tip: string }[] = [
  { id: "kennzeichen", label: "Kennzeichen", tip: "Gerätebaum nach Kennzeichen" },
  { id: "aks", label: "AKS", tip: "Navigator nach Anlage und AKS" },
  { id: "objekte", label: "Objekte", tip: "Objekte des Blatts nach Typ" },
];
let lastDevView: DevView = "kennzeichen";

/** The "Geräte" tab: device tree, AKS navigator and object list of the sheet. */
function DevicesTab() {
  const [v, setV] = useState<DevView>(lastDevView);
  const pick = (x: DevView) => {
    lastDevView = x;
    setV(x);
  };
  return (
    <>
      <div style={{ padding: "6px 12px 0" }}>
        <span className="sg-seg" role="group" aria-label="Ansicht">
          {DEV_VIEWS.map((x) => (
            <button type="button" id={`devices-${x.id}`} key={x.id} aria-pressed={x.id === v} title={x.tip} className={`sg-toggle${x.id === v ? " is-on" : ""}`} onClick={() => pick(x.id)}>
              {x.label}
            </button>
          ))}
        </span>
      </div>
      {v === "kennzeichen" ? <DeviceTree /> : v === "aks" ? <AksList /> : <ObjectList />}
    </>
  );
}

export function DevicesOrEmpty() {
  const open = useUi((s) => s.pages.length > 0);
  return open ? <DevicesTab /> : <Empty text="Kein Schema geöffnet." />;
}
