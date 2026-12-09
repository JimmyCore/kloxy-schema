// Queue of pointer and key events on their way to the core: while one is in flight, a new move replaces a waiting
// move, so the core never works through stale pointer positions; clicks and keys keep their order.

export function enqueue<T extends { kind: string }>(queue: T[], ev: T): void {
  const last = queue[queue.length - 1];
  if (ev.kind === "move" && last && last.kind === "move") queue[queue.length - 1] = ev;
  else queue.push(ev);
}
