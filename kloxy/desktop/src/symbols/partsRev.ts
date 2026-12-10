import { useSyncExternalStore } from "react";

const subs = new Set<() => void>();
let rev = 0;
export const emit = () => {
  rev++;
  subs.forEach((f) => f());
};

/** Redraw when a variant is chosen or a part is placed. */
export function usePartsRev(): number {
  return useSyncExternalStore(
    (f) => {
      subs.add(f);
      return () => subs.delete(f);
    },
    () => rev,
  );
}
