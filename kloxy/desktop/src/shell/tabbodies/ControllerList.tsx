import { useMemo } from "react";
import { store, useUi } from "../../state";
import { controllerCounts, countsLabel } from "../panelsLogic";
import { Empty } from "./common";

/** Controllers with their channels per kind. A click filters the I/O table. */
export function ControllerList() {
  const io = useUi((s) => s.io);
  const cur = useUi((s) => s.ioController);
  const list = useMemo(() => controllerCounts(io), [io]);
  if (list.length === 0) return <Empty text="Keine Steuergeräte" />;
  return (
    <>
      <div className="sg-group"><span>Steuergeräte</span><span>{list.length}</span></div>
      {list.map(([name, c]) => (
        <div key={name} role="button" className={`sg-row${cur === name ? " is-selected is-focus" : ""}`} onClick={() => store.set({ ioController: cur === name ? "" : name })} title={`${name}: Tabelle filtern`}>
          <span className="label sg-mono">{name}</span>
          <span className="end">{countsLabel(c)}</span>
        </div>
      ))}
    </>
  );
}
