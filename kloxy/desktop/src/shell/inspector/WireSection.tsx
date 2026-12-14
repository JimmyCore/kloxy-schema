// Section "Leiter" of selected wires in a kloxy project: the cable core the conductors run in (`-W1:3`), as in the
// connection list. EWF shows a core by its symbol on the wire, so there the section does not appear.

import { proj } from "../../project/ipc";
import { afterChange } from "../../project/projectUi";
import { store } from "../../state";
import type { InspectDetail } from "../../plant/ipc_structure";
import { TextBox } from "./inputs";
import { Sec } from "./layout";

export function WireSection({ d, core }: { d: InspectDetail; core: string }) {
  const set = (v: string) =>
    void proj
      .wireSetCore(d.page, d.sel, v.trim())
      .then(afterChange)
      .catch((e) => store.set({ message: String(e) }));
  return (
    <Sec id="wire" title="Leiter">
      <TextBox label="Ader" mono placeholder="-W1:3" value={core} onCommit={set} />
    </Sec>
  );
}
