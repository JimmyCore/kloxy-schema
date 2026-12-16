// Opening and closing the own windows, without the table of windows (so commands can open one without importing them all).

import { store } from "../../state";
import { popPanel, pushPanel } from "./stack";

/** Opens the window `name` on top of the one open, which stays below it. */
export const openPanel = (name: string) => store.set(pushPanel(store.get(), name));

/** Closes the window on top; the one it was opened from shows again. */
export const closePanel = () => store.set(popPanel(store.get()));
