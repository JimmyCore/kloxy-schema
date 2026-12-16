// Who is signed in and the users of the company, as the core sends them (`kxcore::users`).

import { invoke } from "@tauri-apps/api/core";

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
  start: () => invoke<Start>("user_start"),
  current: () => invoke<SignedIn>("user_current"),
  /** `listed`: the account of the chosen entry, `null`: as a guest */
  choose: (listed: string | null) => invoke<SignedIn>("user_choose", { listed }),
  firstRun: (name: string, short: string) => invoke<SignedIn>("user_first_run", { name, short }),
  list: () => invoke<User[]>("users_list"),
  save: (list: User[]) => invoke<SignedIn>("users_save", { list }),
};
