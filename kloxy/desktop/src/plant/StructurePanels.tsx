// Windows for plant and sheet: new plant, change plant/place, levels (== ++), sheet properties, recently opened projects.
// The domain logic is in the core (`kxcore::structure`); here are only input and display.

import { Buildings, ClockCounterClockwise, FileArrowDown, Sliders, TreeStructure } from "@phosphor-icons/react";
import { ICONS } from "../shell/icons";
import { ChangePlantPanel } from "./structure/ChangePlantPanel";
import { LevelsPanel } from "./structure/LevelsPanel";
import { NewPlantPanel } from "./structure/NewPlantPanel";
import { PagePropsPanel } from "./structure/PagePropsPanel";
import { RecentPanel } from "./structure/Recent";

// icons of the new commands (the table in icons.tsx does not know them)
Object.assign(ICONS, { "proj.plant.new": Buildings, "proj.plant.change": Buildings, "proj.levels": TreeStructure, "sheet.props": Sliders, "sheet.template": FileArrowDown, "file.recent": ClockCounterClockwise });

export { ChangePlantPanel, LevelsPanel, NewPlantPanel, PagePropsPanel, RecentPanel };
export { RecentList } from "./structure/Recent";
export { openCurrentPageProps, openPageProps, savePageTemplate } from "./structure/pageActions";

export const STRUCTURE_PANELS = { "proj.plant.new": NewPlantPanel, "proj.plant.change": ChangePlantPanel, "proj.levels": LevelsPanel, "sheet.props": PagePropsPanel, "file.recent": RecentPanel };
