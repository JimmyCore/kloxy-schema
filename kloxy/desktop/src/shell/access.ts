import type { KeyboardEvent } from "react";

/** Use the ordinary click path. Nested controls keep their own keys. */
export function activateRow(event: KeyboardEvent<HTMLElement>) {
  if (event.defaultPrevented || event.target !== event.currentTarget || event.altKey || event.metaKey || event.ctrlKey || event.shiftKey) return;
  if (event.key !== "Enter" && event.key !== " ") return;
  event.preventDefault();
  if (!event.repeat) event.currentTarget.click();
}

export function cycleWorkspace(backwards: boolean) {
  const nodes = Array.from(document.querySelectorAll<HTMLElement>("[data-workspace-zone]"))
    .filter(node => node.getClientRects().length && !node.closest('[inert], [hidden], [aria-hidden="true"]'));
  if (!nodes.length) return false;
  const index = nodes.findIndex(node => node.contains(document.activeElement));
  const next = index < 0 ? (backwards ? nodes.length - 1 : 0) : (index + (backwards ? -1 : 1) + nodes.length) % nodes.length;
  nodes[next].focus();
  return document.activeElement === nodes[next];
}
