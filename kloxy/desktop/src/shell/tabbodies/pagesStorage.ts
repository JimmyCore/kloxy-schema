import type { FolderTree } from "../../settings/ipc";
import type { PageInfo } from "../../ipc";
import { parseCollapsed } from "../panelsLogic";

export type PagesView = "liste" | "ordner";
export const VIEW_KEY = "sg.pages.view";
export const COLLAPSED_KEY = "sg.pages.collapsed";
export const lsGet = (k: string): string | null => {
  try {
    return window.localStorage.getItem(k);
  } catch {
    return null;
  }
};
export const lsSet = (k: string, v: string) => {
  try {
    window.localStorage.setItem(k, v);
  } catch {
    /* without storage the view lasts for this session only */
  }
};

/** Collapsed folders (folder id), remembered across sessions. */
export const collapsed = new Set<number>(parseCollapsed(lsGet(COLLAPSED_KEY)));

/** Reuse the last tree across tab changes only for the same document and page snapshot. */
export const pagesMemo: { view: PagesView; folders?: { path: string; pages: PageInfo[]; tree: FolderTree } } = {
  view: lsGet(VIEW_KEY) === "ordner" ? "ordner" : "liste",
};
