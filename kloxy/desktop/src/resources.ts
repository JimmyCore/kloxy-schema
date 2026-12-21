import { coreBench } from "./benchIpc";
import { core } from "./ipc";
import type { SheetController } from "./sheet";

type Sample = {
  ready: boolean; open: boolean; pages: number; openMs: number; agent: boolean;
  worker: { pending: number; active: number; limit: number };
  counts: { drawings: number; models: number; drawing_entries: number; drawing_limit: number; model_entries: number };
};
const frame = () => new Promise<number>(resolve => requestAnimationFrame(resolve));

function checkSample(s: Sample, closed: boolean) {
  const c = s.counts;
  if (s.open === closed || c.drawing_entries > c.drawing_limit || c.model_entries > s.pages || s.worker.pending > s.worker.limit || s.worker.active > 1)
    throw Error("Cache oder Worker ausserhalb der Grenze");
  if (closed && (c.drawing_entries || c.model_entries || s.worker.pending || s.worker.active)) throw Error("Arbeit nach Schliessen übrig");
}
export async function resources(ctl: SheetController, page: number) {
  const step = (phase: string) => coreBench.resources(phase, page) as Promise<Sample>;
  const start = await step("start");
  if (!start) return null;
  async function settled(closed = false) {
    const limit = performance.now() + 60000;
    do {
      await frame();
      const sample = await step("sample");
      if (sample.ready && !sample.worker.pending && !sample.worker.active) {
        checkSample(sample, closed);
        return sample;
      }
    } while (performance.now() < limit);
    throw Error("Worker nicht zur Ruhe gekommen");
  }
  await ctl.settle();
  const before = await settled();
  const from = performance.now();
  while (performance.now() - from < 1000) await frame();
  const idle = await settled();
  if (idle.counts.models !== before.counts.models || idle.counts.drawings !== before.counts.drawings) throw Error("Wiederaufbau im Leerlauf");
  const panStart = performance.now();
  const home = ctl.scrollY;
  for (let i = 0; i < 60; i++) {
    ctl.scrollY = home + Math.min(i, 59 - i) * 6;
    ctl.drawBase();
    await frame();
  }
  await ctl.settle();
  const panMs = performance.now() - panStart;
  const burst = await coreBench.resources("edits", page);
  const saveStart = performance.now();
  const saved = await core.exec("file.save");
  if (!saved.ok) throw Error(saved.message);
  const after = await settled();
  const saveMs = performance.now() - saveStart;
  const cycles = [];
  for (let i = 0; i < 10; i++) {
    await step("close");
    const closed = await settled(true);
    const opened = await step("open");
    checkSample(opened, false);
    cycles.push({ closed, opened, ready: await settled() });
  }
  await step("close");
  return { start, saveMs, panMs, before, idle, burst, after, cycles, closed: await settled(true) };
}
