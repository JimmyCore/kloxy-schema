import { useState } from "react";
import { useUi } from "../../state";
import { ProjectTree } from "../../project/ProjectTree";
import { RecentList } from "../../plant/StructurePanels";
import { Empty } from "./common";
import { PageMenu, type MenuAt } from "./PageMenu";

/** The "Projekt" tab: tree of sheets, plants and devices, with the sheet menu (right click on a sheet). */
export function ProjectTab() {
  const pages = useUi((s) => s.pages.length);
  const [menu, setMenu] = useState<MenuAt | null>(null);
  if (pages === 0)
    return (
      <>
        <Empty text="Kein Schema geöffnet." />
        <RecentList />
      </>
    );
  return (
    <>
      <ProjectTree onPageMenu={setMenu} />
      {menu && <PageMenu at={menu} onClose={() => setMenu(null)} />}
    </>
  );
}
