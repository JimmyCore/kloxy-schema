import { useState } from "react";
import { useUi } from "../../state";
import { RecentList } from "../../plant/StructurePanels";
import { Empty } from "./common";
import { PageList } from "./PageList";
import { PageMenu, type MenuAt } from "./PageMenu";

/** The "Blätter" tab with its row menu (right click on a sheet). */
export function PagesTab() {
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
      <PageList onMenu={setMenu} />
      {menu && <PageMenu at={menu} onClose={() => setMenu(null)} />}
    </>
  );
}
