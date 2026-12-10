// Section "Lage": position and size of the selection's outline.

import type { InspectDetail } from "../../plant/ipc_structure";
import { NumBox } from "./inputs";
import { positionArg, positionOf, sizeArg } from "./inspectorLogic";
import { Pair, Sec } from "./layout";
import { run } from "./run";

export function PositionSection({ d, bb }: { d: InspectDetail; bb: [number, number, number, number] }) {
  const { x, y } = positionOf(d);
  const setPos = (nx?: number, ny?: number) => {
    const arg = positionArg(d, nx, ny);
    if (arg !== null) run("obj.pos", arg);
  };
  return (
    <Sec id="position" title="Lage">
      <Pair label="Position">
        <NumBox prefix="X" label="X" value={x} onCommit={(v) => setPos(v, undefined)} />
        <NumBox prefix="Y" label="Y" value={y} onCommit={(v) => setPos(undefined, v)} />
      </Pair>
      {d.kind !== "point" &&
        (d.rect ? (
          <Pair label="Grösse">
            <NumBox prefix="B" label="Breite" value={d.rect[1][2]} min={1} onCommit={(v) => run("obj.size", sizeArg(d.rect![0], d.page, "b", v))} />
            <NumBox prefix="H" label="Höhe" value={d.rect[1][3]} min={1} onCommit={(v) => run("obj.size", sizeArg(d.rect![0], d.page, "h", v))} />
          </Pair>
        ) : (
          <Pair label="Grösse">
            <NumBox prefix="B" label="Breite" value={bb[2] - bb[0]} disabled onCommit={() => undefined} />
            <NumBox prefix="H" label="Höhe" value={bb[3] - bb[1]} disabled onCommit={() => undefined} />
          </Pair>
        ))}
    </Sec>
  );
}
