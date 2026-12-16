// The open windows as a stack: the top one is `panel`, the ones it was opened from stay below it (`panelStack`), mounted
// and visible but inert. Closing the top one shows the one below again, with its state as it was.

export interface Panels {
  /** the window on top; `null`: none */
  panel: string | null;
  /** the windows below it, the lowest first */
  panelStack: string[];
}

/** Opens `name` on top of what is open. A window already open below comes back to the top: the ones above it close. */
export function pushPanel(s: Panels, name: string): Panels {
  if (s.panel === name) return { panel: s.panel, panelStack: s.panelStack };
  if (!s.panel) return { panel: name, panelStack: [] };
  const below = s.panelStack.indexOf(name);
  if (below >= 0) return { panel: name, panelStack: s.panelStack.slice(0, below) };
  return { panel: name, panelStack: [...s.panelStack, s.panel] };
}

/** Closes the top window; the one below it is on top again. */
export function popPanel(s: Panels): Panels {
  if (!s.panelStack.length) return { panel: null, panelStack: [] };
  return { panel: s.panelStack[s.panelStack.length - 1], panelStack: s.panelStack.slice(0, -1) };
}

/** Every open window in the order they are drawn: the lowest first, the top one last. */
export const layers = (s: Panels): string[] => (s.panel ? [...s.panelStack, s.panel] : []);
