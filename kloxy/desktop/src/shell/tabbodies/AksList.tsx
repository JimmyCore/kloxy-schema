import { useMemo } from "react";
import { useUi } from "../../state";
import { STATE_LABEL, StateIcon } from "../../project/ProjectTree";
import { groupByPlant, navKey, pagesLabel } from "../panelsLogic";
import { Empty, jump } from "./common";

/** Devices by AKS (navigator): per plant the devices and aggregates with state and sheets. */
export function AksList() {
  const nav = useUi((s) => s.nav);
  const groups = useMemo(() => groupByPlant(nav), [nav]);
  if (nav.length === 0) return <Empty text="Keine Geräte mit AKS" />;
  return (
    <>
      {groups.map(([anl, rows]) => (
        <div key={anl}>
          <div className="sg-group"><span>{anl ? `=${anl}` : "Ohne Anlage"}</span><span>{rows.length}</span></div>
          {rows.map((r) => (
            <div key={r.key} role="button" className="sg-row" title={`${r.key}, ${STATE_LABEL[r.state]}`} onClick={() => jump(r.electrical_pages[0] ?? r.principle_pages[0] ?? 0)}>
              <StateIcon state={r.state} />
              <span className="key">{navKey(r)}</span>
              <span className="label">{r.title}</span>
              <span className="end">{pagesLabel([...r.principle_pages, ...r.electrical_pages])}</span>
            </div>
          ))}
        </div>
      ))}
    </>
  );
}
