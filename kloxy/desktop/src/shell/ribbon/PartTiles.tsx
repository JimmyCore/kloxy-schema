// Tiles of the parts bar: a standard part with its variant menu and a favourite symbol.

import { Star } from "@phosphor-icons/react";
import { command, runCommand } from "../../commands/registry";
import { store, useUi } from "../../state";
import { currentVariant, isArmed, isFav, isFavArmed, placeFav, placePart, placeTerminals, setFav, symbolName, usePartsRev, variantsOf, type Part } from "../../symbols/parts";
import { PartIcon } from "../../symbols/partIcons";
import { CmdIcon } from "../icons";
import { tip, variantChecked, variantTag } from "../ribbonLogic";
import { Caret, popStyle, useRibbonMenu, usePop } from "./popup";
import { Thumb } from "./Thumb";

/** Star in the menu: puts the symbol into the bar (as a favourite) or takes it out; the menu stays open. */
function StarBtn({ id }: { id: string }) {
  usePartsRev();
  const on = isFav(id);
  return (
    <button
      type="button"
      className={`sg-star${on ? " is-on" : ""}`}
      aria-label={on ? "Aus der Leiste" : "In die Leiste"}
      title={on ? "Aus der Leiste" : "In die Leiste"}
      onClick={(e) => {
        e.stopPropagation();
        void setFav(id, !on);
      }}
    >
      <Star size={14} weight={on ? "fill" : "regular"} />
    </button>
  );
}

function PartMenu({ p, at, onClose }: { p: Part; at: DOMRect; onClose: () => void }) {
  const menu = useRibbonMenu(onClose);
  const cur = currentVariant(p);
  const t = command("tool.terminal");
  return (
    <div className="sg-menu sg-pmenu" role="menu" data-ribbon-menu {...menu} style={popStyle(at)}>
      {p.terminal && (
        <>
          <div role="menuitem" className="sg-mi" style={{ cursor: "pointer" }} title={tip(t)} onClick={() => { onClose(); void placeTerminals(); }}>
            <CmdIcon id="tool.terminal" size={20} />
            <span>Klemmen auf Leitungen</span>
            <span className="sg-muted">X</span>
          </div>
          <div role="menuitem" className="sg-mi" style={{ cursor: "pointer" }} onClick={() => { onClose(); runCommand("tool.terminal"); }}>
            <span />
            <span>Andere Leiste …</span>
            <span />
          </div>
          <div role="separator" className="sg-msep" />
        </>
      )}
      {variantsOf(p).map((v) => (
        <div key={v} role="menuitemradio" aria-checked={variantChecked(!!p.terminal, v, cur)} className={`sg-mi${variantChecked(!!p.terminal, v, cur) ? " is-checked" : ""}`} style={{ cursor: "pointer" }} title={v} onClick={() => { onClose(); void placePart(p, v); }}>
          <Thumb id={v} size={24} />
          <span>{symbolName(v)}</span>
          <StarBtn id={v} />
        </div>
      ))}
    </div>
  );
}

export function PartTile({ p }: { p: Part }) {
  usePartsRev();
  useUi((s) => s.tool);
  const m = usePop();
  const sym = currentVariant(p);
  const on = isArmed(p) || (p.terminal && store.get().tool === "terminal");
  const name = p.terminal ? "Klemmen auf Leitungen" : symbolName(sym);
  // chosen variant as an abbreviation on the picture (3P, 3LN, -22E …), only when it differs from the default
  const tag = variantTag(!!p.terminal, sym, variantsOf(p)[0], name);
  return (
    <div data-ribbon-split className={`sg-rpart${on ? " is-active" : ""}`}>
      <button type="button" className="pic" aria-label={p.label} title={`${p.label}: ${name}\nPfeil: Varianten`} onClick={() => void (p.terminal ? placeTerminals() : placePart(p))}>
        <PartIcon id={p.id} />
        {tag && <span className="tag">{tag}</span>}
      </button>
      <button type="button" className="name" aria-haspopup="menu" aria-expanded={!!m.at} aria-label={`${p.label}: Varianten`} onClick={m.toggle}>
        <span>{p.label}</span>
        <Caret />
      </button>
      {m.at && <PartMenu p={p} at={m.at} onClose={m.close} />}
    </div>
  );
}

/** Favourite in the bar: picture from the library, name shortened (in full in the tooltip). */
export function FavTile({ id }: { id: string }) {
  usePartsRev();
  useUi((s) => s.tool);
  const name = symbolName(id);
  const on = isFavArmed(id);
  return (
    <div className={`sg-rpart is-fav${on ? " is-active" : ""}`}>
      <button type="button" className="pic" aria-label={name} title={`${name} (${id})`} onClick={() => void placeFav(id)}>
        <Thumb id={id} size={34} />
      </button>
      <button type="button" className="name" title={`${name} (${id})`} onClick={() => void placeFav(id)}>
        <span>{name}</span>
      </button>
    </div>
  );
}
