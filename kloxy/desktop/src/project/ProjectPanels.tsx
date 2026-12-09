// Windows of the project group: project data, company profile, translate, project settings. Each window is one file in
// `panels/`. The domain logic is in the core (`kxcore::projdata`) and in `projectLogic.ts`.

import { proj } from "./ipc";
import { savedCompanyDir } from "./projectUi";
import { CompanyPanel } from "./panels/CompanyPanel";
import { ProjectDataPanel } from "./panels/ProjectDataPanel";
import { ProjectSettingsPanel } from "./panels/ProjectSettingsPanel";
import { TranslatePanel } from "./panels/TranslatePanel";

export { CompanyPanel, ProjectDataPanel, ProjectSettingsPanel as SettingsPanel, TranslatePanel };


// The company folder is kept in the UI settings and handed to the core at start.
{
  const dir = savedCompanyDir();
  if (dir) void proj.companySetDir(dir).catch(() => undefined);
}
