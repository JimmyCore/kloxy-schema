import type { PlcSelection, StationView } from "../ipc";
import { usageTitle } from "../plcLogic";
import { plcStore, usePlc } from "../store";
import { Card } from "./Card";
import { Drawn } from "./Drawn";
import { placeSymbol } from "./plcActions";
import { SevIcon } from "./SevIcon";

export function Station({ st, box }: { st: StationView; box: PlcSelection | null }) {
  const sel = usePlc((s) => s.sel);
  const cards = st.slots.filter((s) => s.module);
  return (
    <div className={`sps-station${st.id === sel ? " is-selected" : ""}`} onClick={() => plcStore.set({ sel: st.id })}>
      <div className="sps-st" title={usageTitle(st)}>
        <span className="sg-mono sps-tag">{st.tag}</span>
        <span className="sg-mono sps-ell" title="CPU wechseln: im Schema das Symbol tauschen">
          {st.head.typ}
        </span>
        <span />
        <SevIcon s={st.state} />
        {!st.rio ? <Drawn at={st.drawn} label={`Station ${st.tag} zeichnen`} onPlace={() => placeSymbol(st)} /> : <span />}
        <span />
      </div>
      {st.rio ? <Card st={st} s={st.slots[0]} box={box} /> : cards.map((s) => <Card key={s.slot} st={st} s={s} box={box} />)}
    </div>
  );
}
