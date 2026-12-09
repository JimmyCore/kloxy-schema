// What the catalog window's views share: the fixed window size and the product states.

import type { Status } from "../ipc";

export const STATUSES: Status[] = ["draft", "released", "deprecated"];
export const WIN_W = 900;
export const WIN_H = 420;
