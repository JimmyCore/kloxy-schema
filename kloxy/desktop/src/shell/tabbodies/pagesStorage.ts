import type { FolderTree } from "../../settings/ipc";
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

/**
 * Remembered across sessions: the view. Last folder tree read: the folder view does not flash empty when the tab
 * switches. `treeSig` holds the sheet numbers `tree` belongs to: another project does not briefly show the old one's tree.
 */
export const pagesMemo: { view: PagesView; tree: FolderTree | null; treeSig: string } = {
  view: lsGet(VIEW_KEY) === "ordner" ? "ordner" : "liste",
  tree: null,
  treeSig: "",
};
