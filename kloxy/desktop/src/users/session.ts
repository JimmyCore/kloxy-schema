// Signing in: at start and when the company folder changes, the core decides by the Windows account; a choice or the
// first user of a company opens the sign-in dialog.

import { store } from "../state";
import { usersIpc, type SignedIn } from "./ipc";

/** Signs in for the company folder in use; asks in the dialog when the core cannot decide alone. */
export async function startSignIn() {
  try {
    const s = await usersIpc.start();
    if (s.kind === "ready") store.set({ user: s.who, signIn: null });
    else store.set({ signIn: s });
  } catch (e) {
    store.set({ message: `Anmeldung nicht möglich: ${e instanceof Error ? e.message : String(e)}` });
  }
}

/** Opens the dialog to sign in as another person of the company (or as a guest). */
export async function switchUser() {
  const who = store.get().user;
  const users = await usersIpc.list().catch(() => []);
  store.set({ signIn: { kind: "choose", account: who?.account ?? "", users } });
}

export const signedIn = (who: SignedIn) => store.set({ user: who, signIn: null });
