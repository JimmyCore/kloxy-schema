import { execKernel } from "../../commands/registry";
import type { CommandOut } from "../../ipc";
import { refreshProject } from "../../project/sync";
import { view } from "../../state";
import { closePanel } from "../../shell/panels/index";

/** Runs a command, then reloads navigator, findings and the I/O list. */
export async function run(cmd: string, arg: string): Promise<CommandOut> {
  const r = await execKernel(cmd, arg);
  refreshProject();
  return r;
}

export const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

export const goPage = (p: number) => {
  view.sheet?.scrollToPage(p);
  closePanel();
};
