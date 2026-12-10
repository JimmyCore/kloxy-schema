// Section "Ausrichten": align and distribute the selected objects.

import { command, runCommand } from "../../commands/registry";
import { CmdIcon } from "../icons";
import { Field, IconSeg, Sec } from "./layout";

export function ArrangeSection({ units }: { units: number }) {
  const item = (id: string, off = false) => ({ key: id, tip: `${command(id).label}${off ? " (ab 3 Objekten)" : ""}`, icon: <CmdIcon id={id} />, off, run: () => runCommand(id) });
  return (
    <Sec id="arrange" title="Ausrichten">
      <Field label="Bündig">
        <IconSeg label="Bündig" items={["align.left", "align.hcenter", "align.right", "align.top", "align.vcenter", "align.bottom"].map((id) => item(id))} />
      </Field>
      <Field label="Verteilen">
        <IconSeg label="Verteilen" items={["align.hdist", "align.vdist"].map((id) => item(id, units < 3))} />
      </Field>
    </Sec>
  );
}
