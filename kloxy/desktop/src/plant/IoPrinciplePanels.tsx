// Windows for PLC I/O and the principle schematic: module, assign channel, I/O sheets, Excel, aggregate, reconciliation,
// data point, catalog and the medium choice of the pipe tool. Reading goes through `plant/ipc_plant.ts`, changing only
// through core commands (`execKernel("io.*" | "pr.*", "key=value;…")`); errors of the core show in the window and nothing
// changes then. The argument strings and validation are in `ioLogic.ts`; the windows themselves are one file each in
// `panels/`.

import { AggregatePanel } from "./panels/AggregatePanel";
import { AssignPanel } from "./panels/AssignPanel";
import { CatalogPanel } from "./panels/CatalogPanel";
import { DatapointPanel } from "./panels/DatapointPanel";
import { ExcelPanel } from "./panels/ExcelPanel";
import { ModulePanel } from "./panels/ModulePanel";
import { PipePanel } from "./panels/PipePanel";
import { ReconcilePanel } from "./panels/ReconcilePanel";
import { SheetsPanel } from "./panels/SheetsPanel";

export const IO_PRINCIPLE_PANELS = {
  "io.module": ModulePanel,
  "io.assign": AssignPanel,
  "io.sheets": SheetsPanel,
  "io.excel": ExcelPanel,
  "pr.aggregate": AggregatePanel,
  "pr.reconcile": ReconcilePanel,
  "pr.datapoint": DatapointPanel,
  "pr.catalog": CatalogPanel,
  "pr.pipe": PipePanel,
};
