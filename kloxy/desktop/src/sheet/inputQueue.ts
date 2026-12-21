/** Pointer events and edit commands operate on one workspace, even across sheet tabs.
 * A move may replace only the last waiting move in its own view. */
export class DrawingQueue {
  private tail: Promise<void> = Promise.resolve();
  private waiting?: { view: object; run: () => Promise<void>; done: Promise<void> };

  run<T>(action: () => Promise<T>): Promise<T> {
    this.waiting = undefined;
    const result = this.tail.then(action);
    // Report failures to the caller, but keep later clicks and cancellation usable.
    this.tail = result.then(() => undefined, () => undefined);
    return result;
  }

  move(view: object, action: () => Promise<void>): Promise<void> {
    if (this.waiting?.view === view) {
      this.waiting.run = action;
      return this.waiting.done;
    }
    const job = { view, run: action, done: this.tail };
    job.done = this.run(() => {
      if (this.waiting === job) this.waiting = undefined;
      return job.run();
    });
    this.waiting = job;
    return job.done;
  }
}

export const drawingQueue = new DrawingQueue();
