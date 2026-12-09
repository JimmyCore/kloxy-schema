import { execKernel } from "../../commands/registry";
import { useUi } from "../../state";
import { STATE_LABEL, StateIcon } from "../../project/ProjectTree";
import { navKey, navRows, navTarget, openCount, pagesLabel, startsChain } from "../panelsLogic";
import { Empty, jump } from "./common";

/** Device rows of the project. `mode` "elektro" = to place (open ones first), "prinzip" = aggregates with principle sheets. */
export function NavList({ mode }: { mode: "elektro" | "prinzip" }) {
  const nav = useUi((s) => s.nav);
  const devices = useUi((s) => s.fieldDevices);
  const tool = useUi((s) => s.tool);
  const rows = navRows(nav, mode);
  const open = openCount(nav);
  return (
    <>
      {rows.length === 0 ? (
        <Empty text={mode === "elektro" ? "Keine Geräte mit AKS und kein Anlagenmodell in diesem Schema. Zeilen entstehen, sobald Aggregate im Prinzipschema stehen oder Geräte ein AKS tragen." : "Dieses Schema hat noch kein Anlagenmodell. Aggregate entstehen im Prinzipschema oder mit der KI."} />
      ) : (
        <>
          <div className="sg-group"><span>{mode === "elektro" ? "Geräte" : "Aggregate"}</span><span>{mode === "elektro" ? `${open} offen` : rows.length}</span></div>
          {rows.map((r) => {
            // open in the principle schematic: a click starts the chain (click terminals, cable, device on the electrical sheet)
            const chain = startsChain(r, mode);
            return (
            <div key={r.key} role="button" className="sg-row" title={chain ? `${r.key}: im Stromlaufplan zeichnen, dann auf dem Elektroblatt klicken` : `${r.key}, ${STATE_LABEL[r.state]}`} onClick={() => (chain ? void execKernel("pr.chain", `aks=${r.aks}`) : jump(navTarget(r, mode)))}>
              <StateIcon state={r.state} />
              <span className="key">{navKey(r)}</span>
              <span className="label">{r.title}</span>
              <span className="end">{pagesLabel(mode === "elektro" ? r.electrical_pages : r.principle_pages)}</span>
            </div>
            );
          })}
        </>
      )}
      {mode === "elektro" && (
        <>
          <div className="sg-group" style={{ marginTop: 8 }}><span>Feldabgang setzen</span><span>{devices.length}</span></div>
          {devices.length === 0 && <Empty text="Keine Feldgeräte in den Bibliotheken." />}
          {devices.map((d) => (
            <div key={d.name} role="button" className={`sg-row${tool === "feeder" ? " is-hover" : ""}`} title={`${d.name}: Klemmen, Kabel und Gerät auf einer Klemmenlinie setzen`} onClick={() => void execKernel("tool.feeder", d.name)}>
              <span className="label">{d.name}</span>
              <span className="end">{d.pins} Anschl.</span>
            </div>
          ))}
        </>
      )}
    </>
  );
}
