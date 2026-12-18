// Who is signed in and the users of the company, as the core sends them (`kxcore::users`).

import { desktopClient } from "../desktopClient";

const invoke = desktopClient<{
  "Start": Start;
  "SignedIn": SignedIn;
  "User": User;
}>();

export type Role = "draw" | "standard" | "catalog" | "admin";

/** One person of the company. */
export interface User {
  /** the Windows login name */
  account: string;
  name: string;
  /** initials for revisions and title blocks */
  short: string;
  roles: Role[];
}

/** The person at the program. */
export interface SignedIn extends User {
  /** not in the company's list: draws only */
  guest: boolean;
  /** the company has no folder: nothing is kept, everything is allowed */
  alone: boolean;
}

/** What the start found for the Windows account. */
export type Start = { kind: "ready"; who: SignedIn } | { kind: "choose"; account: string; users: User[] } | { kind: "first_run"; account: string };

export const usersIpc = {
  start: () => invoke("user_start"),
  current: () => invoke("user_current"),
  /** `listed`: the account of the chosen entry, `null`: as a guest */
  choose: (listed: string | null) => invoke("user_choose", { listed }),
  firstRun: (name: string, short: string) => invoke("user_first_run", { name, short }),
  list: () => invoke("users_list"),
  save: (list: User[]) => invoke("users_save", { list }),
};
