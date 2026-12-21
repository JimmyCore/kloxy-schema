/** The document may change in another window while the exit question is open. */
interface Snapshot {
  path: string | null;
  gen: number;
  flags: { dirty: boolean };
}

interface ExitActions {
  read: () => Promise<Snapshot>;
  choose: () => Promise<string>;
  save: () => Promise<{ ok: boolean; message: string }>;
}

/** Fail closed on a stale decision or failed save. Only an explicit No discards changes. */
export async function confirmExit({ read, choose, save }: ExitActions): Promise<boolean> {
  const before = await read();
  if (!before.flags.dirty) return true;
  const choice = await choose();
  if (choice !== "Yes" && choice !== "No") return false;
  const current = await read();
  if (current.path !== before.path || current.gen !== before.gen) {
    throw new Error("Das Schema wurde inzwischen geändert. Bitte erneut schliessen.");
  }
  if (choice === "No" || !current.flags.dirty) return true;
  const result = await save();
  if (!result.ok) throw new Error(result.message);
  const after = await read();
  if (after.path !== before.path || after.flags.dirty) {
    throw new Error("Es gibt noch ungespeicherte Änderungen. Bitte das Schema prüfen.");
  }
  return true;
}
