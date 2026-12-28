// Command buttons of the ribbon: large with a name, small in a stack, small without a name (symbol grid).

import { command, runCommand } from "../../commands/registry";
import { CmdIcon } from "../icons";
import { MENUS } from "../ribbonLayout";
import { ribbonCaption, tip } from "../ribbonLogic";
import { MenuPop } from "./MenuPop";
import { Caret, usePop } from "./popup";

export function Big({ id, menu }: { id: string; menu?: boolean }) {
  const c = command(id);
  const on = !c.stage && c.on?.();
  const m = usePop();
  const ids = MENUS[id];
  if (menu && ids) {
    return (
      <div data-ribbon-split className={`sg-rbig is-split${on ? " is-active" : ""}${c.stage ? " is-disabled" : ""}`} title={tip(c)}>
        <button type="button" disabled={!!c.stage} aria-label={ribbonCaption(id, c.label)} onClick={() => runCommand(id)}>
          <CmdIcon id={id} size={19} />
        </button>
        <button type="button" aria-haspopup="menu" aria-expanded={!!m.at} aria-label={`${ribbonCaption(id, c.label)}: Varianten`} onClick={m.toggle}>
          <span>{ribbonCaption(id, c.label)}</span>
          <Caret />
        </button>
        {m.at && <MenuPop ids={ids} at={m.at} onClose={m.close} />}
      </div>
    );
  }
  return (
    <button type="button" aria-label={ribbonCaption(id, c.label)} className={`sg-rbig${on ? " is-active" : ""}${c.stage ? " is-disabled" : ""}`} disabled={!!c.stage} title={tip(c)} onClick={() => runCommand(id)}>
      <CmdIcon id={id} size={19} />
      <span>{ribbonCaption(id, c.label)}</span>
    </button>
  );
}

export function Small({ id }: { id: string }) {
  const c = command(id);
  const on = !c.stage && c.on?.();
  const m = usePop();
  const ids = MENUS[id];
  if (ids) {
    return (
      <div data-ribbon-split className={`sg-rsplit${on ? " is-active" : ""}`}>
        <button type="button" disabled={!!c.stage} aria-label={ribbonCaption(id, c.label)} className="sg-rsmall" title={tip(c)} onClick={() => runCommand(id)}>
          <CmdIcon id={id} size={14} />
          {ribbonCaption(id, c.label)}
        </button>
        <button type="button" className="sg-rsmall sg-rarrow" aria-haspopup="menu" aria-expanded={!!m.at} aria-label={`${ribbonCaption(id, c.label)}: Varianten`} onClick={m.toggle}>
          <Caret />
        </button>
        {m.at && <MenuPop ids={ids} at={m.at} onClose={m.close} />}
      </div>
    );
  }
  return (
    <button type="button" aria-label={ribbonCaption(id, c.label)} className={`sg-rsmall${on ? " is-active" : ""}`} disabled={!!c.stage} title={tip(c)} style={c.stage ? { color: "var(--ink-disabled)" } : undefined} onClick={() => runCommand(id)}>
      <CmdIcon id={id} size={14} />
      {ribbonCaption(id, c.label)}
    </button>
  );
}

/** Small button without a name (symbol grid); with variants a right click opens the menu. */
export function IconBtn({ id }: { id: string }) {
  const c = command(id);
  const on = !c.stage && c.on?.();
  const m = usePop();
  const ids = MENUS[id];
  return (
    <>
      <button
        type="button"
        data-ribbon-split
        className={`sg-ricon${on ? " is-active" : ""}${c.stage ? " is-disabled" : ""}`}
        aria-label={ribbonCaption(id, c.label)}
        disabled={!!c.stage}
        title={tip(c) + (ids ? "\nRechtsklick: Varianten" : "")}
        onClick={() => runCommand(id)}
        onContextMenu={(e) => {
          if (!ids) return;
          e.preventDefault();
          m.toggle(e);
        }}
      >
        <CmdIcon id={id} size={14} />
      </button>
      {m.at && ids && <MenuPop ids={ids} at={m.at} onClose={m.close} />}
    </>
  );
}
