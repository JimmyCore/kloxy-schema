// PLC tabs: control (stations, slots, channels), PLC catalog (search and drag manufacturer modules), PLC data points
// (drag data points of the plant model onto channels, assign automatically), PLC check (findings).
// All writing goes through the core (`plc.*`): it rejects wrong assignments and says why. The argument strings and the
// filters are in `plcLogic.ts`; the tabs themselves are one file each in `panels/`.

import "./plc.css";

export { PlcAssignTable } from "./panels/PlcAssignTable";
export { PlcCatalog } from "./panels/PlcCatalog";
export { PlcDemands } from "./panels/PlcDemands";
export { PlcFindings } from "./panels/PlcFindings";
export { PlcStations } from "./panels/PlcStations";
