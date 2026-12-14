// Windows of the checks and the simulation: designation letters, company standard (rules), switching a schematic on and
// checking an area, revisions on the sheet (marks, side-by-side comparison) and the question when opening a released
// schematic. The domain logic is in the core (`kxcore::{checks, standard, sim, revview}`) and in `checkLogic.ts`; the
// windows themselves are one file each in `panels/`.

import { Eye, FilePdf, FileSvg, GitDiff, IdentificationBadge, ListChecks, Power, Scales, SelectionPlus, ShieldCheck } from "@phosphor-icons/react";
import { ICONS } from "../shell/icons";
import { DesignationsPanel } from "./panels/DesignationsPanel";
import { RevAskPanel } from "./panels/RevAskPanel";
import { RevComparePanel } from "./panels/RevComparePanel";
import { RevViewPanel } from "./panels/RevViewPanel";
import { SimPanel } from "./panels/SimPanel";
import { StandardRulesPanel } from "./panels/StandardRulesPanel";

export { DesignationsPanel, RevAskPanel, RevComparePanel, RevViewPanel, SimPanel, StandardRulesPanel };

// icons of the new commands (the table in icons.tsx does not know them)
Object.assign(ICONS, {
  "check.designations": IdentificationBadge,
  "proj.designations.apply": IdentificationBadge,
  "check.standard": ShieldCheck,
  "check.standard.rules": Scales,
  "check.texts": ListChecks,
  "check.pipes": ListChecks,
  "check.devices": ListChecks,
  "check.forms": ListChecks,
  "sim.toggle": Power,
  "sim.area": SelectionPlus,
  "sim.reset": Power,
  "rev.view": Eye,
  "rev.marks": Eye,
  "rev.compare": GitDiff,
  "out.revpdf": FilePdf,
  "out.svg": FileSvg,
});

export const CHECK_PANELS = {
  "check.designations": DesignationsPanel,
  "check.standard.rules": StandardRulesPanel,
  "sim.panel": SimPanel,
  "rev.view": RevViewPanel,
  "rev.compare": RevComparePanel,
  "rev.ask": RevAskPanel,
};
