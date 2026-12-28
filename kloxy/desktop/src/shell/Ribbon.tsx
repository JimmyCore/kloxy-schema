// Tab row with the context tab, below it the ribbon (modelled on AutoCAD): dense groups, titles on a strip below, parts as
// symbols (one click places, the arrow picks the variant).

import { useLayoutEffect, useRef } from "react";
import { CaretDown, CaretUp, Cpu } from "@phosphor-icons/react";
import { runCommand } from "../commands/registry";
import { useSheetPref } from "../sheet";
import { store, useUi } from "../state";
import { HScroll } from "./HScroll";
import { tabs, sps } from "./ribbonLayout";
import { activeTabId, selectionLabel, SELECTION_GROUPS } from "./ribbonLogic";
import { Groups } from "./ribbon/Groups";
import "./ribbon.css";

export { brief } from "./ribbonLogic";
export { Thumb } from "./ribbon/Thumb";

export function Ribbon() {
  const tabId = useUi((s) => s.ribbonTab);
  const open = useUi((s) => s.ribbonOpen);
  const sel = useUi((s) => s.selection);
  const units = useUi((s) => s.selectionUnits);
  useUi((s) => s.paperDark); // redraw the switch in the ribbon
  useUi((s) => s.tagRule); // show "Nach Pfad" correctly after undo/redo too
  useSheetPref(); // the chosen sheet template in the drop-down menu
  useUi((s) => s.ready);
  useUi((s) => s.tool);
  useUi((s) => s.gridSnap);
  const showSel = sel > 0;
  const requested = activeTabId(tabId, showSel);
  const tab = requested === sps.id ? sps : tabs.find((t) => t.id === requested) ?? tabs.find((t) => t.id === "start")!;
  const activeTab = requested === "auswahl" ? requested : tab.id;
  const previous = useRef("start");
  useLayoutEffect(() => {
    if (tabId !== "auswahl") previous.current = tab.id;
    else if (!showSel) store.set({ ribbonTab: previous.current });
  }, [tabId, showSel, tab.id]);
  const pick = (id: string) => store.set({ ribbonTab: id, ribbonOpen: true });
  return (
    <>
      <div className="sg-rtabs" onClick={(e) => {
        if (e.detail > 0) (e.target as Element).closest("button")?.blur();
      }}>
        <HScroll className="sg-rtabs-scroll" trackClassName="sg-rtabs-track" role="tablist" label="Reiter des Menübands" cur='.sg-rtab[aria-selected="true"]' watch={`${showSel}:${activeTab}`}>
          {tabs.map((t) => (
            <button type="button" key={t.id} role="tab" tabIndex={t.id === activeTab || (activeTab === sps.id && t.id === "start") ? 0 : -1} aria-selected={t.id === activeTab} className={`sg-rtab${open && t.id === activeTab ? " is-active" : ""}`} onClick={() => pick(t.id)}>
              {t.label}
            </button>
          ))}
          {showSel && (
            <div className="sg-ctx">
              <span className="cap">Auswahl</span>
              <button type="button" role="tab" tabIndex={activeTab === "auswahl" ? 0 : -1} aria-selected={activeTab === "auswahl"} className={`sg-rtab${open && activeTab === "auswahl" ? " is-active" : ""}`} onClick={() => pick("auswahl")}>
                {selectionLabel(sel, units)}
              </button>
            </div>
          )}
        </HScroll>
        <button type="button" className="sg-sps-link" aria-pressed={open && activeTab === sps.id} title="SPS-Stationen und E/A-Belegung öffnen (Strg+3)" onClick={() => runCommand("ws.sps")}>
          <Cpu size={14} aria-hidden /> SPS / E/A
        </button>
        <button type="button" className="sg-btn sg-btn--icon sg-rcollapse" aria-label={open ? "Menüband einklappen (Strg+F1)" : "Menüband anzeigen (Strg+F1)"} title={open ? "Menüband einklappen (Strg+F1)" : "Menüband anzeigen (Strg+F1)"} onClick={() => runCommand("view.ribbon")}>
          {open ? <CaretUp size={12} /> : <CaretDown size={12} />}
        </button>
      </div>
      {open && <Groups key={activeTab} groups={activeTab === "auswahl" ? SELECTION_GROUPS : tab.groups} />}
    </>
  );
}
