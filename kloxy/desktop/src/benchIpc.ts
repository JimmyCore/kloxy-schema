// Calls of the benchmark mode (`bench.ts`); spread into `core` (ipc.ts) so the start code can use them too.

import { desktopClient } from "./desktopClient";

const invoke = desktopClient();

export const coreBench = {
  resources: (phase: string, page: number) => invoke("bench_resources", { phase, page }),
  benchTarget: (page: number) => invoke("bench_target", { page }),
  benchMode: () => invoke("bench_mode"),
  benchSave: (name: string, data: Uint8Array) => invoke("bench_save", data, { headers: { "x-name": name } }),
  benchLog: (line: string) => invoke("bench_log", { line }),
  benchDone: (report: string) => invoke("bench_done", { report }),
};
