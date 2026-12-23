/** Pointer events and edit commands operate on one workspace, even across sheet tabs.
 * A move may replace only the last waiting move in its own view. */
export class DrawingQueue {
  private tail: Promise<void> = Promise.resolve();
  private waiting?: { view: object; discard: () => Promise<void>; run: () => Promise<void>; done: Promise<void> };

  run<T>(action: () => Promise<T>): Promise<T> {
    this.waiting = undefined;
    const result = this.tail.then(action);
    // Report failures to the caller, but keep later clicks and cancellation usable.
    this.tail = result.then(() => undefined, () => undefined);
    return result;
  }

  /** Drop only a trailing hover. Earlier moves may determine the next click's snap. */
  discardMove(view: object) {
    if (this.waiting?.view !== view) return;
    this.waiting.run = this.waiting.discard;
    this.waiting = undefined;
  }

  move(view: object, action: () => Promise<void>, discard: () => Promise<void> = async () => {}): Promise<void> {
    if (this.waiting?.view === view) {
      this.waiting.run = action;
      this.waiting.discard = discard;
      return this.waiting.done;
    }
    const job = { view, discard, run: action, done: this.tail };
    job.done = this.run(() => {
      if (this.waiting === job) this.waiting = undefined;
      return job.run();
    });
    this.waiting = job;
    return job.done;
  }
}

export const drawingQueue = new DrawingQueue();
