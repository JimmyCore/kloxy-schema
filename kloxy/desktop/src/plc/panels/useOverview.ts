import { useEffect } from "react";
import { refresh, usePlc } from "../store";

/** Fetches the overview on opening and when the window gets the focus (detached windows, changes elsewhere). */
export function useOverview() {
  useEffect(() => {
    void refresh();
    const f = () => void refresh();
    window.addEventListener("focus", f);
    return () => window.removeEventListener("focus", f);
  }, []);
  return usePlc((s) => s.ov);
}
