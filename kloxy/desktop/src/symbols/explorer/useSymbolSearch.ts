import { useEffect, useRef, useState } from "react";
import { store } from "../../state";
import { symbolsIpc, type ArtHit, type SymFound, type SymTree } from "../ipc";
import { words } from "../explorerRows";
import { ART_MAX, FIND_MAX } from "./constants";

/** Asks the core for symbol and article hits of the search text; only the answer to the last question counts. */
export function useSymbolSearch(q: string, workspace: string, tree: SymTree | null) {
  /** the core's hits for the search text (`null`: none yet) */
  const [found, setFound] = useState<SymFound[] | null>(null);
  /** articles for the search text */
  const [arts, setArts] = useState<ArtHit[]>([]);
  const seq = useRef(0);

  useEffect(() => {
    if (!words(q).length) {
      setFound(null);
      setArts([]);
      return;
    }
    const my = ++seq.current;
    symbolsIpc
      .find(q, workspace === "prinzip", FIND_MAX)
      .then((r) => my === seq.current && setFound(r))
      .catch((e) => my === seq.current && store.set({ message: String(e) }));
    // articles from two characters on (otherwise almost everything matches)
    if (q.trim().length < 2) setArts([]);
    else
      symbolsIpc
        .articles(q, ART_MAX)
        .then((r) => my === seq.current && setArts(r))
        .catch(() => my === seq.current && setArts([]));
  }, [q, workspace, tree]);

  return { found, arts };
}
