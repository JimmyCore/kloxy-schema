import { dropCommand, placeArg } from "../plcLogic";
import type { Payload } from "../drag";
import type { StationView } from "../ipc";
import { run } from "../store";

/** Drop: module on a slot or station, data point on a channel. */
export function onDrop(t: HTMLElement, p: Payload) {
  const { cmd, arg } = dropCommand(p, { drop: t.dataset.plcDrop, station: t.dataset.station, slot: t.dataset.slot, channel: t.dataset.channel });
  void run(cmd, arg);
}

/** Hangs a station, card overview or channel box on the pointer; the click into the sheet places the symbol. */
export function placeSymbol(st: StationView, slot?: number, channel?: string) {
  void run("plc.place", placeArg(st.id, slot, channel));
}
