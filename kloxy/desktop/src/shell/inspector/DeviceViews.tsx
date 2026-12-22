// Views of a device in the inspector: its device type and options, where each of its connections is drawn (a click
// jumps there), a connection not drawn yet or a further one dragged onto the sheet as a device terminal, and for a loose
// part symbol the devices it can join. A PLC card shows its channels instead: terminals, channel row and boxes; a
// channel without a box is dragged onto the sheet.

import { HandGrabbing } from "@phosphor-icons/react";
import { useState } from "react";
import { execKernel } from "../../commands/registry";
import type { ViewsDetail } from "../../plant/ipc_structure";
import { showSymbol } from "../../plant/DeviceTree";
import { view } from "../../state";
import { dragToPlace } from "../../symbols/dragPlace";
import { loadSymbol } from "../../symbols/SymbolPicker";
import { connTip, linkTarget } from "./inspectorLogic";
import { Field, PagedRows, ReadRow, Sec } from "./layout";
import { run } from "./run";

/** A tag typed at a part symbol that names a device it can join links it there (one undo step); otherwise the
 * caller sets the text. Gives whether it linked. */
export function linkByTag(v: ViewsDetail | null | undefined, label: string, typed: string): boolean {
  const hit = linkTarget(v, label, typed);
  if (hit) run("dev.link", `geraet=${hit}`);
  return !!hit;
}

/** Arms the place tool for a device terminal of the selected device, named `pin`. */
async function armTerminal(v: ViewsDetail, pin: string) {
  await execKernel("dev.view", pin ? `anschluss=${pin}` : "");
  void loadSymbol(v.terminal).then((d) => view.sheet?.seedGhost(v.terminal, d?.items ?? null));
}

/** Arms the place tool with the box of a PLC channel; the click into the sheet places and links it. */
async function armChannel(c: ViewsDetail["channels"][number]) {
  await execKernel("plc.place", c.place);
  void loadSymbol(c.symbol).then((d) => view.sheet?.seedGhost(c.symbol, d?.items ?? null));
}

/** Where a connection is drawn: a click jumps there. */
function Places({ at }: { at: ViewsDetail["conns"][number]["at"] }) {
  return (
    <span className="sg-mono" style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
      {at.map((a) => (
        <button type="button" key={a.sym} disabled={a.here} className={a.here ? "sg-muted" : undefined} title={a.here ? "Dieses Symbol" : `Springen: ${a.label}`} onClick={() => !a.here && void showSymbol(a.page, a.sym)}>
          {a.label}
        </button>
      ))}
    </span>
  );
}

function CardChannels({ v }: { v: ViewsDetail }) {
  return (
    <Sec id="channels" title="Kanäle" count={v.channels.length}>
      <PagedRows rows={v.channels} label="Kanäle">{(c) => (
        <Field key={c.name} label={c.name} mono tip={`${c.kind}, Klemmen ${c.terminals}: Kanalzeile und Boxen`}>
          <div className="sg-pair">
            <Places at={c.at} />
            {c.at.length < 2 && (
              <button type="button" className="sg-btn sg-btn--icon" aria-label={`Box ${c.name} setzen`} title="Box aufs Blatt ziehen" onPointerDown={(e) => dragToPlace(e, () => armChannel(c))} onClick={() => void armChannel(c)}>
                <HandGrabbing size={14} />
              </button>
            )}
          </div>
        </Field>
      )}</PagedRows>
    </Sec>
  );
}

export function DeviceViews({ v }: { v: ViewsDetail }) {
  const [pin, setPin] = useState("");
  const name = pin.trim();
  const drawn = name ? v.conns.find((c) => c.name === name) : undefined;
  if (!v.tag) {
    if (!v.offer.length) return null;
    return (
      <Sec id="join" title="Gehört zu keinem Gerät">
        <div style={{ display: "flex", flexWrap: "wrap", gap: 4, padding: "4px 12px" }}>
          {v.offer.slice(0, 6).map((t) => (
            <button key={t} type="button" className="sg-btn sg-mono" title={`Mit ${t} verknüpfen`} onClick={() => run("dev.link", `geraet=${t}`)}>
              {t}
            </button>
          ))}
        </div>
      </Sec>
    );
  }
  if (v.channels?.length) return <CardChannels v={v} />;
  return (
    <Sec id="views" title="Ansichten" count={v.conns.length}>
      {v.device_type && <ReadRow label="Typ" value={v.device_type} />}
      {v.options.length > 0 && (
        <Field label="Optionen">
          <div className="sg-seg" role="group" aria-label="Optionen">
            {v.options.map((o) => (
              <button type="button" key={o.key} className={`sg-toggle${o.on ? " is-on" : ""}`} aria-pressed={o.on} onClick={() => run("dev.option", o.key)}>
                {o.label}
              </button>
            ))}
          </div>
        </Field>
      )}
      <PagedRows rows={v.conns} label="Anschlüsse">{(c) => (
        <Field key={c.name} label={c.name} mono tip={connTip(c)}>
          {c.at.length ? (
            <Places at={c.at} />
          ) : (
            <div className="sg-pair">
              <span className="sg-muted">{c.option || c.role}</span>
              <button type="button" className="sg-btn sg-btn--icon" aria-label={`Anschluss ${c.name} setzen`} title="Aufs Blatt ziehen" onPointerDown={(e) => dragToPlace(e, () => armTerminal(v, c.name))} onClick={() => void armTerminal(v, c.name)}>
                <HandGrabbing size={14} />
              </button>
            </div>
          )}
        </Field>
      )}</PagedRows>
      <Field label="Weiterer" tip="Anschluss eingeben und aufs Blatt ziehen (oder klicken, dann ins Blatt): eine Geräteklemme dieses Geräts">
        <div className="sg-pair">
          <input className="sg-input sg-mono" value={pin} placeholder="z. B. 14" spellCheck={false} aria-label="Weiterer Anschluss" onChange={(e) => setPin(e.target.value)} onKeyDown={(e) => e.key === "Enter" && void armTerminal(v, name)} />
          <button type="button" className="sg-btn" title={drawn ? `Anschluss ${name} ist schon auf ${drawn.at.map((a) => a.label).join(", ")}` : "Aufs Blatt ziehen"} onPointerDown={(e) => dragToPlace(e, () => armTerminal(v, name))} onClick={() => void armTerminal(v, name)}>
            <HandGrabbing size={14} /> {drawn ? "Nochmals" : "Setzen"}
          </button>
        </div>
      </Field>
    </Sec>
  );
}
