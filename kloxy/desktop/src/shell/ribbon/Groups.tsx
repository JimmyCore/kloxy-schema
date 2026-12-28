// The groups of one ribbon tab: separated blocks of buttons with the title below.

import { useLayoutEffect, useState, type MouseEvent } from "react";
import { HScroll } from "../HScroll";
import { MENUS, type RibbonGroup, type RibbonItem } from "../ribbonLayout";
import { compactCommands, groupsWatch, releasesFocus } from "../ribbonLogic";
import { Big, IconBtn, Small } from "./Buttons";
import { CmdIcon } from "../icons";
import { MenuPop } from "./MenuPop";
import { Caret, usePop } from "./popup";
import { Parts } from "./PartBar";

function Item({ it }: { it: RibbonItem }) {
  if ("big" in it) return <Big id={it.big} menu={it.menu} />;
  if ("parts" in it) return <Parts set={it.parts} />;
  if ("grid" in it)
    return (
      <div className="sg-rgrid">
        {it.grid.map((id) => (
          <IconBtn key={id} id={id} />
        ))}
      </div>
    );
  return (
    <div className="sg-rstack">
      {it.stack.map((id) => (
        <Small key={id} id={id} />
      ))}
    </div>
  );
}

/** After a mouse click on a command the sheet gets the keys again (Enter confirms a proposal, Esc drops it). */
function releaseFocus(e: MouseEvent<HTMLDivElement>) {
  const button = (e.target as HTMLElement).closest("button");
  if (button && releasesFocus(e.detail, button.hasAttribute("aria-haspopup"))) button.blur();
}

function Group({ group, narrow }: { group: RibbonGroup; narrow: boolean }) {
  const menu = usePop();
  const ids = narrow && compactCommands(group, MENUS);
  if (ids) return (
    <div className="sg-rgroup">
      <button type="button" className="sg-rbig sg-rcompact" aria-haspopup="menu" aria-expanded={!!menu.at} onClick={menu.toggle}>
        <CmdIcon id={ids[0]} size={19} />
        <span>{group.label} <Caret /></span>
      </button>
      {menu.at && <MenuPop ids={ids} at={menu.at} onClose={menu.close} />}
    </div>
  );
  return (
    <div className="sg-rgroup" role="group" aria-label={group.label}>
      <div className="sg-rgroup-body" onClick={releaseFocus}>
        {group.items.map((it, k) => <Item key={k} it={it} />)}
      </div>
      <div className="sg-rgroup-label">{group.label}</div>
    </div>
  );
}

export function Groups({ groups }: { groups: RibbonGroup[] }) {
  const [media] = useState(() => window.matchMedia("(max-width: 1279px)"));
  const [narrow, setNarrow] = useState(media.matches);
  useLayoutEffect(() => {
    const update = () => setNarrow(media.matches);
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [media]);
  return (
    <HScroll className="sg-ribbon" trackClassName="sg-ribbon-track" label="Menüband" watch={groupsWatch(groups) + narrow} arrowSize={14} reset>
      {groups.map((g, i) => (
        <div key={g.label} style={{ display: "contents" }}>
          {i > 0 && <div className="sg-rsep" />}
          <Group group={g} narrow={narrow} />
        </div>
      ))}
    </HScroll>
  );
}
