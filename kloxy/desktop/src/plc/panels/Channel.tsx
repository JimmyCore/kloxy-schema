import type { ChannelView, PlcSelection, StationView } from "../ipc";
import { channelRole, channelTitle, configArg, linkArg } from "../plcLogic";
import { run } from "../store";
import { Drawn } from "./Drawn";
import { placeSymbol } from "./plcActions";
import { SevIcon } from "./SevIcon";

export function Channel({ st, slot, tag, c, box }: { st: StationView; slot: number; tag: string; c: ChannelView; box: PlcSelection | null }) {
  const u = c.uses[0];
  const terms = c.terminals.map((t) => t.id).join(", ");
  // only channels that fit the selected box (DI to inputs, DO to outputs) and are still free
  const { current, take } = channelRole(c, tag, box);
  const assign = () => void run("plc.link", linkArg(st.id, slot, c.name));
  return (
    <div
      className={`sps-ch${current ? " is-current" : ""}${take ? " is-target" : ""}`}
      data-plc-drop="channel"
      data-station={st.id}
      data-slot={slot}
      data-channel={c.name}
      data-kind={c.kind}
      title={channelTitle(c)}
      onClick={take ? assign : undefined}
    >
      <span className="sg-mono">{c.name}</span>
      <span className="sg-mono sg-muted sps-ell">{terms}</span>
      {c.options.length > 0 && !box ? (
        <select
          className="plc-select"
          aria-label={`Stellung ${c.name}`}
          value={c.setting ?? ""}
          onClick={(e) => e.stopPropagation()}
          onChange={(e) => void run("plc.config", configArg(st.id, slot, c.name, e.target.value))}
        >
          <option value="">–</option>
          {c.options.map((o) => (
            <option key={o.key} value={o.key} title={o.detail || undefined}>
              {o.key}
            </option>
          ))}
        </select>
      ) : (
        <span />
      )}
      <span className={`sps-ell${u ? " sg-mono" : " sg-muted"}`}>{u ? u.text || u.dp : ""}</span>
      <SevIcon s={c.state} />
      {c.drawn ? (
        <span className="sg-mono sg-muted sps-at">/{c.drawn}</span>
      ) : box ? (
        <span />
      ) : (
        <Drawn at="" label={`${c.name} zeichnen`} onPlace={() => placeSymbol(st, slot, c.name)} />
      )}
    </div>
  );
}
