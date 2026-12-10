// Calls of the benchmark mode (`bench.ts`); spread into `core` (ipc.ts) so the start code can use them too.

import { invoke } from "@tauri-apps/api/core";

export const coreBench = {
  benchTarget: (page: number) => invoke<[number, number] | null>("bench_target", { page }),
  benchMode: () => invoke<boolean>("bench_mode"),
  benchSave: (name: string, data: Uint8Array) => invoke<void>("bench_save", data, { headers: { "x-name": name } }),
  benchLog: (line: string) => invoke<void>("bench_log", { line }),
  benchDone: (report: string) => invoke<void>("bench_done", { report }),
};
