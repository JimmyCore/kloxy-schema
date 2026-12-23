// Link from the sheet view to the core: the queue of inputs, one request at a time, and the watch on moves that stay unanswered.
// The counters (`moveSeq`, `answeredSeq`, `pendingSince`) are on the controller, the overlay and the cursor read them.

import { core, type InputEv, type InputOut } from "../ipc";
import type { SheetController } from "./controller";
import { drawingQueue } from "./inputQueue";
import { pushCapped } from "./types";

/** If the core does not answer a move for this long, the Windows pointer comes back (ms) */
export const STALE_MS = 250;

/** The core does not answer (no answer to a move for more than 250 ms). */
export function coreStale(c: SheetController, now: number): boolean {
  return c.pendingSince > 0 && c.answeredSeq !== c.moveSeq && now - c.pendingSince > STALE_MS;
}

export class InputLink {
  private generation = 0;
  private seqs = new WeakMap<InputEv, number>();
  private staleTimer = 0;

  constructor(private c: SheetController) {}

  /**
   * Moves are merged: never more than one request in flight, at most one waiting, the last move wins.
   * `stamp` is the time of the pointer event (for measuring pointer → overlay).
   */
  send(ev: InputEv, stamp?: number): Promise<void> {
    if (ev.kind === "escape" || ev.kind === "cancel") drawingQueue.discardMove(this);
    if (ev.kind === "escape" || ev.kind === "cancel" || ev.kind === "finish" || ev.kind === "double") this.generation++;
    const generation = this.generation;
    const run = () => this.deliver(ev, generation, stamp);
    if (ev.kind !== "move") return drawingQueue.run(run);
    this.noteMove(ev);
    return drawingQueue.move(this, run, async () => this.noteAnswer(ev));
  }

  private async deliver(ev: InputEv, generation: number, stamp = 0): Promise<void> {
    const c = this.c;
    const t = performance.now();
    c.perf.countIpc(t);
    let out: InputOut;
    try {
      out = await core.input(ev);
    } catch (e) {
      console.error("input", e);
      return;
    } finally {
      this.noteAnswer(ev);
    }
    pushCapped(c.metrics.rtt, performance.now() - t);
    pushCapped(c.metrics.coreUs, out.core_us);
    // A late preview must never resurrect a cancelled gesture. Keep actual edits and their revision.
    if (generation !== this.generation && (ev.kind === "move" || ev.kind === "dwell") && out.committed == null) return;
    c.pendingStamp = stamp;
    try {
      await c.apply(ev, out);
    } catch (e) {
      console.error("apply", e);
    } finally {
      if (generation !== this.generation && c.tool === "line") c.clearLinePreview();
    }
  }

  /** A move goes to the core: count it; if the answer stays out, the crosshair switches back to the Windows pointer after 250 ms. */
  private noteMove(ev: InputEv) {
    const c = this.c;
    this.seqs.set(ev, ++c.moveSeq);
    if (!c.pendingSince) c.pendingSince = performance.now();
    this.armStale(STALE_MS + 10);
  }

  /** After `ms` check whether the core still answers; if a partial answer came in between, again later (otherwise the Windows pointer would stay off). */
  private armStale(ms: number) {
    const c = this.c;
    if (this.staleTimer) return;
    this.staleTimer = window.setTimeout(() => {
      this.staleTimer = 0;
      if (c.answeredSeq === c.moveSeq) return;
      c.overDirty = true;
      c.kick();
      const wait = STALE_MS + 10 - (performance.now() - c.pendingSince);
      if (c.pendingSince > 0 && wait > 0) this.armStale(wait);
    }, ms);
  }

  private noteAnswer(ev: InputEv) {
    const c = this.c;
    const n = this.seqs.get(ev);
    if (n === undefined) return;
    c.answeredSeq = n;
    // the oldest unanswered moves are answered: what still waits is younger
    c.pendingSince = n === c.moveSeq ? 0 : performance.now();
  }
}
