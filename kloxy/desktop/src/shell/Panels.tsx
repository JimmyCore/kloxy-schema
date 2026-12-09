// Contents of the tabs (sheets, devices, properties, AI, checks …) and the status bar. Where a tab sits is decided by the
// dock layout (dock/): left, right, bottom or in a detached window. What the core does not deliver yet is said by the
// empty state in one sentence. The row, sort and numbering logic is in `panelsLogic.ts`; the tabs themselves are one
// file each in `tabbodies/`.

import { ChatPanel } from "../ai/Chat";
import { Leitstand } from "../ai/Leitstand";
import { ArticlesTab } from "../catalog/Articles";
import { CheckTabBody, isCheckTab } from "../check/CheckTabs";
import { ListsTab } from "../lists/Lists";
import { PlcAssignTable, PlcCatalog, PlcDemands, PlcFindings, PlcStations } from "../plc/PlcPanels";
import { VersionsTab } from "../project/Versions";
import { SymbolExplorer } from "../symbols/SymbolExplorer";
import { Inspector } from "./Inspector";
import { ControllerList } from "./tabbodies/ControllerList";
import { DevicesOrEmpty } from "./tabbodies/DevicesTab";
import { Empty } from "./tabbodies/common";
import { IoTable } from "./tabbodies/IoTable";
import { NavList } from "./tabbodies/NavList";
import { PagesTab } from "./tabbodies/PagesTab";
import { ProblemList } from "./tabbodies/ProblemList";
import { ProjectTab } from "./tabbodies/ProjectTab";

/**
 * Content of a tab (ids in `dock/model.ts`). The tab can sit left, right, bottom or in a detached window; the content is
 * the same everywhere.
 */
export function TabBody({ id }: { id: string }) {
  switch (id) {
    case "projekt":
      return <ProjectTab />;
    case "blaetter":
      return <PagesTab />;
    case "geraete":
      return <DevicesOrEmpty />;
    case "platz":
      return <NavList mode="elektro" />;
    case "aggregate":
      return <NavList mode="prinzip" />;
    case "katalog":
      return <Empty text="Noch nicht verfügbar" />;
    case "module":
      return <ControllerList />;
    case "steuerung":
      return <PlcStations />;
    case "sps-katalog":
      return <PlcCatalog />;
    case "sps-belegung":
      return <PlcAssignTable />;
    case "sps-dp":
      return <PlcDemands />;
    case "sps-pruefen":
      return <PlcFindings />;
    case "symbole":
      return <SymbolExplorer />;
    case "inspektor":
      return <Inspector />;
    case "chat":
      return <ChatPanel />;
    case "pruefen":
      return <ProblemList />;
    case "dp":
      return <Empty text="Noch nicht verfügbar" />;
    case "ea":
      return <IoTable />;
    case "auftraege":
      return <Leitstand />;
    case "versionen":
      return <VersionsTab />;
    case "listen":
      return <ListsTab />;
    case "artikel":
      return <ArticlesTab />;
    default:
      return isCheckTab(id) ? <CheckTabBody id={id} /> : <Empty text="Diesen Reiter gibt es nicht mehr." />;
  }
}

export { TabCount } from "./tabbodies/TabCounts";

// Status bar: its own file (hover cards, settings per field)
export { StatusBar } from "./StatusBar";
