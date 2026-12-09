import { CaretDown, CaretRight } from "@phosphor-icons/react";
import type { PlcSelection, SlotView, StationView } from "../ipc";
import { cardOpen, usedChannels } from "../plcLogic";
import { toggleOpen, usePlc } from "../store";
import { Channel } from "./Channel";
import { Drawn } from "./Drawn";
import { ModuleExtras } from "./ModuleExtras";
import { placeSymbol } from "./plcActions";
import { SevIcon } from "./SevIcon";

export function Card({ st, s, box }: { st: StationView; s: SlotView | undefined; box: PlcSelection | null }) {
  const key = `${st.id}:${s?.slot ?? 0}`;
  const toggled = usePlc((x) => x.open.has(key));
  const m = s?.module;
  if (!s || !m) return null;
  // a channel box is selected: show all channels, a click assigns
  const open = cardOpen(!!box, toggled);
  const used = usedChannels(m);
  return (
    <>
      <div className="sps-card" title={`${m.info.title}\nSteckplatz ${s.slot}${s.base != null ? `, Basisadresse ${s.base}` : ""}`} onClick={() => toggleOpen(key)}>
        {open ? <CaretDown size={12} /> : <CaretRight size={12} />}
        <span className="sg-mono sps-tag">{m.tag}</span>
        <span className="sps-ell">
          <span className="sg-mono">{m.info.typ}</span> <span className="sg-muted">{m.info.summary}</span>
        </span>
        {m.channels.length > 0 ? (
          <span className="sg-muted sps-count">
            {used}/{m.channels.length}
          </span>
        ) : (
          <span />
        )}
        <SevIcon s={s.state} />
        <Drawn at={m.drawn} label={`${m.tag} zeichnen`} onPlace={() => placeSymbol(st, s.slot)} />
        <span />
      </div>
      {open && !box && <ModuleExtras st={st} slot={s.slot} m={m} />}
      {open && m.channels.map((c) => <Channel key={c.name} st={st} slot={s.slot} tag={m.tag} c={c} box={box} />)}
    </>
  );
}
