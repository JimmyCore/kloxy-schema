import type { Dispatch, SetStateAction } from "react";
import { store } from "../../state";
import { symbolsIpc, type SymLists } from "../ipc";
import { setFavs } from "../parts";
import { mem } from "./memory";

/** Adds or removes a favorite (also shown in the parts bar). */
export function toggleFavorite(id: string, lists: SymLists, setLists: Dispatch<SetStateAction<SymLists>>) {
  const on = !lists.favs.some((f) => f.toUpperCase() === id.toUpperCase());
  void symbolsIpc
    .fav(id, on)
    .then((l) => {
      mem.lists = l;
      setLists(l);
      setFavs(l.favs);
      store.set({ message: on ? `Favorit (auch in der Bauteil-Leiste): ${id}` : `Kein Favorit mehr: ${id}` });
    })
    .catch((e) => store.set({ message: String(e) }));
}
