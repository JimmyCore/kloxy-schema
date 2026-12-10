// The groups of one ribbon tab: separated blocks of buttons with the title below.

import { HScroll } from "../HScroll";
import type { RibbonGroup, RibbonItem } from "../ribbonLayout";
import { groupsWatch } from "../ribbonLogic";
import { Big, IconBtn, Small } from "./Buttons";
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

export function Groups({ groups }: { groups: RibbonGroup[] }) {
  return (
    <HScroll className="sg-ribbon" trackClassName="sg-ribbon-track" label="Menüband" watch={groupsWatch(groups)} arrowSize={14} reset>
      {groups.map((g, i) => (
        <div key={g.label} style={{ display: "contents" }}>
          {i > 0 && <div className="sg-rsep" />}
          <div className="sg-rgroup">
            <div className="sg-rgroup-body">
              {g.items.map((it, k) => (
                <Item key={k} it={it} />
              ))}
            </div>
            <div className="sg-rgroup-label">{g.label}</div>
          </div>
        </div>
      ))}
    </HScroll>
  );
}
