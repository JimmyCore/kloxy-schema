// presets one window hands to the next (read and cleared on opening)
let assignPreset: { ctrl: string; pin: string } | null = null;
let aggregatePreset: string | null = null;

export const setAssignPreset = (p: { ctrl: string; pin: string }) => {
  assignPreset = p;
};

export function takeAssignPreset() {
  const pre = assignPreset;
  assignPreset = null;
  return pre;
}

export const setAggregatePreset = (code: string) => {
  aggregatePreset = code;
};

export function takeAggregatePreset() {
  const pre = aggregatePreset;
  aggregatePreset = null;
  return pre;
}
