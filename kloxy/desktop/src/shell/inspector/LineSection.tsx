// Section "Geometrie" of a single line: start, end, length and angle (read-only).

import type { InspectDetail } from "../../plant/ipc_structure";
import { NumBox } from "./inputs";
import { Pair, Sec } from "./layout";

export function LineSection({ line }: { line: NonNullable<InspectDetail["line"]> }) {
  return (
    <Sec id="geometry" title="Geometrie">
      <Pair label="Anfang">
        <NumBox prefix="X" label="X1" value={line.line[0]} disabled onCommit={() => undefined} />
        <NumBox prefix="Y" label="Y1" value={line.line[1]} disabled onCommit={() => undefined} />
      </Pair>
      <Pair label="Ende">
        <NumBox prefix="X" label="X2" value={line.line[2]} disabled onCommit={() => undefined} />
        <NumBox prefix="Y" label="Y2" value={line.line[3]} disabled onCommit={() => undefined} />
      </Pair>
      <Pair label="Strecke" tip="Länge und Winkel">
        <NumBox prefix="L" label="Länge" value={line.length} suffix="pt" decimals={1} disabled onCommit={() => undefined} />
        <NumBox prefix="∠" label="Winkel" value={line.angle} suffix="°" decimals={1} disabled onCommit={() => undefined} />
      </Pair>
    </Sec>
  );
}
